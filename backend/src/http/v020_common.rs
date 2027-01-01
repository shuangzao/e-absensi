//! Helper bersama handler v0.2.0: guard RBAC, lingkup keputusan
//! atasan (bawahan langsung + anggota divisi yang dipimpin),
//! audit + log terstruktur, dan validasi field sederhana.

use laravel::prelude::*;
use serde_json::{json, Value};

use crate::domain::rbac::Role;
use crate::http::handlers::{auth, err_code, resp, unauthorized, user_json, with_hsts};
use crate::repositories::v020 as repo;
use crate::services::{auth as authsvc, ops_log};

pub const ADMIN_COOKIE: &str = "eabsensi_admin";

pub fn role_of(user: &Value) -> Role {
    Role::parse(user["role"].as_str().unwrap_or_default())
}

pub fn uid(user: &Value) -> i64 {
    user["id"].as_i64().unwrap_or_default()
}

pub async fn require_auth(request: &Request) -> Result<Value, Response> {
    if let Some(user) = auth(request).await {
        return Ok(user);
    }
    // Panel admin Inertia memakai cookie sesi HttpOnly
    // SameSite=Lax dengan token yang sama; terima hanya untuk
    // akun admin-like agar halaman HR admin bisa memanggil API.
    //
    // Cookie itu diterbitkan di grup `web`, jadi nilainya
    // terenkripsi middleware EncryptCookies framework. Rute API
    // tidak melewati middleware itu, sehingga di sini nilai
    // cookie masih berupa ciphertext dan harus didekripsi dulu;
    // tanpa ini sesi admin yang sah selalu ditolak 401 di
    // endpoint HR padahal halaman adminnya sendiri terbuka.
    // Prefix hasil dekripsi divalidasi terhadap HMAC nama cookie
    // (format framework) agar ciphertext cookie lain yang
    // dipindahkan ke nama ini tidak diterima.
    if let Some(raw) = request.cookie(ADMIN_COOKIE) {
        for token in admin_cookie_tokens(request, raw.trim()) {
            if let Some(user) = crate::repositories::users::user_by_token(&token).await {
                // Cookie panel diterbitkan untuk owner/HR/manager/
                // supervisor; RBAC per handler membatasi lingkupnya.
                if role_of(&user).can_approve() {
                    // Mutasi berbasis cookie wajib anti-CSRF:
                    // Bearer tidak perlu (header kustom), cookie
                    // dikirim browser otomatis jadi harus dibuktikan
                    // same-origin / token XSRF double-submit.
                    if is_mutating(request) && !csrf_ok(request) {
                        return Err(err_code(
                            403,
                            "csrf_mismatch",
                            "Token CSRF tidak valid. Muat ulang halaman admin lalu coba lagi.",
                        ));
                    }
                    return Ok(user);
                }
            }
        }
    }
    Err(unauthorized())
}

fn is_mutating(request: &Request) -> bool {
    !matches!(request.method().as_str(), "GET" | "HEAD" | "OPTIONS")
}

/// CSRF untuk mutasi cookie admin. Lolos bila salah satu:
/// 1. header X-XSRF-TOKEN cocok cookie XSRF-TOKEN sesudah
///    normalisasi percent-encoding (double-submit; JS panel
///    mengirim nilai cookie mentah dari document.cookie yang
///    ter-encode, sedangkan framework mem-parse cookie menjadi
///    nilai ter-decode — perbandingan mentah selalu gagal),
/// 2. header X-XSRF-TOKEN / X-CSRF-TOKEN sama dengan token sesi
///    hasil dekripsi cookie XSRF-TOKEN (meta csrf-token /
///    axios decodeURIComponent),
/// 3. Sec-Fetch-Site same-origin/same-site/none, atau
/// 4. Origin/Referer se-host dengan Host/X-Forwarded-Host/
///    APP_URL/TRUSTED_HOSTS, atau se-domain terdaftar dengan
///    salah satunya (dashboard neza-workforce.* memanggil API
///    api-neza-workforce.* lewat nginx yang me-rewrite Host,
///    jadi perbandingan Host persis selalu gagal di produksi).
/// Permintaan cross-site dari form/fetch situs lain gagal di
/// semuanya; SameSite=Lax adalah lapis tambahan, bukan satu-satunya.
fn csrf_ok(request: &Request) -> bool {
    let cookie = request.cookie("XSRF-TOKEN");
    if let (Some(header), Some(cookie)) = (request.header("x-xsrf-token"), cookie.as_deref()) {
        if token_eq(header, cookie) {
            return true;
        }
    }
    // Token sesi polos dari cookie terenkripsi framework.
    if let Some(session_token) = cookie
        .as_deref()
        .and_then(|raw| decrypt_cookie_value(request, "XSRF-TOKEN", raw.trim()))
    {
        for header_name in ["x-csrf-token", "x-xsrf-token"] {
            if let Some(header) = request.header(header_name) {
                if token_eq(header, &session_token) {
                    return true;
                }
            }
        }
    }
    if let Some(site) = request.header("sec-fetch-site") {
        if matches!(site.trim(), "same-origin" | "same-site" | "none") {
            return true;
        }
    }
    let trusted = trusted_authorities(request);
    if trusted.is_empty() {
        return false;
    }
    for header in ["origin", "referer"] {
        if let Some(value) = request.header(header) {
            if let Some(authority) = origin_authority(value) {
                if trusted.iter().any(|host| {
                    authority.eq_ignore_ascii_case(host)
                        || same_registrable_domain(&authority, host)
                }) {
                    return true;
                }
            }
        }
    }
    false
}

