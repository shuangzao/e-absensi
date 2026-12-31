use laravel::prelude::*;
use rusqlite::params;
use serde_json::{Value, json};

use crate::services::{auth as authsvc, clock, db};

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

/// Guard API admin (Bearer role admin): 401 belum masuk, 403 bukan admin.
pub(crate) fn admin_user(request: &Request) -> Result<Value, Response> {
    match auth(request) {
        Some(user) if user["role"].as_str() == Some("admin") => Ok(user),
        Some(_) => Err(err_code(403, "admin_only", "Hanya admin yang boleh mengakses ini.")),
        None => Err(unauthorized()),
    }
}

/// Error terstruktur: `code`/`reason` stabil untuk klien, `message`
/// bahasa Indonesia untuk ditampilkan apa adanya.
pub(crate) fn err_code(status: u16, code: &str, message: &str) -> Response {
    resp(status, json!({"message": message, "code": code, "reason": code}))
}

/// Error API terstruktur untuk inti absensi bersama (online + offline
/// sync): handler mengubahnya jadi Response, sync melaporkannya per event.
#[derive(Clone)]
pub(crate) struct ApiError {
    pub(crate) status: u16,
    pub(crate) body: Value,
}

impl ApiError {
    pub(crate) fn into_response(self) -> Response {
        resp(self.status, self.body)
    }
}

pub(crate) fn api_resp(status: u16, body: Value) -> ApiError {
    ApiError { status, body }
}

pub(crate) fn api_err_code(status: u16, code: &str, message: &str) -> ApiError {
    api_resp(status, json!({"message": message, "code": code, "reason": code}))
}

// ---------- Anti titip absen: ikatan perangkat ----------

pub(crate) fn device_id_from(body: &Value) -> Option<String> {
    body["device_id"].as_str()
        .map(str::trim)
        .filter(|v| v.len() >= 8 && v.len() <= 256)
        .map(str::to_string)
}

