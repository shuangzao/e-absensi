//! Handler pengajuan izin/cuti dan lembur manual, termasuk
//! lampiran opsional (PDF/DOCX/gambar, maks 5 MB).

use laravel::prelude::*;
use serde_json::{Value, json};

use crate::repositories::{Insert, Select, col, now, query};

use super::common::*;
use crate::application::overtime as overtime_app;
use crate::infrastructure::notifications;
use crate::services::{clock, db, files};

pub(crate) struct SavedAttachment {
    pub(crate) name: String,
    pub(crate) path: String,
    pub(crate) mime: String,
}

/// Lampiran opsional dari body `{attachment_name, attachment_mime,
/// attachment_base64}`. Tanpa ketiganya = None (tetap jalan);
/// sebagian terisi tanpa base64 = 422. Berkas disimpan lebih dulu;
/// pemanggil menghapusnya bila insert gagal.
pub(crate) fn attachment_from_body(
    body: &Value,
    owner_id: i64,
) -> Result<Option<SavedAttachment>, Response> {
    let base64 = body["attachment_base64"].as_str().filter(|v| !v.trim().is_empty());
    let name = body["attachment_name"].as_str().filter(|v| !v.trim().is_empty());
    let mime = body["attachment_mime"].as_str().filter(|v| !v.trim().is_empty());
    if base64.is_none() && name.is_none() && mime.is_none() {
        return Ok(None);
    }
    let Some(base64) = base64 else {
        return Err(err_code(422, "attachment_invalid",
            "Lampiran wajib menyertakan attachment_base64."));
    };
    let decoded = files::decode_upload(
        base64,
        mime,
        files::MAX_ATTACHMENT_BYTES,
        &["pdf", "docx", "jpg", "png", "webp"],
    )
    .map_err(|message| err_code(422, "attachment_invalid", &message))?;
    let display_name = files::sanitize_attachment_name(name, decoded.ext)
        .map_err(|message| err_code(422, "attachment_invalid", &message))?;
    let Some(path) = files::save_upload(
        "attachments",
        &format!("user-{owner_id}"),
        &decoded.bytes,
        decoded.ext,
    ) else {
        return Err(err_code(500, "server_error", "Lampiran gagal disimpan di server."));
    };
    Ok(Some(SavedAttachment {
        name: display_name,
        path,
        mime: decoded.mime.to_string(),
    }))
}

fn attachment_fields(
    name: Option<String>,
    path: Option<String>,
    mime: Option<String>,
) -> (Value, Value, Value) {
    (
        json!(name),
        json!(files::url_of("attachments", path.as_deref())),
        json!(mime),
    )
}

// ---------- Izin / cuti ----------

/// Kolom presenter izin; satu sumber untuk builder maupun
/// helper kompleks lama di bawah.
const LEAVE_COLUMNS: &[&str] = &[
    "l.id", "l.type", "l.start_date", "l.end_date", "l.reason", "l.status",
    "l.created_at", "l.reviewed_by", "l.reviewed_at", "l.review_note",
    "l.user_id", "l.attachment_name", "l.attachment_path",
    "l.attachment_mime", "u.name",
];

/// Repository lokal: query izin JOIN pengguna. Pemanggil menyusun
/// filter/urutan lewat builder, bukan SQL mentah.
fn leave_select() -> Select {
    Select::table("leave_requests l")
        .columns(LEAVE_COLUMNS.iter().map(|c| col(c)).collect())
        .join("JOIN users u ON u.id=l.user_id")
}

