//! Inti absensi masuk/pulang/istirahat (online + offline sync)
//! termasuk kebijakan luar jam kerja dan lembur otomatis.

use laravel::prelude::*;
use rusqlite::params;
use serde_json::{Value, json};

use super::common::*;
use super::face::{require_selfie, validate_location, verify_face};
use super::presenters::attendance_json;
use super::requests::overtime_json;
use crate::application::{overtime as overtime_app, recap, shift_swaps};
use crate::domain::{attendance_policy, calendar};
use crate::infrastructure::notifications;
use crate::services::{clock, db};

pub(crate) struct Moment {
    pub(crate) date: String,
    pub(crate) minutes: i64,
    pub(crate) hms: String,
    pub(crate) unix: i64,
}

pub(crate) fn now_moment() -> Moment {
    let (date, minutes, hms) = clock::now_wib();
    Moment { date, minutes, hms, unix: clock::now_unix() }
}

pub(crate) fn moment_from_unix(unix: i64) -> Moment {
    let (date, minutes, hms) = calendar::wib_from_unix(unix);
    Moment { date, minutes, hms, unix }
}

fn outside_reason_from(body: &Value) -> String {
    body["outside_reason"].as_str()
        .or_else(|| body["note"].as_str())
        .unwrap_or_default()
        .trim()
        .to_string()
}

fn outside_reason_required(kind: &str) -> ApiError {
    let message = match kind {
        "holiday" => "Hari ini hari libur. Absen di luar jam kerja wajib disertai alasan.",
        "weekend" => "Hari ini akhir pekan. Absen di luar jam kerja wajib disertai alasan.",
        "early" => "Kamu absen jauh sebelum jam mulai shift. Absen di luar jam kerja wajib disertai alasan.",
        "after_hours" => "Kamu absen jauh sesudah jam pulang shift. Absen di luar jam kerja wajib disertai alasan.",
        _ => "Absen di luar jam kerja wajib disertai alasan.",
    };
    api_resp(422, json!({
        "message": message, "code": "outside_reason_required",
        "reason": "outside_reason_required", "outside_kind": kind,
        "requires_outside_reason": true
    }))
}

struct ShiftInfo {
    start_min: i64,
    end_min: i64,
    tolerance: i64,
}

fn shift_info(c: &rusqlite::Connection, shift_id: Option<i64>) -> Option<ShiftInfo> {
    let id = shift_id?;
    c.query_row(
        "SELECT start_time,end_time,late_tolerance_minutes FROM shifts WHERE id=?1",
        params![id],
        |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?)),
    )
    .ok()
    .and_then(|(start, end, tolerance)| {
        Some(ShiftInfo {
            start_min: clock::parse_hhmm(&start)?,
            end_min: clock::parse_hhmm(&end)?,
            tolerance,
        })
    })
}

