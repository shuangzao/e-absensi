//! Handler autentikasi + profil/kantor/shift. Akses database
//! lewat repository (ORM/query builder bawaan Laravel-Rust).

use laravel::prelude::*;
use serde_json::{json, Value};

use super::common::*;
use crate::application::{recap, shift_swaps};
use crate::domain::calendar;
use crate::repositories::{offices, push_tokens, users};
use crate::services::{auth as authsvc, cache, clock, db, push, security};

pub async fn health(request: Request) -> Response {
    // Status cache/Redis ikut dilaporkan (degraded bila Redis
    // mati), health tetap 200: failover/fail-open. v0.2.0: antrean
    // job, konfigurasi chat XMPP, dan skema efektif ikut dilaporkan
    // (https hanya bila proxy meneruskan X-Forwarded-Proto https;
    // backend sendiri tidak mengklaim HTTPS live).
    let forwarded_proto = request
        .header("x-forwarded-proto")
        .and_then(|v| v.split(',').next().map(|p| p.trim().to_string()));
    let mut body = json!({
        "status":"ok","service":"e-absensi","runtime":"laravel-rust",
        "version":env!("CARGO_PKG_VERSION"),
        "firebase_configured":crate::services::push::configured(),
        "xmpp_configured":crate::services::xmpp::configured(),
        "xmpp_domain":crate::services::xmpp::domain(),
        "queue":crate::repositories::v020::job_counts().await,
        "forwarded_proto":forwarded_proto,
        "https":forwarded_proto.as_deref() == Some("https"),
    });
    if let (Some(body), Value::Object(cache)) = (body.as_object_mut(), cache::health_json().await) {
        body.extend(cache);
    }
    with_hsts(&request, resp(200, body))
}

pub async fn register(request: Request) -> Response {
    // Throttle pendaftaran per IP: menahan spam akun pending.
    let register_key = security::attempt_key(&request, "register", "ip");
    if let Err(r) = security::check_not_locked(&register_key).await {
        return r;
    }
    let body = body_json(&request);
    let name = body["name"].as_str().unwrap_or_default().trim();
    let username = body["username"]
        .as_str()
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    let password = body["password"].as_str().unwrap_or_default();
    let email = body["email"]
        .as_str()
        .map(|e| e.trim().to_lowercase())
        .filter(|e| !e.is_empty());
    let position = body["position"]
        .as_str()
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .unwrap_or("Karyawan");
    let phone = body["phone"]
        .as_str()
        .map(str::trim)
        .filter(|v| v.len() <= 32)
        .unwrap_or("");
    let address = body["address"]
        .as_str()
        .map(str::trim)
        .filter(|v| v.len() <= 500)
        .unwrap_or("");
    let division = body["division"]
        .as_str()
        .map(str::trim)
        .filter(|v| v.len() <= 100)
        .unwrap_or("");
    if name.is_empty()
        || name.chars().count() > 128
        || username.len() < 3
        || username.len() > 64
        || !username
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '.')
        || password.len() < 6
        || password.len() > 256
        || position.chars().count() > 128
    {
        return resp(
            422,
            json!({"message":"Nama, username (min 3, huruf/angka/_/.), dan kata sandi (min 6) wajib diisi."}),
        );
    }
    if let Some(e) = &email {
        if e.len() > 254 || !e.contains('@') || !e.contains('.') {
            return resp(422, json!({"message":"Format email tidak valid."}));
        }
    }
    // Kantor & shift bawaan: yang pertama (seed). office_id/shift_id
    // eksplisit dari body dihormati bila ada di database.
    let office_id = offices::resolve_office_id(body["office_id"].as_i64()).await;
    let shift_id = offices::resolve_shift_id(body["shift_id"].as_i64()).await;
    if let Some(locked) = security::record_failure(
        &register_key,
        20,
        security::WINDOW_SECONDS,
        security::LOCK_SECONDS,
    )
    .await
    {
        return locked;
    }
    let hash = authsvc::hash_password(password);
    match users::insert_user(&users::NewUser {
        name,
        username: &username,
        email: email.as_deref(),
        password_hash: &hash,
        google_sub: None,
        role: "karyawan",
        position,
        phone,
        address,
        division,
        office_id,
        shift_id,
        base_salary: db::default_base_salary(),
        account_status: "pending",
    })
    .await
    {
        Some(id) => {
            // Bukan karyawan tidak bisa langsung masuk: akun
            // pending menunggu persetujuan admin, tanpa token.
            let device = device_id_from(&body);
            bind_or_flag_device(id, device.as_deref()).await;
            save_registration_push_token(id, &body, device.as_deref()).await;
            notify_admins_registration(name, email.as_deref().unwrap_or(username.as_str())).await;
            resp(
                202,
                pending_registration_json(id, name, email.as_deref(), username.as_str()),
            )
        }
        None => resp(409, json!({"message":"Username atau email sudah dipakai."})),
    }
}