fn leave_from_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Value> {
    let (attachment_name, attachment_url, attachment_mime) = attachment_fields(
        r.get::<_, Option<String>>(11)?,
        r.get::<_, Option<String>>(12)?,
        r.get::<_, Option<String>>(13)?,
    );
    Ok(json!({
        "id":r.get::<_,i64>(0)?,"type":r.get::<_,String>(1)?,
        "start_date":r.get::<_,String>(2)?,"end_date":r.get::<_,String>(3)?,
        "reason":r.get::<_,String>(4)?,"status":r.get::<_,String>(5)?,
        "created_at":r.get::<_,Option<String>>(6)?,
        "reviewed_by":r.get::<_,Option<i64>>(7)?,
        "reviewed_at":r.get::<_,Option<String>>(8)?,
        "review_note":r.get::<_,Option<String>>(9)?,
        "user_id":r.get::<_,i64>(10)?,
        "attachment_name":attachment_name,
        "attachment_url":attachment_url,
        "attachment_mime":attachment_mime,
        "employee_name":r.get::<_,String>(14)?
    }))
}

pub(crate) fn leave_json(c: &rusqlite::Connection, id: i64) -> Value {
    leave_select()
        .where_eq("l.id", id)
        .first(c, leave_from_row)
        .unwrap_or_else(|_| json!(null))
}

/// Daftar izin satu query untuk pemanggil lama (admin/approvals)
/// yang masih menyusun `where_order` internal tetap (bukan masukan
/// pengguna). Pemanggil di modul ini memakai builder `leave_select`.
pub(crate) fn leaves_json(
    c: &rusqlite::Connection,
    where_order: &str,
    params: &[&dyn rusqlite::ToSql],
) -> Vec<Value> {
    // Kompleks: JOIN pengguna dengan potongan WHERE/ORDER dinamis
    // dari pemanggil lama; lewat complex_get di helper ini saja.
    let sql = format!(
        "SELECT {} FROM leave_requests l \
         JOIN users u ON u.id=l.user_id {where_order}",
        LEAVE_COLUMNS.join(",")
    );
    query::complex_get(c, &sql, params, leave_from_row)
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
    let overlap: i64 = Select::table("leave_requests")
        .where_eq("user_id", user_id)
        .where_expr("status!='ditolak'")
        .where_op("start_date", "<=", end)
        .where_op("end_date", ">=", start)
        .count(&c);
    if overlap > 0 {
        return resp(409, json!({"message":"Sudah ada pengajuan izin/cuti pada tanggal tersebut."}));
    }
    let attachment = match attachment_from_body(&body, user_id) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let (att_name, att_path, att_mime) = match &attachment {
        Some(a) => (Some(a.name.as_str()), Some(a.path.as_str()), Some(a.mime.as_str())),
        None => (None, None, None),
    };
    match Insert::into("leave_requests")
        .value("user_id", user_id)
        .value("type", kind.as_str())
        .value("start_date", start)
        .value("end_date", end)
        .value("reason", reason)
        .value("status", "pending")
        .value("attachment_name", att_name)
        .value("attachment_path", att_path)
        .value("attachment_mime", att_mime)
        .expr("created_at", now())
        .expr("updated_at", now())
        .execute(&c)
    {
        Ok(_) => {
            let id = c.last_insert_rowid();
            db::notify(&c, user_id, "Pengajuan terkirim",
                &format!("Pengajuan {kind} {start} s.d. {end} menunggu persetujuan."), "leave");
            notifications::notify_approvers(&c, user_id, "Pengajuan izin menunggu persetujuan",
                &format!("{} mengajukan {kind} {start} s.d. {end}: {reason}",
                    user["name"].as_str().unwrap_or("Karyawan")),
                "leave", false);
            resp(201, json!({"message":"Pengajuan izin/cuti terkirim.","leave":leave_json(&c, id)}))
        }
        Err(_) => {
            if let Some(a) = &attachment {
                files::delete_upload("attachments", &a.path);
            }
            resp(500, json!({"message":"Pengajuan gagal disimpan."}))
        }
    }
}

pub async fn list_leave(request: Request) -> Response {
    let Some(user) = auth(&request) else { return unauthorized() };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let c = db::conn();
    let items = leave_select()
        .where_eq("l.user_id", user_id)
        .order_by("l.id DESC")
        .limit(100)
        .get(&c, leave_from_row);
    resp(200, json!({"leave_requests": items.clone(), "leaves": items}))
}