pub(crate) fn do_check_in(
    c: &rusqlite::Connection,
    user: &Value,
    body: &Value,
    moment: &Moment,
) -> Result<Value, ApiError> {
    let user_id = user["id"].as_i64().unwrap_or_default();
    let loc = validate_location(c, user, body, moment.unix,
        &format!("{} {}", moment.date, moment.hms))?;
    let existing: Option<(i64, Option<String>)> = c.query_row(
        "SELECT id,check_in_at FROM attendances WHERE user_id=?1 AND date=?2",
        params![user_id, moment.date],
        |r| Ok((r.get(0)?, r.get(1)?)),
    ).ok();
    if let Some((_, Some(_))) = existing {
        return Err(api_resp(409, json!({"message":"Kamu sudah absen masuk hari ini."})));
    }
    // Anti titip absen berlapis: perangkat terikat + wajah cocok + selfie.
    let device = check_device(c, user_id, body)?;
    let (face_score, face_hash) = verify_face(c, user_id, body)?;
    // Shift efektif tanggal ini (assignment tukar shift bila ada).
    let shift_id = shift_swaps::effective_shift_id(c, user_id, &moment.date);
    let shift = shift_info(c, shift_id);
    let is_holiday = recap::is_holiday(c, &moment.date).is_some();
    let is_weekend = calendar::is_weekend(&moment.date);
    let window = shift.as_ref()
        .map(|sh| attendance_policy::shift_window(sh.start_min, sh.end_min, moment.minutes))
        .unwrap_or((moment.minutes, moment.minutes));
    let outside_kind = attendance_policy::check_in_outside_kind(
        is_holiday, is_weekend, moment.minutes, window);
    let reason = outside_reason_from(body);
    if let Some(kind) = outside_kind {
        if reason.is_empty() {
            return Err(outside_reason_required(kind));
        }
    }
    let selfie = require_selfie(c, body, user_id, &moment.date, "in")?;
    bind_or_flag_device(c, user_id, Some(&device));
    // Telat dari jam mulai shift + toleransi; libur/weekend tidak telat.
    let (mut status, mut late_minutes) = ("hadir".to_string(), 0i64);
    if !is_holiday && !is_weekend {
        if let Some(sh) = &shift {
            let diff = moment.minutes - window.0;
            if diff > sh.tolerance && diff < 12 * 60 {
                status = "telat".to_string();
                late_minutes = diff - sh.tolerance;
            }
        }
    }
    let note = body["note"].as_str().map(str::trim).filter(|v| !v.is_empty())
        .map(str::to_string).or_else(|| if reason.is_empty() { None } else { Some(reason.clone()) });
    let result = c.execute(
        "INSERT INTO attendances(user_id,office_id,shift_id,date,check_in_at,
           check_in_lat,check_in_lng,check_in_distance_m,status,late_minutes,
           selfie_in_path,selfie_in_hash,device_id,face_score,face_verified,
           face_template_hash_in,
           note,outside_reason,outside_kind,is_outside_hours,approval_status,
           created_at,updated_at)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,1,?20,?15,?16,?17,?18,?19,
           datetime('now'),datetime('now'))",
        params![user_id, loc.office_id, shift_id, moment.date,
                format!("{} {}", moment.date, moment.hms),
                loc.lat, loc.lng, loc.distance_m, status, late_minutes,
                selfie.0, selfie.1, device, face_score,
                note,
                if outside_kind.is_some() { Some(reason.clone()) } else { None },
                outside_kind,
                if outside_kind.is_some() { 1 } else { 0 },
                // Luar jam tidak final: menunggu keputusan atasan/admin.
                if outside_kind.is_some() { "pending" } else { "approved" },
                face_hash],
    );
    match result {
        Ok(_) => {
            let id = c.last_insert_rowid();
            let note = if status == "telat" {
                format!("Absen masuk tercatat pukul {} WIB (telat {late_minutes} menit).", moment.hms)
            } else if outside_kind.is_some() {
                format!("Absen masuk di luar jam kerja tercatat pukul {} WIB dan menunggu persetujuan atasan/admin. Alasan: {reason}", moment.hms)
            } else {
                format!("Absen masuk tercatat pukul {} WIB.", moment.hms)
            };
            db::notify(c, user_id,
                if outside_kind.is_some() { "Absen masuk menunggu persetujuan" } else { "Absen masuk berhasil" },
                &note, "attendance");
            if outside_kind.is_some() {
                notifications::notify_approvers(c, user_id,
                    "Absen luar jam menunggu persetujuan",
                    &format!("{} absen masuk di luar jam kerja pada {} pukul {} WIB. Alasan: {reason}",
                        user["name"].as_str().unwrap_or("Karyawan"), moment.date, moment.hms),
                    "attendance", false);
            }
            Ok(attendance_json(c, id))
        }
        Err(_) => Err(api_resp(409, json!({"message":"Kamu sudah absen masuk hari ini."}))),
    }
}

pub async fn check_in(request: Request) -> Response {
    let Some(user) = auth(&request) else { return unauthorized() };
    let body = body_json(&request);
    let c = db::conn();
    match do_check_in(&c, &user, &body, &now_moment()) {
        Ok(attendance) => resp(201, json!({
            "message": if attendance["approval_status"].as_str() == Some("pending") {
                "Absen masuk di luar jam kerja tercatat dan menunggu persetujuan atasan/admin."
            } else {
                "Absen masuk berhasil."
            },
            "attendance": attendance })),
        Err(r) => r.into_response(),
    }
}

