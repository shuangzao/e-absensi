use laravel::prelude::*;
use rusqlite::params;
use serde_json::{Value, json};

use crate::services::{auth as authsvc, clock, db, face, geo};

pub(crate) fn resp(status: u16, body: Value) -> Response {
    Response::new(Json(body)).with_status(status)
}

pub(crate) fn body_json(request: &Request) -> Value {
    request
        .content()
        .and_then(|b| serde_json::from_slice(b).ok())
        .unwrap_or_else(|| json!({}))
}

/// Guard Bearer: token acak 256-bit, yang disimpan hanya hash-nya,
/// kedaluwarsa 30 hari (dicek di db::user_by_token).
pub(crate) fn auth(request: &Request) -> Option<Value> {
    request
        .bearer_token()
        .map(str::trim)
        .filter(|v| v.len() >= 32)
        .and_then(db::user_by_token)
}

pub(crate) fn unauthorized() -> Response {
    resp(401, json!({"message":"Masuk dulu."}))
}

/// Error terstruktur: `code`/`reason` stabil untuk klien, `message`
/// bahasa Indonesia untuk ditampilkan apa adanya.
pub(crate) fn err_code(status: u16, code: &str, message: &str) -> Response {
    resp(status, json!({"message": message, "code": code, "reason": code}))
}

// ---------- Anti titip absen: ikatan perangkat ----------

fn device_id_from(body: &Value) -> Option<String> {
    body["device_id"].as_str()
        .map(str::trim)
        .filter(|v| v.len() >= 8 && v.len() <= 256)
        .map(str::to_string)
}

/// Saat register/login: ikat perangkat pertama; perangkat berbeda
/// ditandai (device_flagged) tetapi login tetap boleh agar pengguna
/// bisa melihat status — check-in dari perangkat asing ditolak.
fn bind_or_flag_device(c: &rusqlite::Connection, user_id: i64, device: Option<&str>) {
    let Some(device) = device else { return };
    let bound: Option<Option<String>> = c.query_row(
        "SELECT device_id FROM users WHERE id=?1", params![user_id], |r| r.get(0)).ok();
    match bound {
        Some(None) => {
            let _ = c.execute(
                "UPDATE users SET device_id=?1,device_bound_at=datetime('now'),updated_at=datetime('now') WHERE id=?2",
                params![device, user_id]);
        }
        Some(Some(existing)) if existing != device => {
            let _ = c.execute(
                "UPDATE users SET device_flagged=1,updated_at=datetime('now') WHERE id=?1",
                params![user_id]);
        }
        _ => {}
    }
}

/// Gerbang perangkat untuk absensi. Wajib ada, wajib sama dengan yang
/// terikat; belum terikat = ikat sekarang (setelah wajah terverifikasi
/// pemanggil memanggil bind_or_flag_device).
fn check_device(c: &rusqlite::Connection, user_id: i64, body: &Value) -> Result<String, Response> {
    let Some(device) = device_id_from(body) else {
        return Err(err_code(422, "device_required",
            "Identitas perangkat wajib dikirim untuk absensi."));
    };
    let bound: Option<Option<String>> = c.query_row(
        "SELECT device_id FROM users WHERE id=?1", params![user_id], |r| r.get(0)).ok();
    if let Some(Some(existing)) = bound {
        if existing != device {
            let _ = c.execute(
                "UPDATE users SET device_flagged=1,updated_at=datetime('now') WHERE id=?1",
                params![user_id]);
            return Err(err_code(422, "device_mismatch",
                "Akun ini terikat ke perangkat lain. Absensi hanya boleh dari perangkat terdaftar; hubungi admin bila ganti HP."));
        }
    }
    Ok(device)
}

pub(crate) fn issue_token(c: &rusqlite::Connection, user_id: i64) -> String {
    issue_token_device(c, user_id, None)
}

fn issue_token_device(c: &rusqlite::Connection, user_id: i64, device: Option<&str>) -> String {
    let token = authsvc::random_token();
    let _ = c.execute(
        "INSERT INTO tokens(token_hash,user_id,device_id,expires_at,created_at,updated_at)
         VALUES(?1,?2,?3,datetime('now','+30 days'),datetime('now'),datetime('now'))",
        params![authsvc::sha256_hex(&token), user_id, device],
    );
    token
}

pub(crate) fn user_json(c: &rusqlite::Connection, id: i64) -> Value {
    c.query_row(
        "SELECT id,name,username,email,role,position,office_id,shift_id,base_salary,device_id,device_flagged,
                EXISTS(SELECT 1 FROM face_templates WHERE user_id=users.id) FROM users WHERE id=?1",
        params![id],
        |r| {
            Ok(json!({
                "id":r.get::<_,i64>(0)?,"name":r.get::<_,String>(1)?,
                "username":r.get::<_,String>(2)?,"email":r.get::<_,Option<String>>(3)?,
                "role":r.get::<_,String>(4)?,"position":r.get::<_,String>(5)?,
                "office_id":r.get::<_,Option<i64>>(6)?,"shift_id":r.get::<_,Option<i64>>(7)?,
                "base_salary":r.get::<_,i64>(8)?,
                "device_bound":r.get::<_,Option<String>>(9)?.is_some(),
                "device_flagged":r.get::<_,i64>(10)?==1,
                "face_enrolled":r.get::<_,i64>(11)?==1
            }))
        },
    )
    .unwrap_or_else(|_| json!(null))
}

pub(crate) fn office_json(c: &rusqlite::Connection, id: i64) -> Value {
    c.query_row(
        "SELECT id,name,address,latitude,longitude,radius_m FROM offices WHERE id=?1",
        params![id],
        |r| {
            Ok(json!({
                "id":r.get::<_,i64>(0)?,"name":r.get::<_,String>(1)?,
                "address":r.get::<_,String>(2)?,"latitude":r.get::<_,f64>(3)?,"lat":r.get::<_,f64>(3)?,
                "longitude":r.get::<_,f64>(4)?,"lng":r.get::<_,f64>(4)?,
                "radius_m":r.get::<_,i64>(5)?,"radius":r.get::<_,i64>(5)?
            }))
        },
    )
    .unwrap_or_else(|_| json!(null))
}

pub(crate) fn shift_json(c: &rusqlite::Connection, id: i64) -> Value {
    c.query_row(
        "SELECT id,name,start_time,end_time,late_tolerance_minutes,break_start_time,break_end_time,break_duration_minutes FROM shifts WHERE id=?1",
        params![id],
        |r| {
            Ok(json!({
                "id":r.get::<_,i64>(0)?,"name":r.get::<_,String>(1)?,
                "start_time":r.get::<_,String>(2)?,"end_time":r.get::<_,String>(3)?,
                "late_tolerance_minutes":r.get::<_,i64>(4)?,
                "break_start_time":r.get::<_,String>(5)?,
                "break_end_time":r.get::<_,String>(6)?,
                "break_duration_minutes":r.get::<_,i64>(7)?
            }))
        },
    )
    .unwrap_or_else(|_| json!(null))
}

pub(crate) fn query_param(request: &Request, key: &str) -> Option<String> {
    let url = request.full_url();
    let query = url.split_once('?')?.1;
    query.split('&').find_map(|pair| {
        let (k, v) = pair.split_once('=')?;
        (k == key).then(|| v.to_string())
    })
}