/// Banding token toleran percent-encoding kedua sisi, tetap
/// constant-time untuk nilai hasil normalisasi.
fn token_eq(a: &str, b: &str) -> bool {
    let (a, b) = (percent_decode(a.trim()), percent_decode(b.trim()));
    !a.is_empty()
        && authsvc::constant_time_eq(a.as_bytes(), b.as_bytes())
}

fn percent_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (
                (bytes[i + 1] as char).to_digit(16),
                (bytes[i + 2] as char).to_digit(16),
            )
        {
            out.push((hi * 16 + lo) as u8);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Authority (host[:port]) dari Origin/Referer.
fn origin_authority(value: &str) -> Option<String> {
    let rest = value.trim().split_once("://")?.1;
    let authority = rest.split('/').next().unwrap_or_default().trim();
    (!authority.is_empty()).then(|| authority.to_string())
}

/// Host yang dipercaya untuk perbandingan Origin: Host request,
/// X-Forwarded-Host (hanya dari proxy loopback terpercaya,
/// lihat trust_proxies), host APP_URL, dan TRUSTED_HOSTS
/// (pisah koma) bila dikonfigurasi.
fn trusted_authorities(request: &Request) -> Vec<String> {
    let mut hosts: Vec<String> = Vec::new();
    let mut push = |value: &str| {
        let value = value.trim();
        if !value.is_empty() && !hosts.iter().any(|h| h.eq_ignore_ascii_case(value)) {
            hosts.push(value.to_string());
        }
    };
    if let Some(host) = request.header("host") {
        push(host);
    }
    if let Some(host) = request.header("x-forwarded-host") {
        push(host.split(',').next().unwrap_or_default());
    }
    if let Ok(app_url) = std::env::var("APP_URL") {
        if let Some(authority) = origin_authority(&app_url) {
            push(&authority);
        }
    }
    if let Ok(list) = std::env::var("TRUSTED_HOSTS") {
        for host in list.split(',') {
            push(host);
        }
    }
    hosts
}

/// Dua host se-domain terdaftar (sibling subdomain): label
/// terakhir sama, dengan suffix publik dua label Indonesia
/// (my.id, co.id, ac.id, or.id, go.id, sch.id, web.id) dihitung
/// tiga label. IP/localhost hanya cocok persis (ditangani
/// pemanggil), tidak pernah sibling.
fn same_registrable_domain(a: &str, b: &str) -> bool {
    fn registrable(authority: &str) -> Option<String> {
        let host = authority
            .rsplit_once(':')
            .map(|(host, _)| host)
            .unwrap_or(authority)
            .trim()
            .trim_end_matches('.')
            .to_lowercase();
        if host.is_empty()
            || host == "localhost"
            || host.chars().all(|c| c.is_ascii_digit() || c == '.')
            || host.contains(':')
        {
            return None;
        }
        let labels: Vec<&str> = host.split('.').filter(|v| !v.is_empty()).collect();
        if labels.len() < 2 {
            return None;
        }
        let two_label_suffix = matches!(
            labels[labels.len() - 2..].join(".").as_str(),
            "my.id" | "co.id" | "ac.id" | "or.id" | "go.id" | "sch.id" | "web.id"
        );
        let take = if two_label_suffix { 3 } else { 2 };
        if labels.len() < take {
            return None;
        }
        Some(labels[labels.len() - take..].join("."))
    }
    match (registrable(a), registrable(b)) {
        (Some(a), Some(b)) => a == b,
        _ => false,
    }
}

/// Prefix cookie framework: hex HMAC-SHA1(kunci aplikasi,
/// nama_cookie + "v2") + "|". Mengikat ciphertext ke nama cookie.
fn cookie_prefix(name: &str, key: &[u8]) -> String {
    let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY, key);
    let mut context = ring::hmac::Context::with_key(&key);
    context.update(name.as_bytes());
    context.update(b"v2");
    let tag = context.sign();
    format!(
        "{}|",
        tag.as_ref()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    )
}

