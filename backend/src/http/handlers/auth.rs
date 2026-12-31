//! Handler autentikasi + profil/kantor/shift.

use laravel::prelude::*;
use serde_json::{Value, json};

use super::common::*;
use crate::application::{recap, shift_swaps};
use crate::domain::calendar;
use crate::repositories::{Insert, Select, Update, col, now, query};
use crate::services::{auth as authsvc, clock, db, push};

pub async fn health() -> Response {
    resp(
        200,
        json!({"status":"ok","service":"e-absensi","runtime":"laravel-rust","version":env!("CARGO_PKG_VERSION"),"firebase_configured":crate::services::push::configured()}),
    )
}

pub async fn register(request: Request) -> Response {
    let body = body_json(&request);
    let name = body["name"].as_str().unwrap_or_default().trim();
    let username = body["username"].as_str().unwrap_or_default().trim().to_lowercase();
    let password = body["password"].as_str().unwrap_or_default();
    let email = body["email"].as_str().map(|e| e.trim().to_lowercase()).filter(|e| !e.is_empty());
    let position = body["position"].as_str().map(str::trim).filter(|p| !p.is_empty()).unwrap_or("Karyawan");
    let phone = body["phone"].as_str().map(str::trim).filter(|v| v.len() <= 32).unwrap_or("");
    let address = body["address"].as_str().map(str::trim).filter(|v| v.len() <= 500).unwrap_or("");
    let division = body["division"].as_str().map(str::trim).filter(|v| v.len() <= 100).unwrap_or("");
    if name.is_empty()
        || username.len() < 3
        || !username.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '.')
        || password.len() < 6
    {
        return resp(
            422,
            json!({"message":"Nama, username (min 3, huruf/angka/_/.), dan kata sandi (min 6) wajib diisi."}),
        );
    }
    if let Some(e) = &email {
        if !e.contains('@') || !e.contains('.') {
            return resp(422, json!({"message":"Format email tidak valid."}));
        }
    }
    let c = db::conn();
    // Kantor & shift bawaan: yang pertama (seed). office_id/shift_id
    // eksplisit dari body dihormati bila ada di database.
    let office_id = resolve_default_id(&c, "offices", body["office_id"].as_i64());
    let shift_id = resolve_default_id(&c, "shifts", body["shift_id"].as_i64());
    let hash = authsvc::hash_password(password);
    match Insert::into("users")
        .value("name", name)
        .value("username", username.as_str())
        .value("email", email.clone())
        .value("password_hash", hash)
        .value("role", "karyawan")
        .value("position", position)
        .value("phone", phone)
        .value("address", address)
        .value("division", division)
        .value("office_id", office_id)
        .value("shift_id", shift_id)
        .value("base_salary", db::default_base_salary())
        .value("account_status", "pending")
        .expr("created_at", now())
        .expr("updated_at", now())
        .execute(&c)
    {
        Ok(_) => {
            let id = c.last_insert_rowid();
            let device = device_id_from(&body);
            bind_or_flag_device(&c, id, device.as_deref());
            save_registration_push_token(&c, id, &body, device.as_deref());
            notify_admins_registration(&c, name, email.as_deref().unwrap_or(username.as_str()));
            resp(202, pending_registration_json(id, name, email.as_deref(), username.as_str()))
        }
        Err(_) => resp(409, json!({"message":"Username atau email sudah dipakai."})),
    }
}

pub async fn login(request: Request) -> Response {
    let body = body_json(&request);
    let ident = body["username"].as_str()
        .or_else(|| body["email"].as_str())
        .unwrap_or_default().trim().to_lowercase();
    let password = body["password"].as_str().unwrap_or_default();
    let c = db::conn();
    let row = find_login_user(&c, &ident);
    let verified = match &row {
        Ok((_, hash)) => authsvc::verify_password(password, hash),
        Err(_) => {
            // Samakan waktu respons agar username tidak bisa ditebak dari timing.
            let _ = authsvc::verify_password(password, "s256$00$00");
            false
        }
    };
    match row {
        Ok((id, _)) if verified => {
            if let Some(response) = registration_gate(&c, id) {
                return response;
            }
            let device = device_id_from(&body);
            bind_or_flag_device(&c, id, device.as_deref());
            resp(200, json!({"token":issue_token_device(&c, id, device.as_deref()),"user":user_json(&c, id)}))
        }
        _ => resp(401, json!({"message":"Username atau kata sandi salah."})),
    }
}