pub(crate) fn month_param(request: &Request) -> String {
    query_param(request, "month")
        .filter(|m| clock::valid_month(m))
        .unwrap_or_else(clock::month_wib)
}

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
            let shift = user["shift_id"].as_i64().map(|id| shift_json(&c, id)).unwrap_or(json!(null));
            let face_enrolled: bool = c.query_row(
                "SELECT COUNT(*) FROM face_templates WHERE user_id=?1",
                params![user["id"].as_i64().unwrap_or_default()], |r| r.get::<_, i64>(0))
                .map(|n| n > 0).unwrap_or(false);
            resp(200, json!({"user": user_json(&c, user["id"].as_i64().unwrap_or_default()),
                "office": office, "shift": shift, "face_enrolled": face_enrolled}))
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

pub(crate) fn break_status(start: Option<&str>, end: Option<&str>) -> &'static str {
    match (start, end) {
        (None, _) => "belum_istirahat",
        (Some(_), None) => "sedang_istirahat",
        (Some(_), Some(_)) => "selesai_istirahat",
    }
}

/// Durasi istirahat berjalan (menit) bila sedang istirahat hari ini.
fn break_minutes_live(start: Option<&str>, end: Option<&str>, stored: i64) -> i64 {
    if end.is_some() {
        return stored;
    }
    let Some(start) = start else { return stored };
    let (today, now_minutes, _) = clock::now_wib();
    if start.get(..10) != Some(today.as_str()) {
        return stored;
    }
    let start_minutes = start.get(11..16).and_then(clock::parse_hhmm).unwrap_or(now_minutes);
    let mut diff = now_minutes - start_minutes;
    if diff < 0 {
        diff += 24 * 60;
    }
    diff
}

pub(crate) fn attendance_json(c: &rusqlite::Connection, id: i64) -> Value {
    c.query_row(
        "SELECT a.id,a.date,a.check_in_at,a.check_out_at,a.status,a.late_minutes,a.work_minutes,
                a.check_in_lat,a.check_in_lng,a.check_in_distance_m,
                a.check_out_lat,a.check_out_lng,a.check_out_distance_m,
                a.selfie_in_hash,a.selfie_out_hash,o.name,
                a.break_start_at,a.break_end_at,a.break_minutes,a.face_score,a.face_verified
         FROM attendances a JOIN offices o ON o.id=a.office_id WHERE a.id=?1",
        params![id],
        |r| {
            Ok(json!({
                "id":r.get::<_,i64>(0)?,"date":r.get::<_,String>(1)?,
                "check_in_at":r.get::<_,Option<String>>(2)?,"check_in":r.get::<_,Option<String>>(2)?,
                "check_out_at":r.get::<_,Option<String>>(3)?,"check_out":r.get::<_,Option<String>>(3)?,
                "status":r.get::<_,String>(4)?,"late_minutes":r.get::<_,i64>(5)?,
                "work_minutes":r.get::<_,i64>(6)?,
                "check_in_lat":r.get::<_,Option<f64>>(7)?,"check_in_lng":r.get::<_,Option<f64>>(8)?,
                "check_in_distance_m":r.get::<_,Option<f64>>(9)?,
                "check_out_lat":r.get::<_,Option<f64>>(10)?,"check_out_lng":r.get::<_,Option<f64>>(11)?,
                "check_out_distance_m":r.get::<_,Option<f64>>(12)?,
                "selfie_in_hash":r.get::<_,Option<String>>(13)?,
                "selfie_out_hash":r.get::<_,Option<String>>(14)?,
                "office_name":r.get::<_,String>(15)?,
                "break_start_at":r.get::<_,Option<String>>(16)?,"break_start":r.get::<_,Option<String>>(16)?,
                "break_end_at":r.get::<_,Option<String>>(17)?,"break_end":r.get::<_,Option<String>>(17)?,
                "break_minutes":break_minutes_live(r.get::<_,Option<String>>(16)?.as_deref(),
                    r.get::<_,Option<String>>(17)?.as_deref(), r.get::<_,i64>(18)?),
                "on_break":r.get::<_,Option<String>>(16)?.is_some() && r.get::<_,Option<String>>(17)?.is_none(),
                "break_status":break_status(r.get::<_,Option<String>>(16)?.as_deref(),
                    r.get::<_,Option<String>>(17)?.as_deref()),
                "face_score":r.get::<_,Option<f64>>(19)?,
                "face_verified":r.get::<_,i64>(20)?==1
            }))
        },
    )
    .unwrap_or_else(|_| json!(null))
}

pub async fn dashboard(request: Request) -> Response {
    let Some(user) = auth(&request) else { return unauthorized() };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let c = db::conn();
    let (today, _, _) = clock::now_wib();
    let month = clock::month_wib();
    let today_att: Value = c.query_row(
        "SELECT id FROM attendances WHERE user_id=?1 AND date=?2",
        params![user_id, today], |r| r.get::<_, i64>(0))
        .map(|id| attendance_json(&c, id))
        .unwrap_or(json!(null));
    let count = |sql: &str, p: &[&dyn rusqlite::ToSql]| -> i64 {
        c.query_row(sql, p, |r| r.get(0)).unwrap_or(0)
    };
    let present = count(
        "SELECT COUNT(*) FROM attendances WHERE user_id=?1 AND substr(date,1,7)=?2 AND check_in_at IS NOT NULL",
        &[&user_id, &month]);
    let late = count(
        "SELECT COUNT(*) FROM attendances WHERE user_id=?1 AND substr(date,1,7)=?2 AND status='telat'",
        &[&user_id, &month]);
    let unread = count(
        "SELECT COUNT(*) FROM notifications WHERE user_id=?1 AND is_read=0", &[&user_id]);
    let pending_leave = count(
        "SELECT COUNT(*) FROM leave_requests WHERE user_id=?1 AND status='pending'", &[&user_id]);
    let pending_overtime = count(
        "SELECT COUNT(*) FROM overtimes WHERE user_id=?1 AND status='pending'", &[&user_id]);
    let office = user["office_id"].as_i64().map(|id| office_json(&c, id)).unwrap_or(json!(null));
    let shift = user["shift_id"].as_i64().map(|id| shift_json(&c, id)).unwrap_or(json!(null));
    let face_enrolled = count(
        "SELECT COUNT(*) FROM face_templates WHERE user_id=?1", &[&user_id]) > 0;
    let on_break = today_att["on_break"].as_bool().unwrap_or(false);
    resp(200, json!({
        "user": user_json(&c, user_id), "office": office, "shift": shift,
        "face_enrolled": face_enrolled,
        "on_break": on_break,
        "break_status": today_att["break_status"].clone(),
        "date": today, "today": today_att.clone(), "today_attendance": today_att,
        "unread_notifications": unread,
        "month": month,
        "summary": {
            "present_days": present, "present": present,
            "late_days": late, "late": late,
            "unread_notifications": unread,
            "pending_leave": pending_leave, "pending_overtime": pending_overtime
        }
    }))
}

// ---------- Absensi: geofence + anti fake GPS + selfie ----------