struct AttendanceRow {
    id: i64,
    date: String,
    check_in_at: Option<String>,
    check_out_at: Option<String>,
    break_start_at: Option<String>,
    break_end_at: Option<String>,
    break_minutes: i64,
    shift_id: Option<i64>,
    outside_reason: Option<String>,
    outside_kind: Option<String>,
    approval_status: String,
    reviewed_by: Option<i64>,
    reviewed_at: Option<String>,
    review_note: Option<String>,
}

fn attendance_row(c: &rusqlite::Connection, user_id: i64, date: &str) -> Option<AttendanceRow> {
    c.query_row(
        "SELECT id,date,check_in_at,check_out_at,break_start_at,break_end_at,break_minutes,
                shift_id,outside_reason,outside_kind,approval_status,
                reviewed_by,reviewed_at,review_note
         FROM attendances WHERE user_id=?1 AND date=?2",
        params![user_id, date],
        |r| Ok(AttendanceRow {
            id: r.get(0)?, date: r.get(1)?, check_in_at: r.get(2)?, check_out_at: r.get(3)?,
            break_start_at: r.get(4)?, break_end_at: r.get(5)?, break_minutes: r.get(6)?,
            shift_id: r.get(7)?, outside_reason: r.get(8)?, outside_kind: r.get(9)?,
            approval_status: r.get(10)?, reviewed_by: r.get(11)?,
            reviewed_at: r.get(12)?, review_note: r.get(13)?,
        }),
    ).ok()
}

/// Baris absensi untuk pulang/istirahat: tanggal momen, atau kemarin
/// yang masih terbuka (shift malam melewati tengah malam).
fn open_attendance(c: &rusqlite::Connection, user_id: i64, date: &str) -> Option<AttendanceRow> {
    let today = attendance_row(c, user_id, date);
    let yesterday = calendar::add_days(date, -1)
        .and_then(|d| attendance_row(c, user_id, &d))
        .filter(|row| row.check_in_at.is_some() && row.check_out_at.is_none());
    match today {
        Some(row) if row.check_in_at.is_some() && row.check_out_at.is_none() => Some(row),
        Some(row) => yesterday.or(Some(row)),
        None => yesterday,
    }
}

fn datetime_minutes(value: &str) -> Option<(String, i64)> {
    let date = value.get(..10)?.to_string();
    let minutes = value.get(11..16).and_then(clock::parse_hhmm)?;
    Some((date, minutes))
}

