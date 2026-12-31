//! Handler kalender hari libur: baca untuk semua pengguna masuk,
//! CRUD khusus admin (API JSON; halaman web di admin.rs).
//!
//! Tiap hari libur boleh punya surat keterangan: `letter_name` +
//! `letter_url` (tautan luar) atau berkas unggahan
//! (`letter_base64` + `letter_mime`, PDF/DOCX/gambar maks 5 MB)
//! yang kemudian dilayani di `/files/letters/...`.

use laravel::prelude::*;
use rusqlite::params;
use serde_json::{Value, json};

use crate::http::handlers::{
    admin_user, auth, body_json, err_code, month_param, month_range, query_param, resp,
    unauthorized,
};
use crate::services::{clock, db, files};

const HOLIDAY_SELECT: &str = "SELECT id,date,name,description,created_by,created_at,updated_at,
        letter_name,letter_url,letter_path FROM holidays";

fn holiday_from_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Value> {
    let letter_path = r.get::<_, Option<String>>(9)?;
    let letter_url = match files::url_of("letters", letter_path.as_deref()) {
        Some(url) => Some(url),
        None => r.get::<_, Option<String>>(8)?,
    };
    Ok(json!({
        "id": r.get::<_, i64>(0)?, "date": r.get::<_, String>(1)?,
        "name": r.get::<_, String>(2)?, "description": r.get::<_, String>(3)?,
        "created_by": r.get::<_, Option<i64>>(4)?,
        "created_at": r.get::<_, Option<String>>(5)?,
        "updated_at": r.get::<_, Option<String>>(6)?,
        "letter_name": r.get::<_, Option<String>>(7)?,
        "letter_url": letter_url,
    }))
}

pub(crate) fn holiday_json(c: &rusqlite::Connection, id: i64) -> Value {
    c.query_row(&format!("{HOLIDAY_SELECT} WHERE id=?1"), params![id], holiday_from_row)
        .unwrap_or_else(|_| json!(null))
}

fn holidays_query(
    c: &rusqlite::Connection,
    where_order: &str,
    params: &[&dyn rusqlite::ToSql],
) -> Value {
    let sql = format!("{HOLIDAY_SELECT} {where_order}");
    let items: Vec<Value> = match c.prepare_cached(&sql) {
        Ok(mut stmt) => stmt
            .query_map(params, holiday_from_row)
            .map(|rows| rows.filter_map(|r| r.ok()).collect())
            .unwrap_or_default(),
        Err(_) => Vec::new(),
    };
    json!(items)
}

pub(crate) fn holidays_data(c: &rusqlite::Connection, month: &str) -> Value {
    let (start, end) = month_range(month);
    holidays_query(c, "WHERE date>=?1 AND date<?2 ORDER BY date", &[&start, &end])
}

pub async fn list(request: Request) -> Response {
    if auth(&request).is_none() {
        return unauthorized();
    }
    let month = month_param(&request);
    let c = db::conn();
    resp(200, json!({"month": month, "holidays": holidays_data(&c, &month)}))
}

struct Letter {
    name: Option<String>,
    url: Option<String>,
    path: Option<String>,
}

/// Surat dari body admin. Kunci tidak dikirim = pertahankan yang
/// lama (update) / kosong (create). `letter_url` kosong = hapus
/// surat. `letter_base64` dan `letter_url` bersamaan ditolak.
fn letter_from_body(
    body: &Value,
    existing: Option<&Value>,
    admin_id: i64,
) -> Result<Letter, Response> {
    let base64 = body["letter_base64"].as_str().filter(|v| !v.trim().is_empty());
    let url_present = body.get("letter_url").is_some();
    let url = body["letter_url"].as_str().map(str::trim).filter(|v| !v.is_empty());
    let name_present = body.get("letter_name").is_some();
    let name = body["letter_name"].as_str().map(str::trim).filter(|v| !v.is_empty());

    if base64.is_some() && url.is_some() {
        return Err(err_code(422, "validation",
            "Kirim letter_base64 atau letter_url, jangan keduanya."));
    }
    if let Some(base64) = base64 {
        let decoded = files::decode_upload(
            base64,
            body["letter_mime"].as_str(),
            files::MAX_ATTACHMENT_BYTES,
            &["pdf", "docx", "jpg", "png", "webp"],
        )
        .map_err(|message| err_code(422, "letter_invalid", &message))?;
        let display_name = files::sanitize_attachment_name(name, decoded.ext)
            .map_err(|message| err_code(422, "letter_invalid", &message))?;
        let Some(path) = files::save_upload(
            "letters",
            &format!("admin-{admin_id}"),
            &decoded.bytes,
            decoded.ext,
        ) else {
            return Err(err_code(500, "server_error", "Surat hari libur gagal disimpan."));
        };
        return Ok(Letter { name: Some(display_name), url: None, path: Some(path) });
    }
    if url_present {
        match url {
            // Kosong = hapus surat.
            None => return Ok(Letter { name: None, url: None, path: None }),
            Some(url) if url.starts_with("/files/letters/") => {
                // URL unggahan dari GET yang dikirim balik apa adanya.
                return Ok(Letter {
                    name: name.map(str::to_string)
                        .or_else(|| existing.and_then(|v| v["letter_name"].as_str()).map(str::to_string)),
                    url: None,
                    path: Some(url.trim_start_matches("/files/letters/").to_string()),
                });
            }
            Some(url) => {
                if !(url.starts_with("https://") || url.starts_with("http://"))
                    || url.len() > 1000
                    || url.chars().any(|ch| ch.is_whitespace() || ch.is_control())
                {
                    return Err(err_code(422, "validation",
                        "letter_url harus tautan http/https yang valid."));
                }
                return Ok(Letter {
                    name: name.map(str::to_string),
                    url: Some(url.to_string()),
                    path: None,
                });
            }
        }
    }
    // Tidak ada perubahan surat; nama saja boleh diubah.
    let existing_name = existing.and_then(|v| v["letter_name"].as_str()).map(str::to_string);
    let existing_url = existing.and_then(|v| v["letter_url"].as_str()).map(str::to_string);
    // letter_url hasil presenter bisa berupa /files/letters/...;
    // simpan kembali sebagai path agar tidak dobel.
    let (url, path) = match existing_url {
        Some(u) if u.starts_with("/files/letters/") => {
            (None, Some(u.trim_start_matches("/files/letters/").to_string()))
        }
        other => (other, None),
    };
    Ok(Letter {
        name: if name_present { name.map(str::to_string) } else { existing_name },
        url,
        path,
    })
}

