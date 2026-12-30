//! Handler autentikasi + profil/kantor/shift.

use laravel::prelude::*;
use rusqlite::params;
use serde_json::{Value, json};

use super::common::*;
use crate::application::{recap, shift_swaps};
use crate::domain::calendar;
use crate::services::{auth as authsvc, clock, db};

pub async fn health() -> Response {
    resp(
        200,
        json!({"status":"ok","service":"e-absensi","runtime":"laravel-rust","version":env!("CARGO_PKG_VERSION")}),
    )
}

pub async fn register(request: Request) -> Response {
    let body = body_json(&request);
    let name = body["name"].as_str().unwrap_or_default().trim();
    let username = body["username"].as_str().unwrap_or_default().trim().to_lowercase();
    let password = body["password"].as_str().unwrap_or_default();
    let email = body["email"].as_str().map(|e| e.trim().to_lowercase()).filter(|e| !e.is_empty());
    let position = body["position"].as_str().map(str::trim).filter(|p| !p.is_empty()).unwrap_or("Karyawan");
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
    let office_id = body["office_id"].as_i64().filter(|id| {
        c.query_row("SELECT COUNT(*) FROM offices WHERE id=?1", params![id], |r| r.get::<_, i64>(0))
            .map(|n| n > 0).unwrap_or(false)
    }).or_else(|| c.query_row("SELECT id FROM offices ORDER BY id LIMIT 1", [], |r| r.get(0)).ok());
    let shift_id = body["shift_id"].as_i64().filter(|id| {
        c.query_row("SELECT COUNT(*) FROM shifts WHERE id=?1", params![id], |r| r.get::<_, i64>(0))
            .map(|n| n > 0).unwrap_or(false)
    }).or_else(|| c.query_row("SELECT id FROM shifts ORDER BY id LIMIT 1", [], |r| r.get(0)).ok());
    let hash = authsvc::hash_password(password);
    match c.execute(
        "INSERT INTO users(name,username,email,password_hash,role,position,office_id,shift_id,base_salary,created_at,updated_at)
         VALUES(?1,?2,?3,?4,'karyawan',?5,?6,?7,?8,datetime('now'),datetime('now'))",
        params![name, username, email, hash, position, office_id, shift_id, db::default_base_salary()],
    ) {
        Ok(_) => {
            let id = c.last_insert_rowid();
            let device = device_id_from(&body);
            bind_or_flag_device(&c, id, device.as_deref());
            db::notify(&c, id, "Selamat datang di E-Absensi",
                "Akun kamu sudah aktif. Daftarkan wajah dulu, lalu absen masuk saat tiba di kantor.", "info");
            resp(201, json!({"token":issue_token_device(&c, id, device.as_deref()),"user":user_json(&c, id)}))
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
    let row = c.query_row(
        "SELECT id,password_hash FROM users WHERE username=?1 OR email=?1",
        params![ident],
        |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)),
    );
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
    let verified = reqwest::Client::new()
        .get(format!("https://oauth2.googleapis.com/tokeninfo?id_token={id_token}"))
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
    let existing: Option<i64> = c.query_row(
        "SELECT id FROM users WHERE google_sub=?1", params![sub], |r| r.get(0)).ok()
        .or_else(|| c.query_row(
            "SELECT id FROM users WHERE email=?1", params![email], |r| r.get(0)).ok());
    let user_id = match existing {
        Some(id) => {
            let _ = c.execute(
                "UPDATE users SET google_sub=?1,email=?2,updated_at=datetime('now') WHERE id=?3",
                params![sub, email, id]);
            id
        }
        None => {
            let base: String = email.split('@').next().unwrap_or("pengguna")
                .chars().filter(|ch| ch.is_ascii_alphanumeric() || *ch == '_' || *ch == '.')
                .collect::<String>().to_lowercase();
            let base = if base.len() < 3 { format!("{base}user") } else { base };
            let mut username = base.clone();
            let mut suffix = 1;
            loop {
                let taken: bool = c.query_row(
                    "SELECT COUNT(*) FROM users WHERE username=?1",
                    params![username], |r| r.get::<_, i64>(0))
                    .map(|n| n > 0).unwrap_or(false);
                if !taken { break; }
                suffix += 1;
                username = format!("{base}{suffix}");
            }
            let unusable = authsvc::hash_password(&authsvc::random_token());
            match c.execute(
                "INSERT INTO users(name,username,email,password_hash,google_sub,role,position,office_id,shift_id,base_salary,created_at,updated_at)
                 VALUES(?1,?2,?3,?4,?5,'karyawan','Karyawan',
                   (SELECT id FROM offices ORDER BY id LIMIT 1),
                   (SELECT id FROM shifts ORDER BY id LIMIT 1),?6,datetime('now'),datetime('now'))",
                params![name, username, email, unusable, sub, db::default_base_salary()]) {
                Ok(_) => {
                    let id = c.last_insert_rowid();
                    db::notify(&c, id, "Selamat datang di E-Absensi",
                        "Akun Google kamu sudah terhubung.", "info");
                    id
                }
                Err(_) => return resp(409, json!({"message":"Akun Google gagal dibuat."})),
            }
        }
    };
    let device = device_id_from(&body);
    bind_or_flag_device(&c, user_id, device.as_deref());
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
            let face_enrolled: bool = c.query_row(
                "SELECT COUNT(*) FROM face_templates WHERE user_id=?1",
                params![user["id"].as_i64().unwrap_or_default()], |r| r.get::<_, i64>(0))
                .map(|n| n > 0).unwrap_or(false);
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
    let ids: Vec<i64> = c.prepare("SELECT id FROM offices ORDER BY id")
        .and_then(|mut s| s.query_map([], |r| r.get(0)).map(|rows| rows.filter_map(|r| r.ok()).collect()))
        .unwrap_or_default();
    let offices: Vec<Value> = ids.iter().map(|id| office_json(&c, *id)).collect();
    resp(200, json!({"offices": offices}))
}

pub async fn shifts(request: Request) -> Response {
    if auth(&request).is_none() {
        return unauthorized();
    }
    let c = db::conn();
    let ids: Vec<i64> = c.prepare("SELECT id FROM shifts ORDER BY id")
        .and_then(|mut s| s.query_map([], |r| r.get(0)).map(|rows| rows.filter_map(|r| r.ok()).collect()))
        .unwrap_or_default();
    let shifts: Vec<Value> = ids.iter().map(|id| shift_json(&c, *id)).collect();
    resp(200, json!({"shifts": shifts}))
}