const MAX_SELFIE_BYTES: usize = 2 * 1024 * 1024;
const MAX_ACCURACY_M: f64 = 100.0;
const MAX_LOCATION_AGE_MS: i64 = 5 * 60 * 1000;

struct LocationCheck {
    lat: f64,
    lng: f64,
    office_id: i64,
    distance_m: f64,
}

/// Validasi lokasi bersama check-in/out. Mengembalikan Err(Response)
/// berisi alasan penolakan yang jujur (jarak & radius ikut dikirim).
fn validate_location(
    c: &rusqlite::Connection,
    user: &Value,
    body: &Value,
) -> Result<LocationCheck, Response> {
    let lat = body["latitude"].as_f64().or_else(|| body["lat"].as_f64());
    let lng = body["longitude"].as_f64().or_else(|| body["lng"].as_f64());
    let (Some(lat), Some(lng)) = (lat, lng) else {
        return Err(resp(422, json!({"message":"Koordinat latitude/longitude wajib dikirim."})));
    };
    if !geo::valid_coord(lat, lng) {
        return Err(resp(422, json!({"message":"Koordinat tidak valid."})));
    }
    // Anti fake GPS: lokasi mock dari Android (isMock) ditolak mentah.
    let is_mock = body["is_mock"].as_bool()
        .or_else(|| body["isMock"].as_bool())
        .unwrap_or(false);
    if is_mock {
        return Err(resp(422, json!({
            "message":"Lokasi palsu (mock GPS) terdeteksi. Matikan aplikasi fake GPS lalu coba lagi.",
            "code":"mock_location","reason":"mock_location"
        })));
    }
    // Akurasi terlalu buruk = posisi tidak bisa dipercaya untuk geofence.
    if let Some(acc) = body["accuracy_m"].as_f64().or_else(|| body["accuracy"].as_f64()) {
        if !acc.is_finite() || acc < 0.0 || acc > MAX_ACCURACY_M {
            return Err(resp(422, json!({
                "message":format!("Akurasi GPS terlalu buruk ({acc:.0} m). Tunggu sinyal GPS stabil lalu coba lagi."),
                "code":"poor_accuracy","reason":"poor_accuracy","accuracy_m":acc,"max_accuracy_m":MAX_ACCURACY_M
            })));
        }
    }
    // Timestamp lokasi basi / dari masa depan = kemungkinan replay.
    if let Some(ts) = body["timestamp_ms"].as_i64()
        .or_else(|| body["location_timestamp_ms"].as_i64())
        .or_else(|| body["timestamp"].as_i64())
    {
        // Klien dapat mengirim detik atau milidetik.
        let ts = if ts < 100_000_000_000 { ts * 1000 } else { ts };
        let age = clock::now_unix() * 1000 - ts;
        if age > MAX_LOCATION_AGE_MS || age < -MAX_LOCATION_AGE_MS {
            return Err(resp(422, json!({
                "message":"Data lokasi sudah basi. Ambil ulang lokasi lalu coba lagi.",
                "code":"stale_location","reason":"stale_location","age_ms":age
            })));
        }
    }
    let office_id = body["office_id"].as_i64()
        .or_else(|| user["office_id"].as_i64())
        .or_else(|| c.query_row("SELECT id FROM offices ORDER BY id LIMIT 1", [], |r| r.get(0)).ok());
    let Some(office_id) = office_id else {
        return Err(resp(503, json!({"message":"Kantor belum dikonfigurasi admin."})));
    };
    let office = c.query_row(
        "SELECT name,latitude,longitude,radius_m FROM offices WHERE id=?1",
        params![office_id],
        |r| Ok((r.get::<_, String>(0)?, r.get::<_, f64>(1)?, r.get::<_, f64>(2)?, r.get::<_, i64>(3)?)),
    );
    let Ok((office_name, olat, olng, radius)) = office else {
        return Err(resp(422, json!({"message":"Kantor tidak ditemukan."})));
    };
    let distance = geo::haversine_m(lat, lng, olat, olng);
    if distance > radius as f64 {
        return Err(resp(422, json!({
            "message":format!("Kamu berada {distance:.0} m dari {office_name}, di luar radius absensi {radius} m."),
            "code":"outside_geofence","reason":"outside_geofence",
            "distance_m":distance.round(),"radius_m":radius,"office_id":office_id
        })));
    }
    Ok(LocationCheck { lat, lng, office_id, distance_m: distance })
}

pub(crate) fn base64_decode(input: &str) -> Option<Vec<u8>> {
    fn val(b: u8) -> Option<u32> {
        match b {
            b'A'..=b'Z' => Some((b - b'A') as u32),
            b'a'..=b'z' => Some((b - b'a' + 26) as u32),
            b'0'..=b'9' => Some((b - b'0' + 52) as u32),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    let clean: Vec<u8> = input.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if clean.is_empty() || clean.len() % 4 != 0 {
        return None;
    }
    let mut out = Vec::with_capacity(clean.len() / 4 * 3);
    for chunk in clean.chunks(4) {
        let pad = chunk.iter().filter(|b| **b == b'=').count();
        if pad > 2 {
            return None;
        }
        let mut acc: u32 = 0;
        for (i, b) in chunk.iter().enumerate() {
            let v = if *b == b'=' { 0 } else { val(*b)? };
            acc |= v << (18 - 6 * i);
        }
        out.push((acc >> 16) as u8);
        if pad < 2 {
            out.push((acc >> 8) as u8);
        }
        if pad < 1 {
            out.push(acc as u8);
        }
    }
    Some(out)
}

/// Selfie opsional tapi bila dikirim divalidasi ketat: base64 sah,
/// maks 2 MB, magic bytes JPEG/PNG. Disimpan sebagai file; DB menyimpan
/// path relatif + hash SHA-256 isi file.
fn save_selfie(
    body: &Value,
    user_id: i64,
    date: &str,
    kind: &str,
) -> Result<Option<(String, String)>, Response> {
    let Some(raw) = body["selfie_base64"].as_str().or_else(|| body["selfie"].as_str()) else {
        return Ok(None);
    };
    let raw = raw.trim();
    if raw.is_empty() {
        return Ok(None);
    }
    let b64 = raw.split_once(',').map(|(_, rest)| rest).unwrap_or(raw);
    // Tolak sejak awal bila perkiraan ukuran dekode melewati batas.
    if b64.len() / 4 * 3 > MAX_SELFIE_BYTES {
        return Err(resp(422, json!({"message":"Foto selfie terlalu besar (maks 2 MB)."})));
    }
    let Some(bytes) = base64_decode(b64) else {
        return Err(resp(422, json!({"message":"Foto selfie tidak valid (base64 rusak)."})));
    };
    if bytes.len() > MAX_SELFIE_BYTES {
        return Err(resp(422, json!({"message":"Foto selfie terlalu besar (maks 2 MB)."})));
    }
    let ext = if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        "jpg"
    } else if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        "png"
    } else {
        return Err(resp(422, json!({"message":"Foto selfie harus JPEG atau PNG."})));
    };
    let hash = authsvc::sha256_hex_bytes(&bytes);
    let dir = db::selfie_dir();
    let _ = std::fs::create_dir_all(&dir);
    let filename = format!("{user_id}_{date}_{kind}_{}.{ext}", &hash[..16]);
    if std::fs::write(dir.join(&filename), &bytes).is_err() {
        return Err(resp(500, json!({"message":"Foto selfie gagal disimpan di server."})));
    }
    Ok(Some((filename, hash)))
}