/// Dekripsi nilai cookie terenkripsi framework untuk `name`,
/// memvalidasi prefix nama cookie terhadap semua kunci aplikasi
/// (kunci saat ini + APP_PREVIOUS_KEYS lewat encrypter request).
pub fn decrypt_cookie_value(request: &Request, name: &str, raw: &str) -> Option<String> {
    let decrypted = laravel::crypt::decrypt_string(raw).ok()?;
    let encrypter = request.encrypter().ok()?;
    encrypter.keys().find_map(|key| {
        decrypted
            .strip_prefix(cookie_prefix(name, key).as_str())
            .map(str::to_string)
    })
}

/// Kandidat token sesi dari nilai cookie admin: hanya hasil
/// dekripsi cookie terenkripsi framework dengan prefix nama yang
/// sah. Nilai polos TIDAK diterima lagi (cookie selalu diterbitkan
/// terenkripsi grup web; token polos di cookie berarti bukan dari
/// login panel). Token sesi 64 karakter hex.
fn admin_cookie_tokens(request: &Request, raw: &str) -> Vec<String> {
    match decrypt_cookie_value(request, ADMIN_COOKIE, raw) {
        Some(token) if is_session_token(token.trim()) => vec![token.trim().to_string()],
        _ => Vec::new(),
    }
}

#[cfg(test)]
fn token_from_decrypted_cookie(decrypted: &str, expected_prefix: &str) -> Option<String> {
    decrypted
        .strip_prefix(expected_prefix)
        .map(str::trim)
        .filter(|token| is_session_token(token))
        .map(str::to_string)
}