pub(crate) fn save_holiday(
    c: &rusqlite::Connection,
    id: Option<i64>,
    body: &Value,
    admin_id: i64,
) -> Result<Value, Response> {
    let date = body["date"].as_str().unwrap_or_default().trim();
    let name = body["name"].as_str().unwrap_or_default().trim();
    if !clock::valid_date(date) || name.is_empty() {
        return Err(err_code(422, "validation", "Tanggal dan nama hari libur wajib valid."));
    }
    let existing = id.map(|id| holiday_json(c, id)).filter(|v| !v.is_null());
    if id.is_some() && existing.is_none() {
        return Err(err_code(404, "not_found", "Hari libur tidak ditemukan."));
    }
    // description tidak dikirim saat update = pertahankan.
    let description = match body.get("description") {
        Some(v) => v.as_str().unwrap_or_default().trim().to_string(),
        None => existing
            .as_ref()
            .and_then(|v| v["description"].as_str())
            .unwrap_or_default()
            .to_string(),
    };
    let letter = letter_from_body(body, existing.as_ref(), admin_id)?;
    let result = match id {
        Some(id) => c.execute(
            "UPDATE holidays SET date=?1,name=?2,description=?3,letter_name=?4,
               letter_url=?5,letter_path=?6,updated_at=datetime('now') WHERE id=?7",
            params![date, name, description, letter.name, letter.url, letter.path, id]),
        None => c.execute(
            "INSERT INTO holidays(date,name,description,letter_name,letter_url,letter_path,
               created_by,created_at,updated_at)
             VALUES(?1,?2,?3,?4,?5,?6,?7,datetime('now'),datetime('now'))",
            params![date, name, description, letter.name, letter.url, letter.path, admin_id]),
    };
    match result {
        Ok(0) => Err(err_code(404, "not_found", "Hari libur tidak ditemukan.")),
        Ok(_) => Ok(holiday_json(c, id.unwrap_or_else(|| c.last_insert_rowid()))),
        Err(_) => {
            // Berkas surat yang baru diunggah tidak jadi dirujuk.
            if body["letter_base64"].as_str().is_some_and(|v| !v.trim().is_empty()) {
                if let Some(path) = &letter.path {
                    files::delete_upload("letters", path);
                }
            }
            Err(err_code(409, "conflict", "Tanggal itu sudah tercatat sebagai hari libur."))
        }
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
    // Tanpa month = semua libur; dengan month = bulan itu.
    let c = db::conn();
    if query_param(&request, "month").is_some() {
        let month = month_param(&request);
        return resp(200, json!({"month": month, "holidays": holidays_data(&c, &month)}));
    }
    resp(200, json!({"holidays": holidays_query(&c, "ORDER BY date", &[])}))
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
    let letter_path: Option<String> = c
        .query_row("SELECT letter_path FROM holidays WHERE id=?1", params![id], |r| r.get(0))
        .ok()
        .flatten();
    match c.execute("DELETE FROM holidays WHERE id=?1", params![id]) {
        Ok(0) => err_code(404, "not_found", "Hari libur tidak ditemukan."),
        Ok(_) => {
            if let Some(path) = letter_path {
                files::delete_upload("letters", &path);
            }
            resp(200, json!({"message":"Hari libur dihapus.","id":id}))
        }
        Err(_) => err_code(500, "server_error", "Hari libur gagal dihapus."),
    }
}
