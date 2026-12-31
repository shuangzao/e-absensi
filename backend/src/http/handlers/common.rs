use laravel::prelude::*;
use serde_json::{Value, json};

use crate::repositories::{Insert, Select, Update, col, now, raw};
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

/// Repository lokal: perangkat terikat pengguna (None = pengguna
/// tidak ditemukan, Some(None) = belum terikat).
fn bound_device(c: &rusqlite::Connection, user_id: i64) -> Option<Option<String>> {
    Select::table("users")
        .columns(vec![col("device_id")])
        .where_eq("id", user_id)
        .first(c, |r| r.get(0))
        .ok()
}

/// Repository lokal: tandai perangkat asing.
fn flag_device(c: &rusqlite::Connection, user_id: i64) {
    let _ = Update::table("users")
        .set("device_flagged", 1i64)
        .set_expr("updated_at", now())
        .where_eq("id", user_id)
        .execute(c);
}

/// Saat register/login: ikat perangkat pertama; perangkat berbeda
/// ditandai (device_flagged) tetapi login tetap boleh agar pengguna
/// bisa melihat status — check-in dari perangkat asing ditolak.
pub(crate) fn bind_or_flag_device(c: &rusqlite::Connection, user_id: i64, device: Option<&str>) {
    let Some(device) = device else { return };
    let bound: Option<Option<String>> = bound_device(c, user_id);
    match bound {
        Some(None) => {
            let _ = Update::table("users")
                .set("device_id", device)
                .set_expr("device_bound_at", now())
                .set_expr("updated_at", now())
                .where_eq("id", user_id)
                .execute(c);
        }
        Some(Some(existing)) if existing != device => flag_device(c, user_id),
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
    let bound: Option<Option<String>> = bound_device(c, user_id);
    if let Some(Some(existing)) = bound {
        if existing != device {
            flag_device(c, user_id);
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
    let _ = Insert::into("tokens")
        .value("token_hash", authsvc::sha256_hex(&token))
        .value("user_id", user_id)
        .value("device_id", device)
        .expr("expires_at", raw("datetime('now','+30 days')"))
        .expr("created_at", now())
        .expr("updated_at", now())
        .execute(c);
    token
}

/// Repository lokal: satu query untuk JSON pengguna (termasuk
/// atasan, kantor, shift, jumlah bawahan, status wajah) — dipakai
/// satuan maupun daftar agar daftar karyawan tidak menjadi N+1.
/// Join + subquery agregat disusun lewat builder (join/columns raw).
fn user_select() -> Select {
    Select::table("users u")
        .columns(vec![
            col("u.id"), col("u.name"), col("u.username"), col("u.email"),
            col("u.role"), col("u.position"), col("u.office_id"),
            col("u.shift_id"), col("u.base_salary"), col("u.device_id"),
            col("u.device_flagged"), raw("ft.id IS NOT NULL"),
            col("u.supervisor_id"), raw("COALESCE(sub.cnt,0)"),
            raw("ft.pin_hash IS NOT NULL"), raw("COALESCE(pfc.cnt,0) > 0"),
            col("u.employee_number"), col("u.avatar_path"), col("u.phone"),
            col("u.address"), col("u.division"),
            col("sup.id"), col("sup.name"), col("sup.username"),
            col("sup.position"), col("sup.role"), col("sup.employee_number"),
            col("sup.avatar_path"), col("o.name"), col("s.name"),
            col("u.account_status"), col("u.registration_reviewed_at"),
            col("u.registration_review_note"),
        ])
        .join("LEFT JOIN face_templates ft ON ft.user_id=u.id")
        .join("LEFT JOIN (SELECT supervisor_id,COUNT(*) AS cnt FROM users \
                WHERE supervisor_id IS NOT NULL GROUP BY supervisor_id) sub \
                ON sub.supervisor_id=u.id")
        .join("LEFT JOIN (SELECT user_id,COUNT(*) AS cnt FROM face_change_requests \
                WHERE status='pending' GROUP BY user_id) pfc \
                ON pfc.user_id=u.id")
        .join("LEFT JOIN users sup ON sup.id=u.supervisor_id")
        .join("LEFT JOIN offices o ON o.id=u.office_id")
        .join("LEFT JOIN shifts s ON s.id=u.shift_id")
}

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
        "shift_name":r.get::<_,Option<String>>(29)?,
        "account_status":r.get::<_,String>(30)?,
        "registration_reviewed_at":r.get::<_,Option<String>>(31)?,
        "registration_review_note":r.get::<_,Option<String>>(32)?
    }))
}

pub(crate) fn user_json(c: &rusqlite::Connection, id: i64) -> Value {
    // Query dulu: nomor pegawai hampir selalu sudah ada, jadi
    // ensure_employee_number (query tambahan) hanya jalan bila
    // memang kosong — bukan di setiap request.
    let mut user = user_select()
        .where_eq("u.id", id)
        .first(c, user_from_row)
        .unwrap_or_else(|_| json!(null));
    if user["id"].as_i64().is_some()
        && user["account_status"].as_str() == Some("approved")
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
    user_select().order_by(order).get(c, user_from_row)
}

fn office_from_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Value> {
    Ok(json!({
        "id":r.get::<_,i64>(0)?,"name":r.get::<_,String>(1)?,
        "address":r.get::<_,String>(2)?,"latitude":r.get::<_,f64>(3)?,"lat":r.get::<_,f64>(3)?,
        "longitude":r.get::<_,f64>(4)?,"lng":r.get::<_,f64>(4)?,
        "radius_m":r.get::<_,i64>(5)?,"radius":r.get::<_,i64>(5)?
    }))
}

/// Repository lokal: query kantor untuk presenter JSON.
fn office_select() -> Select {
    Select::table("offices").columns(vec![
        col("id"), col("name"), col("address"), col("latitude"),
        col("longitude"), col("radius_m"),
    ])
}

pub(crate) fn office_json(c: &rusqlite::Connection, id: i64) -> Value {
    office_select()
        .where_eq("id", id)
        .first(c, office_from_row)
        .unwrap_or_else(|_| json!(null))
}

pub(crate) fn offices_json(c: &rusqlite::Connection) -> Vec<Value> {
    office_select().order_by("id").get(c, office_from_row)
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

/// Repository lokal: query shift untuk presenter JSON.
fn shift_select() -> Select {
    Select::table("shifts").columns(vec![
        col("id"), col("name"), col("start_time"), col("end_time"),
        col("late_tolerance_minutes"), col("break_start_time"),
        col("break_end_time"), col("break_duration_minutes"),
    ])
}

pub(crate) fn shift_json(c: &rusqlite::Connection, id: i64) -> Value {
    shift_select()
        .where_eq("id", id)
        .first(c, shift_from_row)
        .unwrap_or_else(|_| json!(null))
}

pub(crate) fn shifts_json(c: &rusqlite::Connection) -> Vec<Value> {
    shift_select().order_by("id").get(c, shift_from_row)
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