fn is_session_token(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Request datang lewat HTTPS (proxy loopback meneruskan
/// X-Forwarded-Proto, atau APP_URL https, atau COOKIE_SECURE=1)?
/// Dipakai atribut Secure cookie + HSTS kondisional.
pub fn request_is_https(request: &Request) -> bool {
    if request
        .header("x-forwarded-proto")
        .is_some_and(|v| v.split(',').next().map(str::trim) == Some("https"))
    {
        return true;
    }
    std::env::var("COOKIE_SECURE").is_ok_and(|v| matches!(v.trim(), "1" | "true" | "yes"))
        || std::env::var("APP_URL").is_ok_and(|v| v.trim().starts_with("https://"))
}

pub async fn require_admin_like(request: &Request) -> Result<Value, Response> {
    let user = require_auth(request).await?;
    if role_of(&user).is_admin_like() {
        Ok(user)
    } else {
        Err(err_code(
            403,
            "admin_only",
            "Hanya owner/HR yang boleh mengakses ini.",
        ))
    }
}

pub async fn require_manager(request: &Request) -> Result<Value, Response> {
    let user = require_auth(request).await?;
    if role_of(&user).can_manage_content() {
        Ok(user)
    } else {
        Err(err_code(
            403,
            "manager_only",
            "Hanya manager/HR/owner yang boleh mengelola ini.",
        ))
    }
}

pub async fn require_approver(request: &Request) -> Result<Value, Response> {
    let user = require_auth(request).await?;
    if role_of(&user).can_approve() || user["is_supervisor"].as_bool() == Some(true) {
        Ok(user)
    } else {
        Err(err_code(
            403,
            "approver_only",
            "Hanya atasan/HR/owner yang boleh memutuskan pengajuan.",
        ))
    }
}

/// Peninjau biasa, atau karyawan penerima delegasi persetujuan
/// aktif (delegasi dari atasan yang cuti harus tetap bisa
/// memutuskan walau role-nya karyawan).
pub async fn require_approver_or_delegate(request: &Request) -> Result<Value, Response> {
    let user = require_auth(request).await?;
    if role_of(&user).can_approve() || user["is_supervisor"].as_bool() == Some(true) {
        return Ok(user);
    }
    let (today, _, _) = crate::services::clock::now_wib();
    let delegations =
        crate::repositories::workflow::active_delegations_for(uid(&user), &today).await;
    if delegations.is_empty() {
        Err(err_code(
            403,
            "approver_only",
            "Hanya atasan/HR/owner atau penerima delegasi aktif yang boleh memutuskan pengajuan.",
        ))
    } else {
        Ok(user)
    }
}

pub async fn require_owner(request: &Request) -> Result<Value, Response> {
    let user = require_auth(request).await?;
    if role_of(&user).can_operate_system() {
        Ok(user)
    } else {
        Err(err_code(
            403,
            "owner_only",
            "Hanya owner yang boleh melakukan operasi sistem ini.",
        ))
    }
}

/// Bolehkan aktor memutuskan pengajuan milik `owner_id`?
/// Owner/HR: semua. Manager/supervisor: bawahan langsung atau
/// anggota divisi yang ia pimpin. Tidak pernah untuk diri sendiri
/// kecuali owner/HR (pengajuan sendiri tetap butuh orang lain
/// bila aktor bukan owner/HR).
pub async fn can_decide_for(actor: &Value, owner_id: i64) -> bool {
    let role = role_of(actor);
    if role.can_approve_any() {
        return true;
    }
    if !role.can_approve() && actor["is_supervisor"].as_bool() != Some(true) {
        return false;
    }
    if uid(actor) == owner_id {
        return false;
    }
    let owner = user_json(owner_id).await;
    if owner["supervisor_id"].as_i64() == Some(uid(actor)) {
        return true;
    }
    // Manager memutuskan anggota divisinya sendiri (bukan hanya
    // divisi yang ia pimpin formal); supervisor tetap bawahan
    // langsung + divisi yang dipimpin di bawah.
    if role == crate::domain::rbac::Role::Manager
        && actor["division_id"].as_i64().is_some()
        && actor["division_id"].as_i64() == owner["division_id"].as_i64()
    {
        return true;
    }
    match owner["division_id"].as_i64() {
        Some(division_id) => repo::division_supervisor_id(division_id).await == Some(uid(actor)),
        None => false,
    }
}

/// Bolehkan aktor memberi tugas/menilai `target_id`? Sama seperti
/// can_decide_for, ditambah memberi tugas ke diri sendiri boleh
/// untuk atasan (tugas pribadi yang tercatat).
pub async fn can_assign_to(actor: &Value, target_id: i64) -> bool {
    if uid(actor) == target_id {
        return role_of(actor).can_assign_tasks();
    }
    can_decide_for(actor, target_id).await
}

pub fn path_id(request: &Request, segment: usize) -> Option<i64> {
    let parts: Vec<&str> = request
        .path()
        .split('/')
        .filter(|part| !part.is_empty())
        .collect();
    parts
        .get(segment)
        .and_then(|part| part.parse::<i64>().ok())
        // Rute generik Android api/hr/{resource}/{id}/approve: id
        // bukan di segmen yang sama dengan rute kanonik.
        .or_else(|| {
            parts
                .iter()
                .skip(2)
                .find_map(|part| part.parse::<i64>().ok())
        })
}

pub fn str_field<'a>(body: &'a Value, key: &str) -> &'a str {
    body[key].as_str().unwrap_or_default().trim()
}

pub fn opt_str_field<'a>(body: &'a Value, key: &str) -> Option<&'a str> {
    body[key].as_str().map(str::trim).filter(|v| !v.is_empty())
}

/// Teks wajib dengan batas panjang (karakter, bukan byte).
pub fn bounded_text<'a>(
    body: &'a Value,
    key: &str,
    max_chars: usize,
    label: &str,
) -> Result<&'a str, Response> {
    let value = str_field(body, key);
    if value.is_empty() || value.chars().count() > max_chars {
        return Err(validation(&format!(
            "{label} wajib diisi (maks {max_chars} karakter)."
        )));
    }
    Ok(value)
}