pub(crate) fn do_check_out(
    c: &rusqlite::Connection,
    user: &Value,
    body: &Value,
    moment: &Moment,
) -> Result<Value, ApiError> {
    let user_id = user["id"].as_i64().unwrap_or_default();
    let Some(row) = open_attendance(c, user_id, &moment.date) else {
        return Err(api_resp(409, json!({"message":"Kamu belum absen masuk hari ini."})));
    };
    let Some(check_in_at) = row.check_in_at.clone() else {
        return Err(api_resp(409, json!({"message":"Kamu belum absen masuk hari ini."})));
    };
    if row.check_out_at.is_some() {
        return Err(api_resp(409, json!({"message":"Kamu sudah absen pulang hari ini."})));
    }
    if row.break_start_at.is_some() && row.break_end_at.is_none() {
        return Err(api_err_code(409, "still_on_break",
            "Kamu masih istirahat. Akhiri istirahat dulu sebelum absen pulang."));
    }
    let loc = validate_location(c, user, body, moment.unix,
        &format!("{} {}", moment.date, moment.hms))?;
    check_device(c, user_id, body)?;
    let (_, face_hash_out) = verify_face(c, user_id, body)?;
    // Jendela shift absensi ini (assignment tanggal absensi bila ada).
    let shift_id = row.shift_id
        .or_else(|| shift_swaps::effective_shift_id(c, user_id, &row.date));
    let shift = shift_info(c, shift_id);
    let (_, in_minutes) = datetime_minutes(&check_in_at).unwrap_or((row.date.clone(), 0));
    let window = shift.as_ref()
        .map(|sh| attendance_policy::shift_window(sh.start_min, sh.end_min, in_minutes))
        .unwrap_or((in_minutes, in_minutes));
    let out_abs = attendance_policy::checkout_abs(in_minutes, moment.minutes);
    let checkout_outside = shift.is_some()
        && attendance_policy::is_checkout_outside(out_abs, window);
    let reason = outside_reason_from(body);
    if checkout_outside && reason.is_empty() {
        return Err(outside_reason_required("late_checkout"));
    }
    let selfie = require_selfie(c, body, user_id, &row.date, "out")?;
    // Jam kerja bersih = total di kantor dikurangi istirahat.
    let gross = (out_abs - in_minutes).max(0);
    let work = (gross - row.break_minutes).max(0);
    let is_holiday = recap::is_holiday(c, &row.date).is_some();
    let is_weekend = calendar::is_weekend(&row.date);
    let outside_minutes = if shift.is_some() {
        attendance_policy::outside_minutes(
            is_holiday, is_weekend, in_minutes, out_abs, work, window)
    } else if is_holiday || is_weekend {
        work
    } else {
        0
    };
    let outside_kind = row.outside_kind.clone().or_else(|| {
        if checkout_outside { Some("late_checkout".to_string()) } else { None }
    });
    let outside_reason = if reason.is_empty() { row.outside_reason.clone() } else { Some(reason.clone()) };
    // Status persetujuan sesudah pulang:
    // - sudah ditolak: tetap ditolak (tidak dihitung, tanpa lembur);
    // - pulang luar jam atau masuknya masih pending: pending
    //   (keputusan lama atas check-in gugur bila pulang luar jam);
    // - selain itu final (approved).
    let approval_status = if row.approval_status == "rejected" {
        "rejected"
    } else if checkout_outside || row.approval_status == "pending" {
        "pending"
    } else {
        "approved"
    };
    let (reviewed_by, reviewed_at, review_note) =
        if checkout_outside && row.approval_status == "approved" {
            (None, None, None)
        } else {
            (row.reviewed_by, row.reviewed_at.clone(), row.review_note.clone())
        };
    let _ = c.execute(
        "UPDATE attendances SET check_out_at=?1,check_out_lat=?2,check_out_lng=?3,
           check_out_distance_m=?4,work_minutes=?5,selfie_out_path=?6,selfie_out_hash=?7,
           outside_reason=?8,outside_kind=?9,outside_minutes=?10,is_outside_hours=?11,
           approval_status=?12,reviewed_by=?13,reviewed_at=?14,review_note=?15,
           face_template_hash_out=?17,
           updated_at=datetime('now') WHERE id=?16",
        params![format!("{} {}", moment.date, moment.hms), loc.lat, loc.lng, loc.distance_m,
                work, selfie.0.clone(), selfie.1.clone(), outside_reason, outside_kind, outside_minutes,
                if outside_minutes > 0 || outside_kind.is_some() { 1 } else { 0 },
                approval_status, reviewed_by, reviewed_at, review_note, row.id,
                face_hash_out],
    );
    db::notify(c, user_id,
        if approval_status == "pending" { "Absen pulang menunggu persetujuan" } else { "Absen pulang berhasil" },
        &format!("Absen pulang tercatat pukul {} WIB. Total kerja {work} menit.{}",
            moment.hms,
            if approval_status == "pending" {
                " Absensi di luar jam kerja menunggu persetujuan atasan/admin."
            } else { "" }),
        "attendance");
    if checkout_outside && approval_status == "pending" {
        notifications::notify_approvers(c, user_id,
            "Absen luar jam menunggu persetujuan",
            &format!("{} absen pulang di luar jam kerja pada {} pukul {} WIB. Alasan: {}",
                user["name"].as_str().unwrap_or("Karyawan"), row.date, moment.hms,
                outside_reason.clone().unwrap_or_default()),
            "attendance", false);
    }
    // Lembur luar jam pending dengan bukti selfie + lokasi pulang.
    // Indeks unik parsial attendance_id mencegah dobel.
    let mut overtime_outside = json!(null);
    if outside_minutes > 0 && approval_status != "rejected" {
        let (start_abs, end_abs) = if is_holiday || is_weekend {
            (in_minutes, out_abs)
        } else if checkout_outside && in_minutes >= window.0 - attendance_policy::EARLY_GRACE_MINUTES {
            (window.1 + attendance_policy::CHECKOUT_GRACE_MINUTES, out_abs)
        } else {
            (in_minutes, out_abs)
        };
        let overtime_reason = outside_reason.clone()
            .unwrap_or_else(|| "Absen di luar jam kerja".to_string());
        if let Some(overtime_id) = overtime_app::insert_overtime(c, &overtime_app::NewOvertime {
            user_id,
            date: &row.date,
            start_time: &overtime_app::hhmm(start_abs),
            end_time: &overtime_app::hhmm(end_abs),
            minutes: outside_minutes,
            reason: &overtime_reason,
            source: "outside_hours",
            attendance_id: Some(row.id),
            evidence_selfie_path: Some(&selfie.0),
            evidence_selfie_hash: Some(&selfie.1),
            evidence_lat: Some(loc.lat),
            evidence_lng: Some(loc.lng),
            attachment_name: None,
            attachment_path: None,
            attachment_mime: None,
        }) {
            overtime_outside = overtime_json(c, overtime_id);
            db::notify(c, user_id, "Lembur luar jam diajukan",
                &format!("{outside_minutes} menit di luar jam kerja diajukan sebagai lembur dan menunggu persetujuan."),
                "overtime");
            notifications::notify_approvers(c, user_id, "Lembur luar jam menunggu persetujuan",
                &format!("{} absen di luar jam kerja pada {} ({outside_minutes} menit). Alasan: {overtime_reason}",
                    user["name"].as_str().unwrap_or("Karyawan"), row.date),
                "overtime", false);
        }
    }
    Ok(json!({
        "attendance": attendance_json(c, row.id),
        "overtime_outside_hours": overtime_outside,
    }))
}