/// Saat register/login: ikat perangkat pertama; perangkat berbeda
/// ditandai (device_flagged) tetapi login tetap boleh agar pengguna
/// bisa melihat status — check-in dari perangkat asing ditolak.
pub(crate) fn bind_or_flag_device(c: &rusqlite::Connection, user_id: i64, device: Option<&str>) {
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
pub(crate) fn check_device(c: &rusqlite::Connection, user_id: i64, body: &Value) -> Result<String, ApiError> {
    let Some(device) = device_id_from(body) else {
        return Err(api_err_code(422, "device_required",
            "Identitas perangkat wajib dikirim untuk absensi."));
    };
    let bound: Option<Option<String>> = c.query_row(
        "SELECT device_id FROM users WHERE id=?1", params![user_id], |r| r.get(0)).ok();
    if let Some(Some(existing)) = bound {
        if existing != device {
            let _ = c.execute(
                "UPDATE users SET device_flagged=1,updated_at=datetime('now') WHERE id=?1",
                params![user_id]);
            return Err(api_err_code(422, "device_mismatch",
                "Akun ini terikat ke perangkat lain. Absensi hanya boleh dari perangkat terdaftar; hubungi admin bila ganti HP."));
        }
    }
    Ok(device)
}

pub(crate) fn issue_token(c: &rusqlite::Connection, user_id: i64) -> String {
    issue_token_device(c, user_id, None)
}

pub(crate) fn issue_token_device(c: &rusqlite::Connection, user_id: i64, device: Option<&str>) -> String {
    let token = authsvc::random_token();
    let _ = c.execute(
        "INSERT INTO tokens(token_hash,user_id,device_id,expires_at,created_at,updated_at)
         VALUES(?1,?2,?3,datetime('now','+30 days'),datetime('now'),datetime('now'))",
        params![authsvc::sha256_hex(&token), user_id, device],
    );
    token
}

/// Satu query untuk JSON pengguna (termasuk atasan, kantor, shift,
/// jumlah bawahan, status wajah) — dipakai satuan maupun daftar
/// agar daftar karyawan tidak menjadi N+1.
const USER_SELECT: &str = "SELECT u.id,u.name,u.username,u.email,u.role,u.position,
        u.office_id,u.shift_id,u.base_salary,u.device_id,u.device_flagged,
        ft.id IS NOT NULL,u.supervisor_id,COALESCE(sub.cnt,0),
        ft.pin_hash IS NOT NULL,COALESCE(pfc.cnt,0) > 0,
        u.employee_number,u.avatar_path,u.phone,u.address,u.division,
        sup.id,sup.name,sup.username,sup.position,sup.role,
        sup.employee_number,sup.avatar_path,o.name,s.name
     FROM users u
     LEFT JOIN face_templates ft ON ft.user_id=u.id
     LEFT JOIN (SELECT supervisor_id,COUNT(*) AS cnt FROM users
                WHERE supervisor_id IS NOT NULL GROUP BY supervisor_id) sub
       ON sub.supervisor_id=u.id
     LEFT JOIN (SELECT user_id,COUNT(*) AS cnt FROM face_change_requests
                WHERE status='pending' GROUP BY user_id) pfc
       ON pfc.user_id=u.id
     LEFT JOIN users sup ON sup.id=u.supervisor_id
     LEFT JOIN offices o ON o.id=u.office_id
     LEFT JOIN shifts s ON s.id=u.shift_id";

fn user_from_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Value> {
    let role = r.get::<_, String>(4)?;
    let subordinate_count = r.get::<_, i64>(13)?;
    let supervisor = match r.get::<_, Option<i64>>(21)? {
        Some(id) => json!({
            "id": id,
            "name": r.get::<_, Option<String>>(22)?,
            "username": r.get::<_, Option<String>>(23)?,
            "position": r.get::<_, Option<String>>(24)?,
            "role": r.get::<_, Option<String>>(25)?,
            "employee_number": r.get::<_, Option<String>>(26)?,
            "avatar_url": crate::services::files::url_of(
                "avatars", r.get::<_, Option<String>>(27)?.as_deref())
        }),
        None => json!(null),
    };
    Ok(json!({
        "id":r.get::<_,i64>(0)?,"name":r.get::<_,String>(1)?,
        "username":r.get::<_,String>(2)?,"email":r.get::<_,Option<String>>(3)?,
        "role":role.clone(),"position":r.get::<_,String>(5)?,
        "office_id":r.get::<_,Option<i64>>(6)?,"shift_id":r.get::<_,Option<i64>>(7)?,
        "base_salary":r.get::<_,i64>(8)?,
        "device_bound":r.get::<_,Option<String>>(9)?.is_some(),
        "device_flagged":r.get::<_,i64>(10)?==1,
        "face_enrolled":r.get::<_,i64>(11)?==1,
        "supervisor_id":r.get::<_,Option<i64>>(12)?,
        "subordinate_count":subordinate_count,
        "is_supervisor":subordinate_count > 0 || role == "atasan",
        "face_pin_set":r.get::<_,i64>(14)?==1,
        "pending_face_change":r.get::<_,i64>(15)?==1,
        "employee_number":r.get::<_,Option<String>>(16)?,
        "avatar_url":crate::services::files::url_of(
            "avatars", r.get::<_,Option<String>>(17)?.as_deref()),
        "phone":r.get::<_,String>(18)?,
        "address":r.get::<_,String>(19)?,
        "division":r.get::<_,String>(20)?,
        "supervisor_name":supervisor["name"].clone(),
        "supervisor":supervisor,
        "office_name":r.get::<_,Option<String>>(28)?,
        "shift_name":r.get::<_,Option<String>>(29)?
    }))
}

pub(crate) fn user_json(c: &rusqlite::Connection, id: i64) -> Value {
    // Query dulu: nomor pegawai hampir selalu sudah ada, jadi
    // ensure_employee_number (query tambahan) hanya jalan bila
    // memang kosong — bukan di setiap request.
    let mut user = c
        .query_row(
            &format!("{USER_SELECT} WHERE u.id=?1"),
            params![id],
            user_from_row,
        )
        .unwrap_or_else(|_| json!(null));
    if user["id"].as_i64().is_some()
        && user["employee_number"].as_str().is_none_or(|v| v.trim().is_empty())
    {
        user["employee_number"] = json!(db::ensure_employee_number(c, id));
    }
    user
}

/// Semua pengguna dalam satu query. `order` hanya dari daftar putih
/// internal (bukan masukan pengguna).
pub(crate) fn users_json(c: &rusqlite::Connection, order: &str) -> Vec<Value> {
    db::backfill_employee_numbers(c);
    let order = match order {
        "name" => "u.name ASC",
        _ => "u.role DESC, u.name ASC",
    };
    let sql = format!("{USER_SELECT} ORDER BY {order}");
    match c.prepare_cached(&sql) {
        Ok(mut stmt) => stmt
            .query_map([], user_from_row)
            .map(|rows| rows.filter_map(|r| r.ok()).collect())
            .unwrap_or_default(),
        Err(_) => Vec::new(),
    }
}

fn office_from_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Value> {
    Ok(json!({
        "id":r.get::<_,i64>(0)?,"name":r.get::<_,String>(1)?,
        "address":r.get::<_,String>(2)?,"latitude":r.get::<_,f64>(3)?,"lat":r.get::<_,f64>(3)?,
        "longitude":r.get::<_,f64>(4)?,"lng":r.get::<_,f64>(4)?,
        "radius_m":r.get::<_,i64>(5)?,"radius":r.get::<_,i64>(5)?
    }))
}

pub(crate) fn office_json(c: &rusqlite::Connection, id: i64) -> Value {
    c.query_row(
        "SELECT id,name,address,latitude,longitude,radius_m FROM offices WHERE id=?1",
        params![id],
        office_from_row,
    )
    .unwrap_or_else(|_| json!(null))
}

pub(crate) fn offices_json(c: &rusqlite::Connection) -> Vec<Value> {
    match c.prepare_cached(
        "SELECT id,name,address,latitude,longitude,radius_m FROM offices ORDER BY id",
    ) {
        Ok(mut stmt) => stmt
            .query_map([], office_from_row)
            .map(|rows| rows.filter_map(|r| r.ok()).collect())
            .unwrap_or_default(),
        Err(_) => Vec::new(),
    }
}

fn shift_from_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Value> {
    Ok(json!({
        "id":r.get::<_,i64>(0)?,"name":r.get::<_,String>(1)?,
        "start_time":r.get::<_,String>(2)?,"end_time":r.get::<_,String>(3)?,
        "late_tolerance_minutes":r.get::<_,i64>(4)?,
        "break_start_time":r.get::<_,String>(5)?,
        "break_end_time":r.get::<_,String>(6)?,
        "break_duration_minutes":r.get::<_,i64>(7)?
    }))
}

pub(crate) fn shift_json(c: &rusqlite::Connection, id: i64) -> Value {
    c.query_row(
        "SELECT id,name,start_time,end_time,late_tolerance_minutes,break_start_time,break_end_time,break_duration_minutes FROM shifts WHERE id=?1",
        params![id],
        shift_from_row,
    )
    .unwrap_or_else(|_| json!(null))
}

pub(crate) fn shifts_json(c: &rusqlite::Connection) -> Vec<Value> {
    match c.prepare_cached(
        "SELECT id,name,start_time,end_time,late_tolerance_minutes,break_start_time,break_end_time,break_duration_minutes FROM shifts ORDER BY id",
    ) {
        Ok(mut stmt) => stmt
            .query_map([], shift_from_row)
            .map(|rows| rows.filter_map(|r| r.ok()).collect())
            .unwrap_or_default(),
        Err(_) => Vec::new(),
    }
}

/// Rentang tanggal [awal, awal bulan berikut) untuk filter bulan
/// yang bisa memakai indeks (pengganti substr(date,1,7)=?).
pub(crate) fn month_range(month: &str) -> (String, String) {
    crate::services::clock::month_range(month)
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