// ---------- Wajah: pendaftaran & verifikasi ----------

/// Hash selfie pendaftaran tanpa menyimpan fotonya. Menerima
/// `selfie_hash` siap pakai atau `selfie_base64` (dihash lalu dibuang).
fn selfie_hash_from(body: &Value) -> Result<Option<String>, Response> {
    if let Some(hash) = body["selfie_hash"].as_str().map(str::trim).filter(|h| !h.is_empty()) {
        return Ok(Some(hash.to_string()));
    }
    let Some(raw) = body["selfie_base64"].as_str().or_else(|| body["selfie"].as_str()) else {
        return Ok(None);
    };
    let raw = raw.trim();
    if raw.is_empty() {
        return Ok(None);
    }
    let b64 = raw.split_once(',').map(|(_, rest)| rest).unwrap_or(raw);
    if b64.len() / 4 * 3 > MAX_SELFIE_BYTES {
        return Err(err_code(422, "selfie_too_large", "Foto selfie terlalu besar (maks 2 MB)."));
    }
    let Some(bytes) = base64_decode(b64) else {
        return Err(err_code(422, "selfie_invalid", "Foto selfie tidak valid (base64 rusak)."));
    };
    if !(bytes.starts_with(&[0xFF, 0xD8, 0xFF]) || bytes.starts_with(&[0x89, b'P', b'N', b'G'])) {
        return Err(err_code(422, "selfie_invalid", "Foto selfie harus JPEG atau PNG."));
    }
    Ok(Some(authsvc::sha256_hex_bytes(&bytes)))
}

pub async fn face_status(request: Request) -> Response {
    let Some(user) = auth(&request) else { return unauthorized() };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let c = db::conn();
    let row = c.query_row(
        "SELECT dimension,mode,template_version,created_at,updated_at FROM face_templates WHERE user_id=?1",
        params![user_id],
        |r| Ok(json!({
            "enrolled": true,
            "dimension": r.get::<_, i64>(0)?,
            "mode": r.get::<_, String>(1)?,
            "template_version": r.get::<_, i64>(2)?,
            "enrolled_at": r.get::<_, Option<String>>(3)?,
            "updated_at": r.get::<_, Option<String>>(4)?,
            "threshold": face::threshold_for(&r.get::<_, String>(1)?)
        })),
    );
    match row {
        Ok(v) => resp(200, v),
        Err(_) => resp(200, json!({
            "enrolled": false, "enrolled_at": null,
            "threshold": face::threshold_for("landmark")
        })),
    }
}

pub async fn face_enroll(request: Request) -> Response {
    let Some(user) = auth(&request) else { return unauthorized() };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let body = body_json(&request);
    let Some(template) = face::template_from_body(&body) else {
        return err_code(422, "face_template_required",
            "Template wajah wajib dikirim (field template/face_template).");
    };
    if let Err(message) = face::validate(&template) {
        return err_code(422, "face_template_invalid", message);
    }
    let selfie_hash = match selfie_hash_from(&body) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let c = db::conn();
    // Pendaftaran wajah juga mengikat perangkat bila belum terikat;
    // dari perangkat asing ditolak agar wajah orang lain tidak didaftarkan.
    if let Some(device) = device_id_from(&body) {
        if let Err(r) = check_device(&c, user_id, &body) {
            return r;
        }
        bind_or_flag_device(&c, user_id, Some(&device));
    }
    let mode = face::mode_of(&template);
    let template_json = serde_json::to_string(&template).unwrap_or_default();
    let template_hash = authsvc::sha256_hex(&template_json);
    let version = body["detail"]["template_version"].as_i64()
        .or_else(|| body["template_version"].as_i64())
        .unwrap_or(1);
    let existed: bool = c.query_row(
        "SELECT COUNT(*) FROM face_templates WHERE user_id=?1", params![user_id],
        |r| r.get::<_, i64>(0)).map(|n| n > 0).unwrap_or(false);
    let result = c.execute(
        "INSERT INTO face_templates(user_id,template,template_hash,selfie_hash,dimension,mode,template_version,created_at,updated_at)
         VALUES(?1,?2,?3,?4,?5,?6,?7,datetime('now'),datetime('now'))
         ON CONFLICT(user_id) DO UPDATE SET
           template=excluded.template, template_hash=excluded.template_hash,
           selfie_hash=excluded.selfie_hash, dimension=excluded.dimension,
           mode=excluded.mode, template_version=excluded.template_version,
           updated_at=datetime('now')",
        params![user_id, template_json, template_hash, selfie_hash,
                template.len() as i64, mode, version],
    );
    match result {
        Ok(_) => {
            db::notify(&c, user_id, "Wajah terdaftar",
                "Wajah kamu sudah terdaftar dan akan diverifikasi saat absensi.", "face");
            resp(if existed { 200 } else { 201 }, json!({
                "message": if existed { "Template wajah diperbarui." } else { "Wajah berhasil didaftarkan." },
                "enrolled": true, "dimension": template.len(), "mode": mode,
                "template_version": version, "threshold": face::threshold_for(mode)
            }))
        }
        Err(_) => resp(500, json!({"message":"Pendaftaran wajah gagal disimpan."})),
    }
}

/// Selfie wajib untuk absensi masuk/pulang (bukti kehadiran orangnya,
/// bukan hanya perangkatnya).
fn require_selfie(body: &Value, user_id: i64, date: &str, kind: &str)
    -> Result<(String, String), Response>
{
    match save_selfie(body, user_id, date, kind)? {
        Some(v) => Ok(v),
        None => Err(err_code(422, "selfie_required",
            "Selfie wajib untuk absensi. Ambil foto wajah lalu coba lagi.")),
    }
}

/// Gerbang wajah absensi. Belum terdaftar -> face_not_enrolled;
/// template absen hilang -> face_template_required; skor di bawah
/// ambang -> face_mismatch. Mengembalikan skor kemiripan.
fn verify_face(c: &rusqlite::Connection, user_id: i64, body: &Value) -> Result<f64, Response> {
    if !face::face_required() {
        return Ok(1.0);
    }
    let enrolled = c.query_row(
        "SELECT template,mode FROM face_templates WHERE user_id=?1",
        params![user_id],
        |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
    );
    let Ok((template_json, mode)) = enrolled else {
        return Err(err_code(422, "face_not_enrolled",
            "Wajah belum terdaftar. Daftarkan wajah dulu sebelum absensi."));
    };
    let Some(candidate) = face::template_from_body(body) else {
        return Err(err_code(422, "face_template_required",
            "Verifikasi wajah wajib: template wajah tidak terkirim."));
    };
    if let Err(message) = face::validate(&candidate) {
        return Err(err_code(422, "face_template_invalid", message));
    }
    let enrolled_template: Vec<f64> = serde_json::from_str(&template_json).unwrap_or_default();
    let threshold = face::threshold_for(&mode);
    match face::similarity(&enrolled_template, &candidate, &mode) {
        Some(score) if score >= threshold => Ok(score),
        Some(score) => Err(resp(422, json!({
            "message": "Wajah tidak cocok dengan wajah terdaftar. Absensi ditolak.",
            "code": "face_mismatch", "reason": "face_mismatch",
            "score": (score * 10000.0).round() / 10000.0, "threshold": threshold
        }))),
        None => Err(err_code(422, "face_mismatch",
            "Template wajah tidak dapat dibandingkan dengan pendaftaran. Daftarkan ulang wajah.")),
    }
}

