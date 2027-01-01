//! Handler pengajuan izin/cuti dan lembur manual, termasuk
//! lampiran opsional (PDF/DOCX/gambar, maks 5 MB). Akses database
//! lewat repository (ORM/query builder bawaan).

use laravel::db::col;
use laravel::prelude::*;
use serde_json::{json, Value};

use super::common::*;
use crate::application::overtime as overtime_app;
use crate::infrastructure::notifications;
use crate::http::v023::{
    discard_resolved, reject_foreign_owner, resolve_attachment, store_resolved,
};
use crate::repositories::leave_overtime;
use crate::services::{clock, db, files};

pub(crate) struct SavedAttachment {
    pub(crate) name: String,
    pub(crate) path: String,
    pub(crate) mime: String,
    pub(crate) size: i64,
}

/// Lampiran opsional dari body `{attachment_name, attachment_mime,
/// attachment_base64}`. Tanpa ketiganya = None (tetap jalan);
/// sebagian terisi tanpa base64 = 422. Berkas disimpan lebih dulu;
/// pemanggil menghapusnya bila insert gagal.
pub(crate) fn attachment_from_body(
    body: &Value,
    owner_id: i64,
) -> Result<Option<SavedAttachment>, Response> {
    let base64 = body["attachment_base64"]
        .as_str()
        .filter(|v| !v.trim().is_empty());
    let name = body["attachment_name"]
        .as_str()
        .filter(|v| !v.trim().is_empty());
    let mime = body["attachment_mime"]
        .as_str()
        .filter(|v| !v.trim().is_empty());
    if base64.is_none() && name.is_none() && mime.is_none() {
        return Ok(None);
    }
    let Some(base64) = base64 else {
        return Err(err_code(
            422,
            "attachment_invalid",
            "Lampiran wajib menyertakan attachment_base64.",
        ));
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
        return Err(err_code(
            500,
            "server_error",
            "Lampiran gagal disimpan di server.",
        ));
    };
    Ok(Some(SavedAttachment {
        name: display_name,
        path,
        mime: decoded.mime.to_string(),
        size: decoded.bytes.len() as i64,
    }))
}

// ---------- Izin / cuti ----------

pub(crate) async fn leave_json(id: i64) -> Value {
    leave_overtime::leave_json(id).await
}

pub async fn create_leave(request: Request) -> Response {
    let Some(user) = auth(&request).await else {
        return unauthorized();
    };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let body = body_json(&request);
    if let Err(r) = reject_foreign_owner(&body, &user) {
        return r;
    }
    let kind = body["type"]
        .as_str()
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    let start = body["start_date"].as_str().unwrap_or_default().trim();
    let end = body["end_date"].as_str().unwrap_or(start).trim();
    let reason = body["reason"].as_str().unwrap_or_default().trim();
    if !["izin", "sakit", "cuti"].contains(&kind.as_str()) {
        return resp(
            422,
            json!({"message":"Jenis pengajuan harus izin, sakit, atau cuti."}),
        );
    }
    if !clock::valid_date(start) || !clock::valid_date(end) || end < start {
        return resp(422, json!({"message":"Tanggal mulai/selesai tidak valid."}));
    }
    if reason.is_empty() || reason.chars().count() > 1000 {
        return resp(
            422,
            json!({"message":"Alasan wajib diisi (maks 1000 karakter)."}),
        );
    }
    let span_ok = crate::domain::calendar::parse_date(start)
        .zip(crate::domain::calendar::parse_date(end))
        .is_some_and(|(a, b)| b.3 - a.3 <= 366);
    if !span_ok {
        return resp(
            422,
            json!({"message":"Rentang izin/cuti maksimal 366 hari."}),
        );
    }
    let overlap = leave_overtime::overlapping_leave_count(user_id, start, end).await;
    if overlap > 0 {
        return resp(
            409,
            json!({"message":"Sudah ada pengajuan izin/cuti pada tanggal tersebut."}),
        );
    }
    let attachment = match resolve_attachment(&body, &user, "leave").await {
        Ok(v) => v,
        Err(r) => return r,
    };
    let (att_name, att_path, att_mime) = match &attachment {
        Some(a) => (
            Some(a.name.as_str()),
            Some(a.path.as_str()),
            Some(a.mime.as_str()),
        ),
        None => (None, None, None),
    };
    match leave_overtime::insert_leave(&leave_overtime::NewLeave {
        user_id,
        kind: &kind,
        start_date: start,
        end_date: end,
        reason,
        attachment_name: att_name,
        attachment_path: att_path,
        attachment_mime: att_mime,
    })
    .await
    {
        Some(id) => {
            store_resolved("leave_requests", id, &attachment).await;
            let days = crate::domain::calendar::parse_date(start)
                .zip(crate::domain::calendar::parse_date(end))
                .map(|(a, b)| b.3 - a.3 + 1);
            let workflow =
                crate::application::workflow::start("leave", id, user_id, None, days).await;
            db::notify_target(
                user_id,
                "Pengajuan terkirim",
                &format!("Pengajuan {kind} {start} s.d. {end} menunggu persetujuan."),
                "leave",
                Some("leave"),
                Some(id),
            )
            .await;
            notifications::notify_approvers(
                user_id,
                "Pengajuan izin menunggu persetujuan",
                &format!(
                    "{} mengajukan {kind} {start} s.d. {end}: {reason}",
                    user["name"].as_str().unwrap_or("Karyawan")
                ),
                "leave",
                false,
            )
            .await;
            resp(
                201,
                json!({"message":"Pengajuan izin/cuti terkirim.","workflow":workflow,"leave":leave_json(id).await}),
            )
        }
        None => {
            discard_resolved(&attachment);
            resp(500, json!({"message":"Pengajuan gagal disimpan."}))
        }
    }
}