// ---------- Lembur ----------

/// Kolom presenter lembur; satu sumber untuk builder maupun
/// helper kompleks lama di bawah.
const OVERTIME_COLUMNS: &[&str] = &[
    "o.id", "o.date", "o.start_time", "o.end_time", "o.hours", "o.reason",
    "o.status", "o.amount", "o.created_at", "o.reviewed_by",
    "o.reviewed_at", "o.review_note", "o.user_id",
    "o.source", "o.attendance_id", "o.minutes", "o.evidence_selfie_path",
    "o.evidence_selfie_hash", "o.evidence_lat", "o.evidence_lng",
    "o.base_salary_snapshot", "o.rate_divisor", "o.first_multiplier",
    "o.next_multiplier", "o.hourly_rate",
    "o.first_hours", "o.next_hours", "o.first_amount", "o.next_amount",
    "o.attachment_name", "o.attachment_path", "o.attachment_mime", "u.name",
];

/// Repository lokal: query lembur JOIN pengguna. Pemanggil menyusun
/// filter/urutan lewat builder, bukan SQL mentah.
fn overtime_select() -> Select {
    Select::table("overtimes o")
        .columns(OVERTIME_COLUMNS.iter().map(|c| col(c)).collect())
        .join("JOIN users u ON u.id=o.user_id")
}

fn overtime_from_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Value> {
    let amount = r.get::<_, i64>(7)?;
    let first_amount = r.get::<_, i64>(27)?;
    let next_amount = r.get::<_, i64>(28)?;
    let (attachment_name, attachment_url, attachment_mime) = attachment_fields(
        r.get::<_, Option<String>>(29)?,
        r.get::<_, Option<String>>(30)?,
        r.get::<_, Option<String>>(31)?,
    );
    Ok(json!({
        "id":r.get::<_,i64>(0)?,"date":r.get::<_,String>(1)?,
        "start_time":r.get::<_,String>(2)?,"end_time":r.get::<_,String>(3)?,
        "hours":r.get::<_,f64>(4)?,"reason":r.get::<_,String>(5)?,
        "status":r.get::<_,String>(6)?,"amount":amount,
        "created_at":r.get::<_,Option<String>>(8)?,
        "reviewed_by":r.get::<_,Option<i64>>(9)?,
        "reviewed_at":r.get::<_,Option<String>>(10)?,
        "review_note":r.get::<_,Option<String>>(11)?,
        "user_id":r.get::<_,i64>(12)?,
        "source":r.get::<_,String>(13)?,
        "attendance_id":r.get::<_,Option<i64>>(14)?,
        "minutes":r.get::<_,i64>(15)?,
        "evidence":{
            "selfie_path":r.get::<_,Option<String>>(16)?,
            "selfie_hash":r.get::<_,Option<String>>(17)?,
            "latitude":r.get::<_,Option<f64>>(18)?,
            "longitude":r.get::<_,Option<f64>>(19)?,
            "lat":r.get::<_,Option<f64>>(18)?,
            "lng":r.get::<_,Option<f64>>(19)?
        },
        "evidence_selfie_path":r.get::<_,Option<String>>(16)?,
        "evidence_selfie_hash":r.get::<_,Option<String>>(17)?,
        "evidence_lat":r.get::<_,Option<f64>>(18)?,
        "evidence_lng":r.get::<_,Option<f64>>(19)?,
        "breakdown":{
            "base_salary":r.get::<_,i64>(20)?,
            "divisor":r.get::<_,f64>(21)?,
            "first_multiplier":r.get::<_,f64>(22)?,
            "next_multiplier":r.get::<_,f64>(23)?,
            "hourly_rate":r.get::<_,f64>(24)?,
            "first_hours":r.get::<_,f64>(25)?,
            "next_hours":r.get::<_,f64>(26)?,
            "first_amount":first_amount,
            "next_amount":next_amount,
            "amount":amount,
            "legacy": first_amount + next_amount == 0 && amount > 0
        },
        "attachment_name":attachment_name,
        "attachment_url":attachment_url,
        "attachment_mime":attachment_mime,
        "employee_name":r.get::<_,String>(32)?
    }))
}