pub async fn check_in(request: Request) -> Response {
    let Some(user) = auth(&request) else { return unauthorized() };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let body = body_json(&request);
    let c = db::conn();
    let loc = match validate_location(&c, &user, &body) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let (today, now_minutes, now_hms) = clock::now_wib();
    let existing: Option<(i64, Option<String>)> = c.query_row(
        "SELECT id,check_in_at FROM attendances WHERE user_id=?1 AND date=?2",
        params![user_id, today],
        |r| Ok((r.get(0)?, r.get(1)?)),
    ).ok();
    if let Some((_, Some(_))) = existing {
        return resp(409, json!({"message":"Kamu sudah absen masuk hari ini."}));
    }
    // Anti titip absen berlapis: perangkat terikat + wajah cocok + selfie.
    // Urutan: perangkat -> wajah terdaftar/cocok -> selfie wajib.
    let device = match check_device(&c, user_id, &body) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let face_score = match verify_face(&c, user_id, &body) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let selfie = match require_selfie(&body, user_id, &today, "in") {
        Ok(v) => Some(v),
        Err(r) => return r,
    };
    bind_or_flag_device(&c, user_id, Some(&device));
    // Telat dihitung dari jam mulai shift + toleransi (WIB).
    let shift_id = user["shift_id"].as_i64();
    let (mut status, mut late_minutes) = ("hadir".to_string(), 0i64);
    if let Some(sid) = shift_id {
        if let Ok((start, tolerance)) = c.query_row(
            "SELECT start_time,late_tolerance_minutes FROM shifts WHERE id=?1",
            params![sid],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)),
        ) {
            if let Some(start_min) = clock::parse_hhmm(&start) {
                // Shift malam (mulai >= 18:00) yang absen dini hari tidak
                // dianggap telat belasan jam.
                let diff = now_minutes - start_min;
                if diff > tolerance && diff < 12 * 60 {
                    status = "telat".to_string();
                    late_minutes = diff - tolerance;
                }
            }
        }
    }
    let check_in_at = format!("{today} {now_hms}");
    let (selfie_path, selfie_hash) = match &selfie {
        Some((p, h)) => (Some(p.clone()), Some(h.clone())),
        None => (None, None),
    };
    let result = c.execute(
        "INSERT INTO attendances(user_id,office_id,shift_id,date,check_in_at,
           check_in_lat,check_in_lng,check_in_distance_m,status,late_minutes,
           selfie_in_path,selfie_in_hash,device_id,face_score,face_verified,created_at,updated_at)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,1,datetime('now'),datetime('now'))",
        params![user_id, loc.office_id, shift_id, today, check_in_at,
                loc.lat, loc.lng, loc.distance_m, status, late_minutes,
                selfie_path, selfie_hash, device, face_score],
    );
    match result {
        Ok(_) => {
            let id = c.last_insert_rowid();
            let note = if status == "telat" {
                format!("Absen masuk tercatat pukul {now_hms} WIB (telat {late_minutes} menit).")
            } else {
                format!("Absen masuk tercatat pukul {now_hms} WIB.")
            };
            db::notify(&c, user_id, "Absen masuk berhasil", &note, "attendance");
            resp(201, json!({"message":"Absen masuk berhasil.","attendance":attendance_json(&c, id)}))
        }
        Err(_) => resp(409, json!({"message":"Kamu sudah absen masuk hari ini."})),
    }
}

pub async fn check_out(request: Request) -> Response {
    let Some(user) = auth(&request) else { return unauthorized() };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let body = body_json(&request);
    let c = db::conn();
    let (today, _, now_hms) = clock::now_wib();
    let existing: Option<(i64, Option<String>, Option<String>, Option<String>, Option<String>, i64)> = c.query_row(
        "SELECT id,check_in_at,check_out_at,break_start_at,break_end_at,break_minutes
         FROM attendances WHERE user_id=?1 AND date=?2",
        params![user_id, today],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
    ).ok();
    let Some((att_id, Some(check_in_at), check_out_at, break_start_at, break_end_at, break_minutes)) = existing else {
        return resp(409, json!({"message":"Kamu belum absen masuk hari ini."}));
    };
    if check_out_at.is_some() {
        return resp(409, json!({"message":"Kamu sudah absen pulang hari ini."}));
    }
    if break_start_at.is_some() && break_end_at.is_none() {
        return err_code(409, "still_on_break",
            "Kamu masih istirahat. Akhiri istirahat dulu sebelum absen pulang.");
    }
    let loc = match validate_location(&c, &user, &body) {
        Ok(v) => v,
        Err(r) => return r,
    };
    if let Err(r) = check_device(&c, user_id, &body) {
        return r;
    }
    if let Err(r) = verify_face(&c, user_id, &body) {
        return r;
    }
    let selfie = match require_selfie(&body, user_id, &today, "out") {
        Ok(v) => Some(v),
        Err(r) => return r,
    };
    let in_minutes = check_in_at.get(11..16).and_then(clock::parse_hhmm).unwrap_or(0);
    let out_minutes = clock::parse_hhmm(&now_hms[..5]).unwrap_or(in_minutes);
    let mut work = out_minutes - in_minutes;
    if work < 0 {
        work += 24 * 60; // shift malam melewati tengah malam
    }
    // Jam kerja bersih = total di kantor dikurangi istirahat.
    work = (work - break_minutes).max(0);
    let (selfie_path, selfie_hash) = match &selfie {
        Some((p, h)) => (Some(p.clone()), Some(h.clone())),
        None => (None, None),
    };
    let _ = c.execute(
        "UPDATE attendances SET check_out_at=?1,check_out_lat=?2,check_out_lng=?3,
           check_out_distance_m=?4,work_minutes=?5,selfie_out_path=?6,selfie_out_hash=?7,
           updated_at=datetime('now') WHERE id=?8",
        params![format!("{today} {now_hms}"), loc.lat, loc.lng, loc.distance_m,
                work, selfie_path, selfie_hash, att_id],
    );
    db::notify(&c, user_id, "Absen pulang berhasil",
        &format!("Absen pulang tercatat pukul {now_hms} WIB. Total kerja {work} menit."), "attendance");
    resp(200, json!({"message":"Absen pulang berhasil.","attendance":attendance_json(&c, att_id)}))
}

// ---------- Jam istirahat ----------

fn today_attendance(c: &rusqlite::Connection, user_id: i64, today: &str)
    -> Option<(i64, Option<String>, Option<String>, Option<String>, Option<String>)>
{
    c.query_row(
        "SELECT id,check_in_at,check_out_at,break_start_at,break_end_at
         FROM attendances WHERE user_id=?1 AND date=?2",
        params![user_id, today],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
    ).ok()
}