pub async fn login(request: Request) -> Response {
    let body = body_json(&request);
    let ident = body["username"]
        .as_str()
        .or_else(|| body["email"].as_str())
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    let password = body["password"].as_str().unwrap_or_default();
    if ident.len() > 254 || password.len() > 256 {
        return resp(401, json!({"message":"Username atau kata sandi salah."}));
    }
    // Throttle login persisten: per identitas+IP dan per IP saja.
    let key = security::attempt_key(&request, "login", &ident);
    let ip_key = security::attempt_key(&request, "login-ip", "ip");
    if let Err(r) = security::check_not_locked(&key).await {
        return r;
    }
    if let Err(r) = security::check_not_locked(&ip_key).await {
        return r;
    }
    let row = users::find_login_user(&ident).await;
    let verified = match &row {
        Some((_, hash, _)) => authsvc::verify_password(password, hash),
        None => {
            // Samakan waktu respons (KDF penuh) agar username
            // tidak bisa ditebak dari timing.
            let _ = authsvc::verify_password(
                password,
                "pbkdf2-sha256$600000$00000000000000000000000000000000$\
                 0000000000000000000000000000000000000000000000000000000000000000",
            );
            false
        }
    };
    match row {
        Some((id, hash, _)) if verified => {
            if let Some(response) = registration_gate(id).await {
                return response;
            }
            security::clear(&key).await;
            // Upgrade hash kata sandi lama ke KDF kuat.
            if authsvc::needs_rehash(&hash) {
                users::set_password_hash(id, &authsvc::hash_password(password)).await;
            }
            let device = device_id_from(&body);
            bind_or_flag_device(id, device.as_deref()).await;
            resp(
                200,
                json!({"token":issue_token_device(id, device.as_deref()).await,"user":user_json(id).await}),
            )
        }
        _ => {
            if let Some(locked) = security::record_failure(
                &key,
                security::LOGIN_MAX_FAILURES,
                security::WINDOW_SECONDS,
                security::LOCK_SECONDS,
            )
            .await
            {
                return locked;
            }
            if let Some(locked) = security::record_failure(
                &ip_key,
                security::LOGIN_IP_MAX_FAILURES,
                security::WINDOW_SECONDS,
                security::LOCK_SECONDS,
            )
            .await
            {
                return locked;
            }
            resp(401, json!({"message":"Username atau kata sandi salah."}))
        }
    }
}