pub async fn list_leave(request: Request) -> Response {
    let Some(user) = auth(&request).await else {
        return unauthorized();
    };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let items = leave_overtime::leaves_from(
        leave_overtime::leave_query()
            .filter(col("l.user_id").eq(user_id))
            .order_by(col("l.id").desc())
            .limit(100),
    )
    .await;
    resp(
        200,
        json!({"leave_requests": items.clone(), "leaves": items}),
    )
}

// ---------- Lembur ----------

/// JSON lembur untuk pemilik/non-admin: tanpa snapshot gaji.
pub(crate) async fn overtime_json(id: i64) -> Value {
    leave_overtime::strip_salary_snapshot(leave_overtime::overtime_json(id).await)
}

pub async fn create_overtime(request: Request) -> Response {
    let Some(user) = auth(&request).await else {
        return unauthorized();
    };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let body = body_json(&request);
    if let Err(r) = reject_foreign_owner(&body, &user) {
        return r;
    }
    let date = body["date"].as_str().unwrap_or_default().trim().to_string();
    let start = body["start_time"]
        .as_str()
        .unwrap_or_default()
        .trim()
        .to_string();
    let end = body["end_time"]
        .as_str()
        .unwrap_or_default()
        .trim()
        .to_string();
    let reason = body["reason"]
        .as_str()
        .unwrap_or_default()
        .trim()
        .to_string();
    if !clock::valid_date(&date) {
        return resp(422, json!({"message":"Tanggal lembur tidak valid."}));
    }
    let (Some(start_min), Some(end_min)) = (clock::parse_hhmm(&start), clock::parse_hhmm(&end))
    else {
        return resp(
            422,
            json!({"message":"Jam mulai/selesai lembur tidak valid (format HH:MM)."}),
        );
    };
    let mut minutes = end_min - start_min;
    if minutes <= 0 {
        minutes += 24 * 60;
    }
    if minutes > 12 * 60 {
        return resp(422, json!({"message":"Durasi lembur maksimal 12 jam."}));
    }
    if reason.is_empty() || reason.chars().count() > 1000 {
        return resp(
            422,
            json!({"message":"Alasan lembur wajib diisi (maks 1000 karakter)."}),
        );
    }
    let attachment = match resolve_attachment(&body, &user, "overtime").await {
        Ok(v) => v,
        Err(r) => return r,
    };
    match overtime_app::insert_overtime(&overtime_app::NewOvertime {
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
    })
    .await
    {
        Some(id) => {
            store_resolved("overtimes", id, &attachment).await;
            let workflow =
                crate::application::workflow::start("overtime", id, user_id, None, None).await;
            let hours = (minutes as f64 / 60.0 * 100.0).round() / 100.0;
            db::notify(
                user_id,
                "Pengajuan lembur terkirim",
                &format!("Lembur {date} {start}-{end} ({hours} jam) menunggu persetujuan."),
                "overtime",
            )
            .await;
            notifications::notify_approvers(
                user_id,
                "Lembur menunggu persetujuan",
                &format!(
                    "{} mengajukan lembur {date} {start}-{end} ({hours} jam): {reason}",
                    user["name"].as_str().unwrap_or("Karyawan")
                ),
                "overtime",
                false,
            )
            .await;
            resp(
                201,
                json!({"message":"Pengajuan lembur terkirim.","workflow":workflow,"overtime":overtime_json(id).await}),
            )
        }
        None => {
            discard_resolved(&attachment);
            resp(500, json!({"message":"Pengajuan lembur gagal disimpan."}))
        }
    }
}

pub async fn list_overtime(request: Request) -> Response {
    let Some(user) = auth(&request).await else {
        return unauthorized();
    };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let items: Vec<Value> = leave_overtime::overtimes_from(
        leave_overtime::overtime_query()
            .filter(col("o.user_id").eq(user_id))
            .order_by(col("o.id").desc())
            .limit(100),
    )
    .await
    .into_iter()
    .map(leave_overtime::strip_salary_snapshot)
    .collect();
    resp(200, json!({"overtimes": items}))
}