pub async fn break_start(request: Request) -> Response {
    let Some(user) = auth(&request) else { return unauthorized() };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let body = body_json(&request);
    let c = db::conn();
    if let Err(r) = check_device(&c, user_id, &body) {
        return r;
    }
    let (today, _, now_hms) = clock::now_wib();
    let Some((att_id, check_in_at, check_out_at, break_start_at, break_end_at)) =
        today_attendance(&c, user_id, &today) else {
        return err_code(409, "not_checked_in",
            "Kamu belum absen masuk hari ini. Istirahat hanya setelah absen masuk.");
    };
    if check_in_at.is_none() {
        return err_code(409, "not_checked_in",
            "Kamu belum absen masuk hari ini. Istirahat hanya setelah absen masuk.");
    }
    if check_out_at.is_some() {
        return err_code(409, "already_checked_out",
            "Kamu sudah absen pulang hari ini, tidak bisa mulai istirahat.");
    }
    if break_start_at.is_some() && break_end_at.is_none() {
        return err_code(409, "already_on_break", "Kamu sedang istirahat.");
    }
    if break_end_at.is_some() {
        return err_code(409, "break_already_taken",
            "Istirahat hari ini sudah selesai. Satu kali istirahat per hari.");
    }
    let _ = c.execute(
        "UPDATE attendances SET break_start_at=?1,updated_at=datetime('now') WHERE id=?2",
        params![format!("{today} {now_hms}"), att_id]);
    db::notify(&c, user_id, "Istirahat dimulai",
        &format!("Istirahat dimulai pukul {now_hms} WIB."), "attendance");
    resp(200, json!({"message":"Istirahat dimulai.","attendance":attendance_json(&c, att_id)}))
}

pub async fn break_end(request: Request) -> Response {
    let Some(user) = auth(&request) else { return unauthorized() };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let body = body_json(&request);
    let c = db::conn();
    if let Err(r) = check_device(&c, user_id, &body) {
        return r;
    }
    let (today, now_minutes, now_hms) = clock::now_wib();
    let Some((att_id, check_in_at, check_out_at, break_start_at, break_end_at)) =
        today_attendance(&c, user_id, &today) else {
        return err_code(409, "not_checked_in",
            "Kamu belum absen masuk hari ini.");
    };
    if check_in_at.is_none() || break_start_at.is_none() {
        return err_code(409, "not_on_break",
            "Kamu belum mulai istirahat, tidak bisa mengakhiri istirahat.");
    }
    if break_end_at.is_some() {
        return err_code(409, "break_already_taken", "Istirahat hari ini sudah selesai.");
    }
    if check_out_at.is_some() {
        return err_code(409, "already_checked_out",
            "Kamu sudah absen pulang hari ini.");
    }
    let start_minutes = break_start_at.as_deref()
        .and_then(|v| v.get(11..16)).and_then(clock::parse_hhmm)
        .unwrap_or(now_minutes);
    let mut break_minutes = now_minutes - start_minutes;
    if break_minutes < 0 {
        break_minutes += 24 * 60;
    }
    let _ = c.execute(
        "UPDATE attendances SET break_end_at=?1,break_minutes=?2,updated_at=datetime('now') WHERE id=?3",
        params![format!("{today} {now_hms}"), break_minutes, att_id]);
    db::notify(&c, user_id, "Istirahat selesai",
        &format!("Istirahat selesai pukul {now_hms} WIB. Durasi {break_minutes} menit."), "attendance");
    resp(200, json!({"message":"Istirahat selesai.","break_minutes":break_minutes,
        "attendance":attendance_json(&c, att_id)}))
}

pub async fn attendance_history(request: Request) -> Response {
    let Some(user) = auth(&request) else { return unauthorized() };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let month = month_param(&request);
    let c = db::conn();
    let ids: Vec<i64> = c.prepare(
        "SELECT id FROM attendances WHERE user_id=?1 AND substr(date,1,7)=?2 ORDER BY date DESC")
        .and_then(|mut s| s.query_map(params![user_id, month], |r| r.get(0))
            .map(|rows| rows.filter_map(|r| r.ok()).collect()))
        .unwrap_or_default();
    let history: Vec<Value> = ids.iter().map(|id| attendance_json(&c, *id)).collect();
    resp(200, json!({"month": month, "history": history}))
}

// ---------- Izin / cuti ----------

pub(crate) fn leave_json(c: &rusqlite::Connection, id: i64) -> Value {
    c.query_row(
        "SELECT id,type,start_date,end_date,reason,status,created_at,reviewed_by,reviewed_at,review_note,user_id FROM leave_requests WHERE id=?1",
        params![id],
        |r| Ok(json!({
            "id":r.get::<_,i64>(0)?,"type":r.get::<_,String>(1)?,
            "start_date":r.get::<_,String>(2)?,"end_date":r.get::<_,String>(3)?,
            "reason":r.get::<_,String>(4)?,"status":r.get::<_,String>(5)?,
            "created_at":r.get::<_,Option<String>>(6)?,
            "reviewed_by":r.get::<_,Option<i64>>(7)?,
            "reviewed_at":r.get::<_,Option<String>>(8)?,
            "review_note":r.get::<_,Option<String>>(9)?,
            "user_id":r.get::<_,i64>(10)?
        })),
    ).unwrap_or_else(|_| json!(null))
}

pub async fn create_leave(request: Request) -> Response {
    let Some(user) = auth(&request) else { return unauthorized() };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let body = body_json(&request);
    let kind = body["type"].as_str().unwrap_or_default().trim().to_lowercase();
    let start = body["start_date"].as_str().unwrap_or_default().trim();
    let end = body["end_date"].as_str().unwrap_or(start).trim();
    let reason = body["reason"].as_str().unwrap_or_default().trim();
    if !["izin", "sakit", "cuti"].contains(&kind.as_str()) {
        return resp(422, json!({"message":"Jenis pengajuan harus izin, sakit, atau cuti."}));
    }
    if !clock::valid_date(start) || !clock::valid_date(end) || end < start {
        return resp(422, json!({"message":"Tanggal mulai/selesai tidak valid."}));
    }
    if reason.is_empty() {
        return resp(422, json!({"message":"Alasan wajib diisi."}));
    }
    let c = db::conn();
    let overlap: i64 = c.query_row(
        "SELECT COUNT(*) FROM leave_requests WHERE user_id=?1 AND status!='ditolak'
           AND start_date<=?3 AND end_date>=?2",
        params![user_id, start, end], |r| r.get(0)).unwrap_or(0);
    if overlap > 0 {
        return resp(409, json!({"message":"Sudah ada pengajuan izin/cuti pada tanggal tersebut."}));
    }
    match c.execute(
        "INSERT INTO leave_requests(user_id,type,start_date,end_date,reason,status,created_at,updated_at)
         VALUES(?1,?2,?3,?4,?5,'pending',datetime('now'),datetime('now'))",
        params![user_id, kind, start, end, reason],
    ) {
        Ok(_) => {
            let id = c.last_insert_rowid();
            db::notify(&c, user_id, "Pengajuan terkirim",
                &format!("Pengajuan {kind} {start} s.d. {end} menunggu persetujuan."), "leave");
            resp(201, json!({"message":"Pengajuan izin/cuti terkirim.","leave":leave_json(&c, id)}))
        }
        Err(_) => resp(500, json!({"message":"Pengajuan gagal disimpan."})),
    }
}