pub async fn check_out(request: Request) -> Response {
    let Some(user) = auth(&request) else { return unauthorized() };
    let body = body_json(&request);
    let c = db::conn();
    match do_check_out(&c, &user, &body, &now_moment()) {
        Ok(result) => resp(200, json!({
            "message": if result["attendance"]["approval_status"].as_str() == Some("pending") {
                "Absen pulang di luar jam kerja tercatat dan menunggu persetujuan atasan/admin."
            } else {
                "Absen pulang berhasil."
            },
            "attendance": result["attendance"].clone(),
            "overtime_outside_hours": result["overtime_outside_hours"].clone(),
        })),
        Err(r) => r.into_response(),
    }
}

// ---------- Jam istirahat ----------

pub(crate) fn do_break_start(
    c: &rusqlite::Connection,
    user: &Value,
    body: &Value,
    moment: &Moment,
) -> Result<Value, ApiError> {
    let user_id = user["id"].as_i64().unwrap_or_default();
    check_device(c, user_id, body)?;
    let Some(row) = open_attendance(c, user_id, &moment.date) else {
        return Err(api_err_code(409, "not_checked_in",
            "Kamu belum absen masuk hari ini. Istirahat hanya setelah absen masuk."));
    };
    if row.check_in_at.is_none() {
        return Err(api_err_code(409, "not_checked_in",
            "Kamu belum absen masuk hari ini. Istirahat hanya setelah absen masuk."));
    }
    if row.check_out_at.is_some() {
        return Err(api_err_code(409, "already_checked_out",
            "Kamu sudah absen pulang hari ini, tidak bisa mulai istirahat."));
    }
    if row.break_start_at.is_some() && row.break_end_at.is_none() {
        return Err(api_err_code(409, "already_on_break", "Kamu sedang istirahat."));
    }
    if row.break_end_at.is_some() {
        return Err(api_err_code(409, "break_already_taken",
            "Istirahat hari ini sudah selesai. Satu kali istirahat per hari."));
    }
    let _ = c.execute(
        "UPDATE attendances SET break_start_at=?1,updated_at=datetime('now') WHERE id=?2",
        params![format!("{} {}", moment.date, moment.hms), row.id]);
    db::notify(c, user_id, "Istirahat dimulai",
        &format!("Istirahat dimulai pukul {} WIB.", moment.hms), "attendance");
    Ok(attendance_json(c, row.id))
}

