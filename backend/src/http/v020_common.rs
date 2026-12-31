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
/// 1. header X-XSRF-TOKEN persis nilai cookie XSRF-TOKEN yang
///    diterbitkan grup web (double-submit; panel admin mengirim
///    header ini dari cookie non-HttpOnly), atau
/// 2. Sec-Fetch-Site same-origin/same-site/none, atau
/// 3. Origin/Referer se-host dengan Host request.
/// Permintaan cross-site dari form/fetch situs lain gagal di
/// ketiganya; SameSite=Lax adalah lapis tambahan, bukan satu-satunya.
fn csrf_ok(request: &Request) -> bool {
    if let (Some(header), Some(cookie)) =
        (request.header("x-xsrf-token"), request.cookie("XSRF-TOKEN"))
    {
        if !header.trim().is_empty()
            && authsvc::constant_time_eq(header.trim().as_bytes(), cookie.trim().as_bytes())
        {
            return true;
        }
    }
    if let Some(site) = request.header("sec-fetch-site") {
        return matches!(site.trim(), "same-origin" | "same-site" | "none");
    }
    let host = request.header("host").unwrap_or_default().trim();
    if host.is_empty() {
        return false;
    }
    for header in ["origin", "referer"] {
        if let Some(value) = request.header(header) {
            if let Some(authority) = value
                .trim()
                .split_once("://")
                .map(|(_, rest)| rest.split('/').next().unwrap_or_default())
            {
                return authority.eq_ignore_ascii_case(host);
            }
        }
    }
    false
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