pub(crate) fn overtime_json(c: &rusqlite::Connection, id: i64) -> Value {
    overtime_select()
        .where_eq("o.id", id)
        .first(c, overtime_from_row)
        .unwrap_or_else(|_| json!(null))
}

/// Daftar lembur satu query untuk pemanggil lama (admin/approvals)
/// yang masih menyusun `where_order` internal tetap (bukan masukan
/// pengguna). Pemanggil di modul ini memakai builder `overtime_select`.
pub(crate) fn overtimes_json(
    c: &rusqlite::Connection,
    where_order: &str,
    params: &[&dyn rusqlite::ToSql],
) -> Vec<Value> {
    // Kompleks: JOIN pengguna dengan potongan WHERE/ORDER dinamis
    // dari pemanggil lama; lewat complex_get di helper ini saja.
    let sql = format!(
        "SELECT {} FROM overtimes o \
         JOIN users u ON u.id=o.user_id {where_order}",
        OVERTIME_COLUMNS.join(",")
    );
    query::complex_get(c, &sql, params, overtime_from_row)
}

pub async fn create_overtime(request: Request) -> Response {
    let Some(user) = auth(&request) else { return unauthorized() };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let body = body_json(&request);
    let date = body["date"].as_str().unwrap_or_default().trim().to_string();
    let start = body["start_time"].as_str().unwrap_or_default().trim().to_string();
    let end = body["end_time"].as_str().unwrap_or_default().trim().to_string();
    let reason = body["reason"].as_str().unwrap_or_default().trim().to_string();
    if !clock::valid_date(&date) {
        return resp(422, json!({"message":"Tanggal lembur tidak valid."}));
    }
    let (Some(start_min), Some(end_min)) = (clock::parse_hhmm(&start), clock::parse_hhmm(&end)) else {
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
    let attachment = match attachment_from_body(&body, user_id) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let c = db::conn();
    match overtime_app::insert_overtime(&c, &overtime_app::NewOvertime {
        user_id,
        date: &date,
        start_time: &start,
        end_time: &end,
        minutes,
        reason: &reason,
        source: "manual",
        attendance_id: None,
        evidence_selfie_path: None,
        evidence_selfie_hash: None,
        evidence_lat: None,
        evidence_lng: None,
        attachment_name: attachment.as_ref().map(|a| a.name.as_str()),
        attachment_path: attachment.as_ref().map(|a| a.path.as_str()),
        attachment_mime: attachment.as_ref().map(|a| a.mime.as_str()),
    }) {
        Some(id) => {
            let hours = (minutes as f64 / 60.0 * 100.0).round() / 100.0;
            db::notify(&c, user_id, "Pengajuan lembur terkirim",
                &format!("Lembur {date} {start}-{end} ({hours} jam) menunggu persetujuan."), "overtime");
            notifications::notify_approvers(&c, user_id, "Lembur menunggu persetujuan",
                &format!("{} mengajukan lembur {date} {start}-{end} ({hours} jam): {reason}",
                    user["name"].as_str().unwrap_or("Karyawan")),
                "overtime", false);
            resp(201, json!({"message":"Pengajuan lembur terkirim.","overtime":overtime_json(&c, id)}))
        }
        None => {
            if let Some(a) = &attachment {
                files::delete_upload("attachments", &a.path);
            }
            resp(500, json!({"message":"Pengajuan lembur gagal disimpan."}))
        }
    }
}

pub async fn list_overtime(request: Request) -> Response {
    let Some(user) = auth(&request) else { return unauthorized() };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let c = db::conn();
    let items = overtime_select()
        .where_eq("o.user_id", user_id)
        .order_by("o.id DESC")
        .limit(100)
        .get(&c, overtime_from_row);
    resp(200, json!({"overtimes": items}))
}