/// Login Google: ID token diverifikasi ke Google (tokeninfo),
/// audience harus GOOGLE_WEB_CLIENT_ID di env server. Belum diisi -> 503.
pub async fn google_login(request: Request) -> Response {
    let google_key = security::attempt_key(&request, "google-login", "ip");
    if let Err(r) = security::check_not_locked(&google_key).await {
        return r;
    }
    let client_id = std::env::var("GOOGLE_WEB_CLIENT_ID").unwrap_or_default();
    if client_id.trim().is_empty() {
        return resp(
            503,
            json!({"message":"Login Google belum dikonfigurasi di server."}),
        );
    }
    let body = body_json(&request);
    let id_token = body["id_token"]
        .as_str()
        .or_else(|| body["credential"].as_str())
        .unwrap_or_default()
        .trim()
        .to_string();
    if id_token.is_empty() {
        return resp(422, json!({"message":"Token Google kosong."}));
    }
    // Klien bersama + timeout keras: tanpa ini satu request Google
    // yang menggantung (DNS/IPv6 VPS) membekukan seluruh backend.
    // Host www.googleapis.com: oauth2.googleapis.com di VPS menjawab
    // IPv6 yang tidak terhubung dan membuat reqwest menunggu lama.
    static GOOGLE_CLIENT: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();
    let client = GOOGLE_CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .connect_timeout(std::time::Duration::from_secs(4))
            .timeout(std::time::Duration::from_secs(8))
            .build()
            .unwrap_or_default()
    });
    let verified = client
        .get(format!(
            "https://www.googleapis.com/oauth2/v3/tokeninfo?id_token={id_token}"
        ))
        .send()
        .await
        .ok()
        .filter(|r| r.status().is_success());
    let Some(response) = verified else {
        if let Some(locked) = security::record_failure(
            &google_key,
            security::LOGIN_MAX_FAILURES,
            security::WINDOW_SECONDS,
            security::LOCK_SECONDS,
        )
        .await
        {
            return locked;
        }
        return resp(401, json!({"message":"Token Google tidak valid."}));
    };
    let Ok(claims) = response.json::<Value>().await else {
        return resp(401, json!({"message":"Token Google tidak valid."}));
    };
    let aud_ok = claims["aud"].as_str() == Some(client_id.trim());
    let email = claims["email"]
        .as_str()
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    let email_ok = claims["email_verified"].as_str() == Some("true")
        || claims["email_verified"].as_bool() == Some(true);
    let sub = claims["sub"]
        .as_str()
        .unwrap_or_default()
        .trim()
        .to_string();
    let exp_ok = claims["exp"]
        .as_str()
        .and_then(|e| e.parse::<i64>().ok())
        .map(|exp| exp > clock::now_unix())
        .unwrap_or(false);
    if !aud_ok || !email_ok || !exp_ok || sub.is_empty() || email.is_empty() {
        return resp(401, json!({"message":"Akun Google tidak terverifikasi."}));
    }
    let name = claims["name"].as_str().unwrap_or_default().trim();
    let name = if name.is_empty() {
        email.split('@').next().unwrap_or("Pengguna")
    } else {
        name
    };
    let existing = match users::user_id_by_google_sub(&sub).await {
        Some(id) => Some(id),
        None => users::user_id_by_email(&email).await,
    };
    let mut newly_registered = false;
    let user_id = match existing {
        Some(id) => {
            users::link_google_account(id, &sub, &email).await;
            id
        }
        None => {
            let base: String = email
                .split('@')
                .next()
                .unwrap_or("pengguna")
                .chars()
                .filter(|ch| ch.is_ascii_alphanumeric() || *ch == '_' || *ch == '.')
                .collect::<String>()
                .to_lowercase();
            let base = if base.len() < 3 {
                format!("{base}user")
            } else {
                base
            };
            // Username yang sudah dipakai dengan awalan sama, satu query.
            let taken: std::collections::HashSet<String> = users::usernames_with_prefix(&base)
                .await
                .into_iter()
                .collect();
            let mut username = base.clone();
            let mut suffix = 1;
            while taken.contains(&username) {
                suffix += 1;
                username = format!("{base}{suffix}");
            }
            let unusable = authsvc::hash_password(&authsvc::random_token());
            match users::insert_user(&users::NewUser {
                name,
                username: &username,
                email: Some(&email),
                password_hash: &unusable,
                google_sub: Some(&sub),
                role: "karyawan",
                position: "Karyawan",
                phone: "",
                address: "",
                division: "",
                office_id: offices::resolve_office_id(None).await,
                shift_id: offices::resolve_shift_id(None).await,
                base_salary: db::default_base_salary(),
                account_status: "pending",
            })
            .await
            {
                Some(id) => {
                    newly_registered = true;
                    id
                }
                None => return resp(409, json!({"message":"Akun Google gagal dibuat."})),
            }
        }
    };
    let device = device_id_from(&body);
    bind_or_flag_device(user_id, device.as_deref()).await;
    if newly_registered {
        save_registration_push_token(user_id, &body, device.as_deref()).await;
        notify_admins_registration(name, &email).await;
        return resp(
            202,
            pending_registration_json(user_id, name, Some(&email), ""),
        );
    }
    if let Some(response) = registration_gate(user_id).await {
        return response;
    }
    resp(
        200,
        json!({"token":issue_token_device(user_id, device.as_deref()).await,"user":user_json(user_id).await}),
    )
}

