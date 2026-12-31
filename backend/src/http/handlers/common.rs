//! Adaptasi HTTP bersama: respons, guard Bearer/admin, gerbang
//! perangkat anti-titip, token, dan presenter yang diteruskan ke
//! repository (ORM/query builder bawaan Laravel-Rust).

use laravel::prelude::*;
use serde_json::{json, Value};

use crate::repositories::{offices, users};
use crate::services::clock;

pub(crate) fn resp(status: u16, body: Value) -> Response {
    Response::new(Json(body))
        .with_status(status)
        .with_header("x-content-type-options", "nosniff")
        .with_header("referrer-policy", "no-referrer")
        .with_header("x-frame-options", "DENY")
}

/// HSTS hanya bila request benar-benar datang lewat HTTPS
/// (proxy meneruskan X-Forwarded-Proto: https). Tanpa itu header
/// tidak dikirim agar HTTP lokal tidak terkunci browser.
pub(crate) fn with_hsts(request: &Request, response: Response) -> Response {
    if crate::http::v020_common::request_is_https(request) {
        response.with_header(
            "strict-transport-security",
            "max-age=31536000; includeSubDomains",
        )
    } else {
        response
    }
}

pub(crate) fn body_json(request: &Request) -> Value {
    request
        .content()
        .and_then(|b| serde_json::from_slice(b).ok())
        .unwrap_or_else(|| json!({}))
}

/// Guard Bearer: token acak 256-bit, yang disimpan hanya hash-nya,
/// kedaluwarsa 30 hari (dicek di repository pengguna).
pub(crate) async fn auth(request: &Request) -> Option<Value> {
    let token = request
        .bearer_token()
        .map(str::trim)
        .filter(|v| v.len() >= 32)?;
    users::user_by_token(token).await
}

pub(crate) fn unauthorized() -> Response {
    resp(401, json!({"message":"Masuk dulu."}))
}

/// Guard API admin (Bearer role admin): 401 belum masuk, 403 bukan admin.
pub(crate) async fn admin_user(request: &Request) -> Result<Value, Response> {
    match auth(request).await {
        Some(user)
            if crate::domain::rbac::Role::parse(user["role"].as_str().unwrap_or_default())
                .is_admin_like() =>
        {
            Ok(user)
        }
        Some(_) => Err(err_code(
            403,
            "admin_only",
            "Hanya admin yang boleh mengakses ini.",
        )),
        None => Err(unauthorized()),
    }
}

/// Error terstruktur: `code`/`reason` stabil untuk klien, `message`
/// bahasa Indonesia untuk ditampilkan apa adanya.
pub(crate) fn err_code(status: u16, code: &str, message: &str) -> Response {
    resp(
        status,
        json!({"message": message, "code": code, "reason": code}),
    )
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
    api_resp(
        status,
        json!({"message": message, "code": code, "reason": code}),
    )
}

// ---------- Anti titip absen: ikatan perangkat ----------

pub(crate) fn device_id_from(body: &Value) -> Option<String> {
    body["device_id"]
        .as_str()
        .map(str::trim)
        .filter(|v| v.len() >= 8 && v.len() <= 256)
        .map(str::to_string)
}

/// Saat register/login: ikat perangkat pertama; perangkat berbeda
/// ditandai (device_flagged) tetapi login tetap boleh agar pengguna
/// bisa melihat status — check-in dari perangkat asing ditolak.
pub(crate) async fn bind_or_flag_device(user_id: i64, device: Option<&str>) {
    let Some(device) = device else { return };
    match users::bound_device(user_id).await {
        Some(None) => users::bind_device(user_id, device).await,
        Some(Some(existing)) if existing != device => users::flag_device(user_id).await,
        _ => {}
    }
}

/// Gerbang perangkat untuk absensi. Wajib ada, wajib sama dengan yang
/// terikat; belum terikat = ikat sekarang (setelah wajah terverifikasi
/// pemanggil memanggil bind_or_flag_device).
pub(crate) async fn check_device(user_id: i64, body: &Value) -> Result<String, ApiError> {
    let Some(device) = device_id_from(body) else {
        return Err(api_err_code(
            422,
            "device_required",
            "Identitas perangkat wajib dikirim untuk absensi.",
        ));
    };
    if let Some(Some(existing)) = users::bound_device(user_id).await {
        if existing != device {
            users::flag_device(user_id).await;
            return Err(api_err_code(
                422,
                "device_mismatch",
                "Akun ini terikat ke perangkat lain. Absensi hanya boleh dari perangkat terdaftar; hubungi admin bila ganti HP.",
            ));
        }
    }
    Ok(device)
}

pub(crate) async fn issue_token(user_id: i64) -> String {
    users::issue_token(user_id, None).await
}

pub(crate) async fn issue_token_device(user_id: i64, device: Option<&str>) -> String {
    users::issue_token(user_id, device).await
}

/// JSON pengguna untuk klien non-admin: tanpa gaji pokok.
pub(crate) async fn user_json(id: i64) -> Value {
    users::strip_base_salary(users::user_json(id).await)
}

/// JSON pengguna lengkap (termasuk gaji pokok) HANYA panel/API
/// owner-HR yang sudah memeriksa admin-like.
pub(crate) async fn user_json_admin(id: i64) -> Value {
    users::user_json(id).await
}

/// Semua pengguna dalam satu query. `order` hanya dari daftar putih
/// internal (bukan masukan pengguna).
pub(crate) async fn users_json(order: &str) -> Vec<Value> {
    users::users_json(order)
        .await
        .into_iter()
        .map(users::strip_base_salary)
        .collect()
}

/// Daftar pengguna lengkap hanya untuk panel owner-HR.
pub(crate) async fn users_json_admin(order: &str) -> Vec<Value> {
    users::users_json(order).await
}

pub(crate) async fn office_json(id: i64) -> Value {
    offices::office_json(id).await
}

pub(crate) async fn offices_json() -> Vec<Value> {
    offices::offices_json().await
}

pub(crate) async fn shift_json(id: i64) -> Value {
    offices::shift_json(id).await
}

pub(crate) async fn shifts_json() -> Vec<Value> {
    offices::shifts_json().await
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
        (percent_decode(k) == key).then(|| percent_decode(v))
    })
}

/// Percent-decode query string (+ = spasi); urutan %xx tidak sah
/// dibiarkan apa adanya, hasil bukan UTF-8 diganti lossy.
fn percent_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                let hex = |b: u8| (b as char).to_digit(16);
                match (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                    (Some(hi), Some(lo)) => {
                        out.push((hi * 16 + lo) as u8);
                        i += 3;
                    }
                    _ => {
                        out.push(bytes[i]);
                        i += 1;
                    }
                }
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub(crate) fn month_param(request: &Request) -> String {
    query_param(request, "month")
        .filter(|m| clock::valid_month(m))
        .unwrap_or_else(clock::month_wib)
}