/// Login Google: ID token diverifikasi ke Google (tokeninfo),
/// audience harus GOOGLE_WEB_CLIENT_ID di env server. Belum diisi -> 503.
pub async fn google_login(request: Request) -> Response {
    let client_id = std::env::var("GOOGLE_WEB_CLIENT_ID").unwrap_or_default();
    if client_id.trim().is_empty() {
        return resp(503, json!({"message":"Login Google belum dikonfigurasi di server."}));
    }
    let body = body_json(&request);
    let id_token = body["id_token"].as_str()
        .or_else(|| body["credential"].as_str())
        .unwrap_or_default().trim().to_string();
    if id_token.is_empty() {
        return resp(422, json!({"message":"Token Google kosong."}));
    }
    // Klien bersama + timeout keras: tanpa ini satu request Google
    // yang menggantung (DNS/IPv6 VPS) membekukan seluruh backend.
    // Host www.googleapis.com: oauth2.googleapis.com di VPS menjawab
    // IPv6 yang tidak terhubung dan membuat reqwest menunggu lama.
    static GOOGLE_CLIENT: std::sync::OnceLock<reqwest::Client> =
        std::sync::OnceLock::new();
    let client = GOOGLE_CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .connect_timeout(std::time::Duration::from_secs(4))
            .timeout(std::time::Duration::from_secs(8))
            .build()
            .unwrap_or_default()
    });
    let verified = client
        .get(format!(
            "https://www.googleapis.com/oauth2/v3/tokeninfo?id_token={id_token}"))
        .send()
        .await
        .ok()
        .filter(|r| r.status().is_success());
    let Some(response) = verified else {
        return resp(401, json!({"message":"Token Google tidak valid."}));
    };
    let Ok(claims) = response.json::<Value>().await else {
        return resp(401, json!({"message":"Token Google tidak valid."}));
    };
    let aud_ok = claims["aud"].as_str() == Some(client_id.trim());
    let email = claims["email"].as_str().unwrap_or_default().trim().to_lowercase();
    let email_ok = claims["email_verified"].as_str() == Some("true")
        || claims["email_verified"].as_bool() == Some(true);
    let sub = claims["sub"].as_str().unwrap_or_default().trim().to_string();
    let exp_ok = claims["exp"].as_str()
        .and_then(|e| e.parse::<i64>().ok())
        .map(|exp| exp > clock::now_unix())
        .unwrap_or(false);
    if !aud_ok || !email_ok || !exp_ok || sub.is_empty() || email.is_empty() {
        return resp(401, json!({"message":"Akun Google tidak terverifikasi."}));
    }
    let name = claims["name"].as_str().unwrap_or_default().trim();
    let name = if name.is_empty() { email.split('@').next().unwrap_or("Pengguna") } else { name };
    let c = db::conn();
    let existing: Option<i64> = user_id_by(&c, "google_sub", &sub)
        .or_else(|| user_id_by(&c, "email", &email));
    let mut newly_registered = false;
    let user_id = match existing {
        Some(id) => {
            let _ = Update::table("users")
                .set("google_sub", sub.as_str())
                .set("email", email.as_str())
                .set_expr("updated_at", now())
                .where_eq("id", id)
                .execute(&c);
            id
        }
        None => {
            let base: String = email.split('@').next().unwrap_or("pengguna")
                .chars().filter(|ch| ch.is_ascii_alphanumeric() || *ch == '_' || *ch == '.')
                .collect::<String>().to_lowercase();
            let base = if base.len() < 3 { format!("{base}user") } else { base };
            // Username yang sudah dipakai dengan awalan sama, satu query.
            let taken: std::collections::HashSet<String> = Select::table("users")
                .columns(vec![col("username")])
                .where_op("username", " LIKE ", format!("{base}%"))
                .get(&c, |r| r.get::<_, String>(0))
                .into_iter()
                .collect();
            let mut username = base.clone();
            let mut suffix = 1;
            while taken.contains(&username) {
                suffix += 1;
                username = format!("{base}{suffix}");
            }
            let unusable = authsvc::hash_password(&authsvc::random_token());
            match Insert::into("users")
                .value("name", name)
                .value("username", username.as_str())
                .value("email", email.as_str())
                .value("password_hash", unusable)
                .value("google_sub", sub.as_str())
                .value("role", "karyawan")
                .value("position", "Karyawan")
                .value("office_id", resolve_default_id(&c, "offices", None))
                .value("shift_id", resolve_default_id(&c, "shifts", None))
                .value("base_salary", db::default_base_salary())
                .value("account_status", "pending")
                .expr("created_at", now())
                .expr("updated_at", now())
                .execute(&c)
            {
                Ok(_) => {
                    newly_registered = true;
                    c.last_insert_rowid()
                }
                Err(_) => return resp(409, json!({"message":"Akun Google gagal dibuat."})),
            }
        }
    };
    let device = device_id_from(&body);
    bind_or_flag_device(&c, user_id, device.as_deref());
    if newly_registered {
        save_registration_push_token(&c, user_id, &body, device.as_deref());
        notify_admins_registration(&c, name, &email);
        return resp(202, pending_registration_json(user_id, name, Some(&email), ""));
    }
    if let Some(response) = registration_gate(&c, user_id) {
        return response;
    }
    resp(200, json!({"token":issue_token_device(&c, user_id, device.as_deref()),"user":user_json(&c, user_id)}))
}