pub async fn list_leave(request: Request) -> Response {
    let Some(user) = auth(&request) else { return unauthorized() };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let c = db::conn();
    let ids: Vec<i64> = c.prepare(
        "SELECT id FROM leave_requests WHERE user_id=?1 ORDER BY id DESC LIMIT 100")
        .and_then(|mut s| s.query_map(params![user_id], |r| r.get(0))
            .map(|rows| rows.filter_map(|r| r.ok()).collect()))
        .unwrap_or_default();
    let items: Vec<Value> = ids.iter().map(|id| leave_json(&c, *id)).collect();
    resp(200, json!({"leave_requests": items.clone(), "leaves": items}))
}

// ---------- Lembur ----------

pub(crate) fn overtime_json(c: &rusqlite::Connection, id: i64) -> Value {
    c.query_row(
        "SELECT id,date,start_time,end_time,hours,reason,status,amount,created_at,reviewed_by,reviewed_at,review_note,user_id FROM overtimes WHERE id=?1",
        params![id],
        |r| Ok(json!({
            "id":r.get::<_,i64>(0)?,"date":r.get::<_,String>(1)?,
            "start_time":r.get::<_,String>(2)?,"end_time":r.get::<_,String>(3)?,
            "hours":r.get::<_,f64>(4)?,"reason":r.get::<_,String>(5)?,
            "status":r.get::<_,String>(6)?,"amount":r.get::<_,i64>(7)?,
            "created_at":r.get::<_,Option<String>>(8)?,
            "reviewed_by":r.get::<_,Option<i64>>(9)?,
            "reviewed_at":r.get::<_,Option<String>>(10)?,
            "review_note":r.get::<_,Option<String>>(11)?,
            "user_id":r.get::<_,i64>(12)?
        })),
    ).unwrap_or_else(|_| json!(null))
}

/// Upah lembur per jam = gaji pokok / 173 x 1,5 (rumus umum PP 35/2021).
pub(crate) fn overtime_amount(base_salary: i64, hours: f64) -> i64 {
    ((base_salary as f64 / 173.0) * 1.5 * hours).round() as i64
}

pub async fn create_overtime(request: Request) -> Response {
    let Some(user) = auth(&request) else { return unauthorized() };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let body = body_json(&request);
    let date = body["date"].as_str().unwrap_or_default().trim();
    let start = body["start_time"].as_str().unwrap_or_default().trim();
    let end = body["end_time"].as_str().unwrap_or_default().trim();
    let reason = body["reason"].as_str().unwrap_or_default().trim();
    if !clock::valid_date(date) {
        return resp(422, json!({"message":"Tanggal lembur tidak valid."}));
    }
    let (Some(start_min), Some(end_min)) = (clock::parse_hhmm(start), clock::parse_hhmm(end)) else {
        return resp(422, json!({"message":"Jam mulai/selesai lembur tidak valid (format HH:MM)."}));
    };
    let mut minutes = end_min - start_min;
    if minutes <= 0 {
        minutes += 24 * 60;
    }
    if minutes > 12 * 60 {
        return resp(422, json!({"message":"Durasi lembur maksimal 12 jam."}));
    }
    if reason.is_empty() {
        return resp(422, json!({"message":"Alasan lembur wajib diisi."}));
    }
    let hours = (minutes as f64 / 60.0 * 100.0).round() / 100.0;
    let base_salary = user["base_salary"].as_i64().unwrap_or_else(db::default_base_salary);
    let amount = overtime_amount(base_salary, hours);
    let c = db::conn();
    match c.execute(
        "INSERT INTO overtimes(user_id,date,start_time,end_time,hours,reason,status,amount,created_at,updated_at)
         VALUES(?1,?2,?3,?4,?5,?6,'pending',?7,datetime('now'),datetime('now'))",
        params![user_id, date, start, end, hours, reason, amount],
    ) {
        Ok(_) => {
            let id = c.last_insert_rowid();
            db::notify(&c, user_id, "Pengajuan lembur terkirim",
                &format!("Lembur {date} {start}-{end} ({hours} jam) menunggu persetujuan."), "overtime");
            resp(201, json!({"message":"Pengajuan lembur terkirim.","overtime":overtime_json(&c, id)}))
        }
        Err(_) => resp(500, json!({"message":"Pengajuan lembur gagal disimpan."})),
    }
}

pub async fn list_overtime(request: Request) -> Response {
    let Some(user) = auth(&request) else { return unauthorized() };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let c = db::conn();
    let ids: Vec<i64> = c.prepare(
        "SELECT id FROM overtimes WHERE user_id=?1 ORDER BY id DESC LIMIT 100")
        .and_then(|mut s| s.query_map(params![user_id], |r| r.get(0))
            .map(|rows| rows.filter_map(|r| r.ok()).collect()))
        .unwrap_or_default();
    let items: Vec<Value> = ids.iter().map(|id| overtime_json(&c, *id)).collect();
    resp(200, json!({"overtimes": items}))
}

// ---------- Payroll & laporan ----------

pub(crate) struct MonthStats {
    pub(crate) present_days: i64,
    pub(crate) late_days: i64,
    pub(crate) late_minutes: i64,
    pub(crate) work_minutes: i64,
    pub(crate) leave_days: i64,
    pub(crate) overtime_hours_approved: f64,
    pub(crate) overtime_amount_approved: i64,
    pub(crate) overtime_hours_pending: f64,
    pub(crate) overtime_amount_pending: i64,
    pub(crate) break_minutes: i64,
    pub(crate) break_days: i64,
}

pub(crate) fn month_stats(c: &rusqlite::Connection, user_id: i64, month: &str) -> MonthStats {
    let one = |sql: &str| -> i64 {
        c.query_row(sql, params![user_id, month], |r| r.get(0)).unwrap_or(0)
    };
    let one_f = |sql: &str| -> f64 {
        c.query_row(sql, params![user_id, month], |r| r.get(0)).unwrap_or(0.0)
    };
    MonthStats {
        present_days: one("SELECT COUNT(*) FROM attendances WHERE user_id=?1 AND substr(date,1,7)=?2 AND check_in_at IS NOT NULL"),
        late_days: one("SELECT COUNT(*) FROM attendances WHERE user_id=?1 AND substr(date,1,7)=?2 AND status='telat'"),
        late_minutes: one("SELECT COALESCE(SUM(late_minutes),0) FROM attendances WHERE user_id=?1 AND substr(date,1,7)=?2"),
        work_minutes: one("SELECT COALESCE(SUM(work_minutes),0) FROM attendances WHERE user_id=?1 AND substr(date,1,7)=?2"),
        leave_days: one("SELECT COUNT(*) FROM leave_requests WHERE user_id=?1 AND substr(start_date,1,7)=?2 AND status='disetujui'"),
        overtime_hours_approved: one_f("SELECT COALESCE(SUM(hours),0) FROM overtimes WHERE user_id=?1 AND substr(date,1,7)=?2 AND status='disetujui'"),
        overtime_amount_approved: one("SELECT COALESCE(SUM(amount),0) FROM overtimes WHERE user_id=?1 AND substr(date,1,7)=?2 AND status='disetujui'"),
        overtime_hours_pending: one_f("SELECT COALESCE(SUM(hours),0) FROM overtimes WHERE user_id=?1 AND substr(date,1,7)=?2 AND status='pending'"),
        overtime_amount_pending: one("SELECT COALESCE(SUM(amount),0) FROM overtimes WHERE user_id=?1 AND substr(date,1,7)=?2 AND status='pending'"),
        break_minutes: one("SELECT COALESCE(SUM(break_minutes),0) FROM attendances WHERE user_id=?1 AND substr(date,1,7)=?2"),
        break_days: one("SELECT COUNT(*) FROM attendances WHERE user_id=?1 AND substr(date,1,7)=?2 AND break_end_at IS NOT NULL"),
    }
}