fn pending_registration_json(id: i64, name: &str, email: Option<&str>, username: &str) -> Value {
    json!({
        "status": "pending",
        "account_status": "pending",
        "message": "Pendaftaran diterima dan menunggu persetujuan admin perusahaan. Kamu akan menerima notifikasi setelah diterima, lalu klik notifikasi untuk masuk, daftar wajah, lengkapi profil, dan absen.",
        "user": {"id": id, "name": name, "email": email, "username": username,
                 "account_status": "pending"}
    })
}

async fn registration_gate(user_id: i64) -> Option<Response> {
    match users::account_status_of(user_id).await.as_str() {
        "approved" => None,
        "rejected" => Some(err_code(
            403,
            "registration_rejected",
            "Pendaftaran kamu ditolak admin perusahaan. Hubungi admin bila ini keliru.",
        )),
        _ => Some(err_code(
            403,
            "registration_pending",
            "Pendaftaran kamu masih menunggu persetujuan admin perusahaan. Kamu akan menerima notifikasi setelah diterima.",
        )),
    }
}

async fn save_registration_push_token(user_id: i64, body: &Value, device: Option<&str>) {
    // Token FCM disimpan sebelum akun aktif supaya notifikasi
    // diterima/ditolak benar-benar sampai ke HP pendaftar.
    if let Some(token) = body["push_token"]
        .as_str()
        .map(str::trim)
        .filter(|token| push::valid_token(token))
    {
        let _ = push_tokens::upsert_token(user_id, token, "android", device).await;
    }
}

async fn notify_admins_registration(name: &str, identity: &str) {
    for admin_id in users::approved_admin_ids().await {
        db::notify(
            admin_id,
            "Pendaftaran karyawan baru",
            &format!("{name} ({identity}) mendaftar dan menunggu persetujuan admin."),
            "registration",
        )
        .await;
    }
}

pub async fn me(request: Request) -> Response {
    match auth(&request).await {
        Some(user) => {
            let user_id = user["id"].as_i64().unwrap_or_default();
            let office = match user["office_id"].as_i64() {
                Some(id) => office_json(id).await,
                None => json!(null),
            };
            let (today, _, _) = clock::now_wib();
            let effective_shift = shift_swaps::effective_shift_id(user_id, &today).await;
            let shift = match effective_shift {
                Some(id) => shift_json(id).await,
                None => json!(null),
            };
            let face_enrolled = users::face_enrolled(user_id).await;
            let holiday = recap::is_holiday(&today).await;
            resp(
                200,
                json!({"user": user_json(user_id).await,
                "office": office, "shift": shift, "face_enrolled": face_enrolled,
                "date": today, "is_holiday": holiday.is_some(),
                "holiday": holiday.map(|name| json!({"date": today, "name": name})),
                "is_weekend": calendar::is_weekend(&today)}),
            )
        }
        None => unauthorized(),
    }
}

pub async fn offices(request: Request) -> Response {
    if auth(&request).await.is_none() {
        return unauthorized();
    }
    let offices = cache::remember_json(cache::OFFICES_KEY, cache::LIST_TTL_MINUTES, || async {
        json!(offices_json().await)
    })
    .await;
    resp(200, json!({"offices": offices}))
}

pub async fn shifts(request: Request) -> Response {
    if auth(&request).await.is_none() {
        return unauthorized();
    }
    let shifts = cache::remember_json(cache::SHIFTS_KEY, cache::LIST_TTL_MINUTES, || async {
        json!(shifts_json().await)
    })
    .await;
    resp(200, json!({"shifts": shifts}))
}