pub async fn me(request: Request) -> Response {
    match auth(&request) {
        Some(user) => {
            let c = db::conn();
            let office = user["office_id"].as_i64().map(|id| office_json(&c, id)).unwrap_or(json!(null));
            let (today, _, _) = clock::now_wib();
            let effective_shift = shift_swaps::effective_shift_id(
                &c, user["id"].as_i64().unwrap_or_default(), &today);
            let shift = effective_shift.map(|id| shift_json(&c, id)).unwrap_or(json!(null));
            let face_enrolled: bool = Select::table("face_templates")
                .where_eq("user_id", user["id"].as_i64().unwrap_or_default())
                .exists(&c);
            let holiday = recap::is_holiday(&c, &today);
            resp(200, json!({"user": user_json(&c, user["id"].as_i64().unwrap_or_default()),
                "office": office, "shift": shift, "face_enrolled": face_enrolled,
                "date": today, "is_holiday": holiday.is_some(),
                "holiday": holiday.map(|name| json!({"date": today, "name": name})),
                "is_weekend": calendar::is_weekend(&today)}))
        }
        None => unauthorized(),
    }
}

pub async fn offices(request: Request) -> Response {
    if auth(&request).is_none() {
        return unauthorized();
    }
    let c = db::conn();
    resp(200, json!({"offices": offices_json(&c)}))
}

pub async fn shifts(request: Request) -> Response {
    if auth(&request).is_none() {
        return unauthorized();
    }
    let c = db::conn();
    resp(200, json!({"shifts": shifts_json(&c)}))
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

fn registration_gate(c: &rusqlite::Connection, user_id: i64) -> Option<Response> {
    let status: String = Select::table("users")
        .columns(vec![col("account_status")])
        .where_eq("id", user_id)
        .first(c, |r| r.get(0))
        .unwrap_or_else(|_| "pending".to_string());
    match status.as_str() {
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

fn save_registration_push_token(
    c: &rusqlite::Connection,
    user_id: i64,
    body: &Value,
    device: Option<&str>,
) {
    // Token FCM disimpan sebelum akun aktif supaya notifikasi
    // diterima/ditolak benar-benar sampai ke HP pendaftar.
    if let Some(token) = body["push_token"].as_str().map(str::trim)
        .filter(|token| push::valid_token(token))
    {
        let _ = push::upsert_token(c, user_id, token, "android", device);
    }
}

fn notify_admins_registration(c: &rusqlite::Connection, name: &str, identity: &str) {
    let admin_ids: Vec<i64> = Select::table("users")
        .columns(vec![col("id")])
        .where_eq("role", "admin")
        .where_eq("account_status", "approved")
        .get(c, |r| r.get::<_, i64>(0));
    for admin_id in admin_ids {
        db::notify(
            c,
            admin_id,
            "Pendaftaran karyawan baru",
            &format!("{name} ({identity}) mendaftar dan menunggu persetujuan admin."),
            "registration",
        );
    }
}

// ---------- Repository lokal ----------

/// Id eksplisit bila ada di tabel, selain itu baris pertama
/// (seed). `table` hanya "offices"/"shifts" dari pemanggil internal.
fn resolve_default_id(
    c: &rusqlite::Connection,
    table: &'static str,
    requested: Option<i64>,
) -> Option<i64> {
    if let Some(id) = requested {
        if Select::table(table).where_eq("id", id).exists(c) {
            return Some(id);
        }
    }
    Select::table(table)
        .columns(vec![col("id")])
        .order_by("id")
        .first(c, |r| r.get::<_, i64>(0))
        .ok()
}

/// Id pengguna menurut kolom unik (`google_sub`/`email`, internal).
fn user_id_by(c: &rusqlite::Connection, column: &'static str, value: &str) -> Option<i64> {
    Select::table("users")
        .columns(vec![col("id")])
        .where_eq(column, value)
        .first(c, |r| r.get(0))
        .ok()
}

/// Pengguna untuk login menurut username ATAU email.
///
/// Kompleks: kondisi OR dengan satu parameter yang sama tidak bisa
/// disusun builder (where digabung AND), jadi lewat complex_first
/// di helper repository ini saja.
fn find_login_user(
    c: &rusqlite::Connection,
    ident: &str,
) -> rusqlite::Result<(i64, String)> {
    query::complex_first(
        c,
        "SELECT id,password_hash FROM users WHERE username=?1 OR email=?1",
        &[&ident],
        |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)),
    )
}
