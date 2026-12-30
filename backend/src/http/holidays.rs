//! Handler kalender hari libur: baca untuk semua pengguna masuk,
//! CRUD khusus admin (API JSON; halaman web di admin.rs).

use laravel::prelude::*;
use rusqlite::params;
use serde_json::{Value, json};

use crate::http::handlers::{
    admin_user, auth, body_json, err_code, month_param, query_param, resp, unauthorized,
};
use crate::services::{clock, db};

pub(crate) fn holiday_json(c: &rusqlite::Connection, id: i64) -> Value {
    c.query_row(
        "SELECT id,date,name,description,created_by,created_at,updated_at FROM holidays WHERE id=?1",
        params![id],
        |r| Ok(json!({
            "id": r.get::<_, i64>(0)?, "date": r.get::<_, String>(1)?,
            "name": r.get::<_, String>(2)?, "description": r.get::<_, String>(3)?,
            "created_by": r.get::<_, Option<i64>>(4)?,
            "created_at": r.get::<_, Option<String>>(5)?,
            "updated_at": r.get::<_, Option<String>>(6)?,
        })),
    )
    .unwrap_or_else(|_| json!(null))
}

pub(crate) fn holidays_data(c: &rusqlite::Connection, month: &str) -> Value {
    let ids: Vec<i64> = c
        .prepare("SELECT id FROM holidays WHERE substr(date,1,7)=?1 ORDER BY date")
        .and_then(|mut s| {
            s.query_map(params![month], |r| r.get(0))
                .map(|rows| rows.filter_map(|r| r.ok()).collect())
        })
        .unwrap_or_default();
    json!(ids.iter().map(|id| holiday_json(c, *id)).collect::<Vec<_>>())
}

pub async fn list(request: Request) -> Response {
    if auth(&request).is_none() {
        return unauthorized();
    }
    let month = month_param(&request);
    let c = db::conn();
    resp(200, json!({"month": month, "holidays": holidays_data(&c, &month)}))
}

pub(crate) fn save_holiday(
    c: &rusqlite::Connection,
    id: Option<i64>,
    body: &Value,
    admin_id: i64,
) -> Result<Value, Response> {
    let date = body["date"].as_str().unwrap_or_default().trim();
    let name = body["name"].as_str().unwrap_or_default().trim();
    let description = body["description"].as_str().unwrap_or_default().trim();
    if !clock::valid_date(date) || name.is_empty() {
        return Err(err_code(422, "validation", "Tanggal dan nama hari libur wajib valid."));
    }
    let result = match id {
        Some(id) => c.execute(
            "UPDATE holidays SET date=?1,name=?2,description=?3,updated_at=datetime('now') WHERE id=?4",
            params![date, name, description, id]),
        None => c.execute(
            "INSERT INTO holidays(date,name,description,created_by,created_at,updated_at)
             VALUES(?1,?2,?3,?4,datetime('now'),datetime('now'))",
            params![date, name, description, admin_id]),
    };
    match result {
        Ok(0) => Err(err_code(404, "not_found", "Hari libur tidak ditemukan.")),
        Ok(_) => Ok(holiday_json(c, id.unwrap_or_else(|| c.last_insert_rowid()))),
        Err(_) => Err(err_code(409, "conflict", "Tanggal itu sudah tercatat sebagai hari libur.")),
    }
}

fn path_id(request: &Request, segment: usize) -> Option<i64> {
    request.path().split('/').filter(|v| !v.is_empty()).nth(segment)
        .and_then(|v| v.parse::<i64>().ok())
}

pub async fn admin_list(request: Request) -> Response {
    if let Err(r) = admin_user(&request) {
        return r;
    }
    // Tanpa month = semua libur mendatang + bulan ini; dengan month = bulan itu.
    let c = db::conn();
    if query_param(&request, "month").is_some() {
        let month = month_param(&request);
        return resp(200, json!({"month": month, "holidays": holidays_data(&c, &month)}));
    }
    let ids: Vec<i64> = c
        .prepare("SELECT id FROM holidays ORDER BY date")
        .and_then(|mut s| {
            s.query_map([], |r| r.get(0)).map(|rows| rows.filter_map(|r| r.ok()).collect())
        })
        .unwrap_or_default();
    resp(200, json!({
        "holidays": ids.iter().map(|id| holiday_json(&c, *id)).collect::<Vec<_>>()
    }))
}

pub async fn admin_create(request: Request) -> Response {
    let admin = match admin_user(&request) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let c = db::conn();
    match save_holiday(&c, None, &body_json(&request), admin["id"].as_i64().unwrap_or_default()) {
        Ok(holiday) => resp(201, json!({"message":"Hari libur ditambahkan.","holiday":holiday})),
        Err(r) => r,
    }
}

pub async fn admin_update(request: Request) -> Response {
    let admin = match admin_user(&request) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let c = db::conn();
    match save_holiday(&c, path_id(&request, 3), &body_json(&request),
                       admin["id"].as_i64().unwrap_or_default()) {
        Ok(holiday) => resp(200, json!({"message":"Hari libur diperbarui.","holiday":holiday})),
        Err(r) => r,
    }
}

pub async fn admin_delete(request: Request) -> Response {
    if let Err(r) = admin_user(&request) {
        return r;
    }
    let c = db::conn();
    let Some(id) = path_id(&request, 3) else {
        return err_code(404, "not_found", "Hari libur tidak ditemukan.");
    };
    match c.execute("DELETE FROM holidays WHERE id=?1", params![id]) {
        Ok(0) => err_code(404, "not_found", "Hari libur tidak ditemukan."),
        Ok(_) => resp(200, json!({"message":"Hari libur dihapus.","id":id})),
        Err(_) => err_code(500, "server_error", "Hari libur gagal dihapus."),
    }
}