/// Teks opsional dengan batas panjang; kosong = None.
pub fn bounded_opt_text<'a>(
    body: &'a Value,
    key: &str,
    max_chars: usize,
    label: &str,
) -> Result<Option<&'a str>, Response> {
    match opt_str_field(body, key) {
        Some(value) if value.chars().count() > max_chars => Err(validation(&format!(
            "{label} maksimal {max_chars} karakter."
        ))),
        other => Ok(other),
    }
}

pub fn validation(message: &str) -> Response {
    err_code(422, "validation", message)
}

pub fn not_found(message: &str) -> Response {
    err_code(404, "not_found", message)
}

pub fn forbidden(message: &str) -> Response {
    err_code(403, "forbidden", message)
}

pub fn conflict(message: &str) -> Response {
    err_code(409, "conflict", message)
}

/// Respons JSON + HSTS bila di belakang proxy HTTPS.
pub fn secure_resp(request: &Request, status: u16, body: Value) -> Response {
    with_hsts(request, resp(status, body))
}

/// Audit DB + log terstruktur stdout dalam satu panggilan.
pub async fn audit(
    actor: &Value,
    action: &str,
    entity_type: &str,
    entity_id: Option<i64>,
    decision: &str,
    note: &str,
    metadata: Value,
) {
    repo::audit(
        actor,
        action,
        entity_type,
        entity_id,
        decision,
        note,
        metadata.clone(),
    )
    .await;
    ops_log::log_event(
        "info",
        action,
        json!({
            "actor_id": actor["id"],
            "entity_type": entity_type,
            "entity_id": entity_id,
            "decision": decision,
            "metadata": metadata,
        }),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_cookie_admin_prefix_sah_diterima() {
        let token = "a".repeat(64);
        let prefix = cookie_prefix(ADMIN_COOKIE, &[7u8; 32]);
        assert_eq!(prefix.len(), 41);
        let decrypted = format!("{prefix}{token}");
        assert_eq!(
            token_from_decrypted_cookie(&decrypted, &prefix),
            Some(token.clone())
        );
        assert!(is_session_token(&token));
    }

    #[test]
    fn token_csrf_toleran_percent_encoding() {
        // JS mengirim cookie mentah ter-encode, server mem-parse
        // ter-decode: keduanya harus dianggap token yang sama.
        assert!(token_eq("abc%3D%3D", "abc=="));
        assert!(token_eq("abc==", "abc%3D%3D"));
        assert!(token_eq("abc==", "abc=="));
        assert!(!token_eq("abc==", "abd=="));
        assert!(!token_eq("", ""));
        assert_eq!(percent_decode("a%2Fb%zz%"), "a/b%zz%");
    }

    #[test]
    fn origin_sibling_subdomain_se_domain_terdaftar() {
        assert!(same_registrable_domain(
            "neza-workforce.nurqalam.my.id",
            "api-neza-workforce.nurqalam.my.id"
        ));
        assert!(same_registrable_domain(
            "app.example.com:443",
            "api.example.com"
        ));
        assert!(!same_registrable_domain(
            "jahat.example.com",
            "api.contoh.com"
        ));
        assert!(!same_registrable_domain(
            "nurqalam.my.id.evil.com",
            "api-neza-workforce.nurqalam.my.id"
        ));
        assert!(!same_registrable_domain("127.0.0.1:8082", "127.0.0.2"));
        assert!(!same_registrable_domain("localhost:3000", "localhost:8082"));
    }

    #[test]
    fn prefix_cookie_lain_dan_nilai_cacat_ditolak() {
        // Ciphertext cookie lain (prefix nama berbeda), token
        // cacat, dan nilai tanpa prefix tidak boleh lolos.
        let token = "a".repeat(64);
        let prefix_admin = cookie_prefix(ADMIN_COOKIE, &[7u8; 32]);
        let prefix_lain = cookie_prefix("XSRF-TOKEN", &[7u8; 32]);
        assert_ne!(prefix_admin, prefix_lain);
        assert_eq!(
            token_from_decrypted_cookie(&format!("{prefix_lain}{token}"), &prefix_admin),
            None
        );
        assert_eq!(
            token_from_decrypted_cookie(&format!("{prefix_admin}bukan-token"), &prefix_admin),
            None
        );
        assert_eq!(token_from_decrypted_cookie(&token, &prefix_admin), None);
        assert!(!is_session_token("pendek"));
        assert!(!is_session_token(&"g".repeat(64)));
    }
}