pub async fn break_start(request: Request) -> Response {
    let Some(user) = auth(&request) else { return unauthorized() };
    let body = body_json(&request);
    let c = db::conn();
    match do_break_start(&c, &user, &body, &now_moment()) {
        Ok(attendance) => resp(200, json!({
            "message":"Istirahat dimulai.", "attendance": attendance })),
        Err(r) => r.into_response(),
    }
}

pub(crate) fn do_break_end(
    c: &rusqlite::Connection,
    user: &Value,
    body: &Value,
    moment: &Moment,
) -> Result<Value, ApiError> {
    let user_id = user["id"].as_i64().unwrap_or_default();
    check_device(c, user_id, body)?;
    let Some(row) = open_attendance(c, user_id, &moment.date) else {
        return Err(api_err_code(409, "not_checked_in", "Kamu belum absen masuk hari ini."));
    };
    if row.check_in_at.is_none() || row.break_start_at.is_none() {
        return Err(api_err_code(409, "not_on_break",
            "Kamu belum mulai istirahat, tidak bisa mengakhiri istirahat."));
    }
    if row.break_end_at.is_some() {
        return Err(api_err_code(409, "break_already_taken", "Istirahat hari ini sudah selesai."));
    }
    if row.check_out_at.is_some() {
        return Err(api_err_code(409, "already_checked_out", "Kamu sudah absen pulang hari ini."));
    }
    let (start_date, start_minutes) = row.break_start_at.as_deref()
        .and_then(datetime_minutes)
        .unwrap_or((moment.date.clone(), moment.minutes));
    let day_diff = calendar::parse_date(&moment.date).map(|v| v.3).unwrap_or(0)
        - calendar::parse_date(&start_date).map(|v| v.3).unwrap_or(0);
    let break_minutes = (day_diff * 24 * 60 + moment.minutes - start_minutes).max(0);
    let _ = c.execute(
        "UPDATE attendances SET break_end_at=?1,break_minutes=?2,updated_at=datetime('now') WHERE id=?3",
        params![format!("{} {}", moment.date, moment.hms), break_minutes, row.id]);
    db::notify(c, user_id, "Istirahat selesai",
        &format!("Istirahat selesai pukul {} WIB. Durasi {break_minutes} menit.", moment.hms),
        "attendance");
    Ok(json!({
        "break_minutes": break_minutes,
        "attendance": attendance_json(c, row.id),
    }))
}

pub async fn break_end(request: Request) -> Response {
    let Some(user) = auth(&request) else { return unauthorized() };
    let body = body_json(&request);
    let c = db::conn();
    match do_break_end(&c, &user, &body, &now_moment()) {
        Ok(result) => resp(200, json!({
            "message":"Istirahat selesai.",
            "break_minutes": result["break_minutes"].clone(),
            "attendance": result["attendance"].clone(),
        })),
        Err(r) => r.into_response(),
    }
}

pub async fn attendance_history(request: Request) -> Response {
    let Some(user) = auth(&request) else { return unauthorized() };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let month = month_param(&request);
    let (start, end) = month_range(&month);
    let c = db::conn();
    let history = super::presenters::attendances_json(
        &c,
        "WHERE a.user_id=?1 AND a.date>=?2 AND a.date<?3 ORDER BY a.date DESC",
        &[&user_id, &start, &end],
    );
    resp(200, json!({"month": month, "history": history}))
}