pub async fn payroll(request: Request) -> Response {
    let Some(user) = auth(&request) else { return unauthorized() };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let month = month_param(&request);
    let c = db::conn();
    let s = month_stats(&c, user_id, &month);
    let base_salary = user["base_salary"].as_i64().unwrap_or_else(db::default_base_salary);
    // Potongan telat: per menit = gaji pokok / (22 hari x 8 jam x 60 menit).
    let per_minute = base_salary as f64 / (22.0 * 8.0 * 60.0);
    let late_deduction = (per_minute * s.late_minutes as f64).round() as i64;
    let total = base_salary - late_deduction + s.overtime_amount_approved;
    resp(200, json!({
        "month": month, "period": month,
        "payroll": {
            "period": month, "basic_salary": base_salary, "allowance": 0,
            "overtime_pay": s.overtime_amount_approved,
            "deduction": late_deduction, "total": total,
            "status": "estimasi", "pay_date": null
        },
        "basic_salary": base_salary, "deduction": late_deduction,
        "overtime_pay": s.overtime_amount_approved, "total": total,
        "user": {"id": user_id, "name": user["name"], "position": user["position"]},
        "base_salary": base_salary,
        "present_days": s.present_days,
        "late_days": s.late_days,
        "late_minutes": s.late_minutes,
        "late_deduction": late_deduction,
        "overtime_hours_approved": s.overtime_hours_approved,
        "overtime_pay_approved": s.overtime_amount_approved,
        "overtime_hours_pending": s.overtime_hours_pending,
        "overtime_pay_pending": s.overtime_amount_pending,
        "total_pay": total,
        "formula": "total = gaji_pokok - (menit_telat x gaji_pokok/10560) + lembur_disetujui; upah lembur/jam = gaji_pokok/173 x 1,5"
    }))
}

pub async fn monthly_report(request: Request) -> Response {
    let Some(user) = auth(&request) else { return unauthorized() };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let month = month_param(&request);
    let c = db::conn();
    let s = month_stats(&c, user_id, &month);
    let ids: Vec<i64> = c.prepare(
        "SELECT id FROM attendances WHERE user_id=?1 AND substr(date,1,7)=?2 ORDER BY date ASC")
        .and_then(|mut st| st.query_map(params![user_id, month], |r| r.get(0))
            .map(|rows| rows.filter_map(|r| r.ok()).collect()))
        .unwrap_or_default();
    let days: Vec<Value> = ids.iter().map(|id| attendance_json(&c, *id)).collect();
    let leave_count: i64 = c.query_row(
        "SELECT COUNT(*) FROM leave_requests WHERE user_id=?1 AND substr(start_date,1,7)=?2",
        params![user_id, month], |r| r.get(0)).unwrap_or(0);
    resp(200, json!({
        "month": month,
        "present": s.present_days, "late": s.late_days,
        "leave": leave_count,
        "overtime_hours": s.overtime_hours_approved + s.overtime_hours_pending,
        "total_work_hours": (s.work_minutes as f64 / 60.0 * 100.0).round() / 100.0,
        "total_break_minutes": s.break_minutes,
        "break_days": s.break_days,
        "avg_break_minutes": if s.break_days > 0 {
            (s.break_minutes as f64 / s.break_days as f64 * 10.0).round() / 10.0
        } else { 0.0 },
        "summary": {
            "month": month,
            "present_days": s.present_days, "present": s.present_days,
            "late_days": s.late_days, "late": s.late_days,
            "leave": leave_count,
            "overtime_hours": s.overtime_hours_approved + s.overtime_hours_pending,
            "total_work_hours": (s.work_minutes as f64 / 60.0 * 100.0).round() / 100.0,
            "late_minutes": s.late_minutes,
            "work_minutes": s.work_minutes,
            "leave_requests": leave_count,
            "leave_approved": s.leave_days,
            "overtime_hours_approved": s.overtime_hours_approved,
            "overtime_hours_pending": s.overtime_hours_pending,
            "total_break_minutes": s.break_minutes,
            "break_days": s.break_days,
            "avg_break_minutes": if s.break_days > 0 {
                (s.break_minutes as f64 / s.break_days as f64 * 10.0).round() / 10.0
            } else { 0.0 }
        },
        "days": days
    }))
}

// ---------- Notifikasi ----------

pub async fn notifications(request: Request) -> Response {
    let Some(user) = auth(&request) else { return unauthorized() };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let c = db::conn();
    let mut items: Vec<Value> = Vec::new();
    if let Ok(mut stmt) = c.prepare(
        "SELECT id,title,body,type,is_read,created_at FROM notifications
         WHERE user_id=?1 ORDER BY id DESC LIMIT 100") {
        if let Ok(rows) = stmt.query_map(params![user_id], |r| {
            Ok(json!({
                "id":r.get::<_,i64>(0)?,"title":r.get::<_,String>(1)?,
                "body":r.get::<_,String>(2)?,"type":r.get::<_,String>(3)?,
                "is_read":r.get::<_,i64>(4)?==1,"read":r.get::<_,i64>(4)?==1,"created_at":r.get::<_,Option<String>>(5)?
            }))
        }) {
            items = rows.filter_map(|r| r.ok()).collect();
        }
    }
    let unread: i64 = c.query_row(
        "SELECT COUNT(*) FROM notifications WHERE user_id=?1 AND is_read=0",
        params![user_id], |r| r.get(0)).unwrap_or(0);
    resp(200, json!({"notifications": items, "unread_count": unread}))
}

pub async fn read_notifications(request: Request) -> Response {
    let Some(user) = auth(&request) else { return unauthorized() };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let body = body_json(&request);
    let c = db::conn();
    // Tanpa id = tandai semua terbaca; dengan id/ids = yang disebut saja.
    let mut ids: Vec<i64> = Vec::new();
    if let Some(id) = body["id"].as_i64() {
        ids.push(id);
    }
    if let Some(arr) = body["ids"].as_array() {
        ids.extend(arr.iter().filter_map(|v| v.as_i64()));
    }
    let updated = if ids.is_empty() {
        c.execute(
            "UPDATE notifications SET is_read=1,updated_at=datetime('now') WHERE user_id=?1 AND is_read=0",
            params![user_id]).unwrap_or(0)
    } else {
        let mut n = 0;
        for id in &ids {
            n += c.execute(
                "UPDATE notifications SET is_read=1,updated_at=datetime('now') WHERE user_id=?1 AND id=?2 AND is_read=0",
                params![user_id, id]).unwrap_or(0);
        }
        n
    };
    resp(200, json!({"message":"Notifikasi ditandai terbaca.","updated":updated}))
}
