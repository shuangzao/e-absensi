//! Inti absensi masuk/pulang/istirahat (online + offline sync)
//! termasuk kebijakan luar jam kerja dan lembur otomatis.

use laravel::prelude::*;
use serde_json::{Value, json};

use super::common::*;
use super::face::{require_selfie, validate_location, verify_face};
use super::requests::overtime_json;
use crate::application::{overtime as overtime_app, recap, shift_swaps};
use crate::domain::{attendance_policy, calendar};
use crate::infrastructure::notifications;
use laravel::db::col;

use crate::repositories::{attendances, offices};
use crate::services::{clock, db};

pub(crate) struct Moment {
    pub(crate) date: String,
    pub(crate) minutes: i64,
    pub(crate) hms: String,
    pub(crate) unix: i64,
}

pub(crate) fn now_moment() -> Moment {
    let (date, minutes, hms) = clock::now_wib();
    Moment {
        date,
        minutes,
        hms,
        unix: clock::now_unix(),
    }
}

pub(crate) fn moment_from_unix(unix: i64) -> Moment {
    let (date, minutes, hms) = calendar::wib_from_unix(unix);
    Moment {
        date,
        minutes,
        hms,
        unix,
    }
}

fn outside_reason_from(body: &Value) -> String {
    body["outside_reason"]
        .as_str()
        .or_else(|| body["note"].as_str())
        .unwrap_or_default()
        .trim()
        .to_string()
}

fn outside_reason_required(kind: &str) -> ApiError {
    let message = match kind {
        "holiday" => "Hari ini hari libur. Absen di luar jam kerja wajib disertai alasan.",
        "weekend" => "Hari ini akhir pekan. Absen di luar jam kerja wajib disertai alasan.",
        "early" => {
            "Kamu absen jauh sebelum jam mulai shift. Absen di luar jam kerja wajib disertai alasan."
        }
        "after_hours" => {
            "Kamu absen jauh sesudah jam pulang shift. Absen di luar jam kerja wajib disertai alasan."
        }
        _ => "Absen di luar jam kerja wajib disertai alasan.",
    };
    api_resp(
        422,
        json!({
            "message": message, "code": "outside_reason_required",
            "reason": "outside_reason_required", "outside_kind": kind,
            "requires_outside_reason": true
        }),
    )
}

struct ShiftInfo {
    start_min: i64,
    end_min: i64,
    tolerance: i64,
}

async fn shift_info(shift_id: Option<i64>) -> Option<ShiftInfo> {
    let (start, end, tolerance) = offices::shift_window(shift_id?).await?;
    Some(ShiftInfo {
        start_min: clock::parse_hhmm(&start)?,
        end_min: clock::parse_hhmm(&end)?,
        tolerance,
    })
}

pub(crate) async fn do_check_in(
    user: &Value,
    body: &Value,
    moment: &Moment,
) -> Result<Value, ApiError> {
    let user_id = user["id"].as_i64().unwrap_or_default();
    let wfh_request_id = crate::repositories::v020::approved_wfh_on(user_id, &moment.date).await;
    let loc = validate_location(
        user,
        body,
        moment.unix,
        &format!("{} {}", moment.date, moment.hms),
        wfh_request_id.is_some(),
    )
    .await?;
    let existing = attendances::existing_check_in(user_id, &moment.date).await;
    if let Some((_, Some(_))) = existing {
        return Err(api_resp(
            409,
            json!({"message":"Kamu sudah absen masuk hari ini."}),
        ));
    }
    // Anti titip absen berlapis: perangkat terikat + wajah cocok + selfie.
    let device = check_device(user_id, body).await?;
    let (face_score, face_hash) = verify_face(user_id, body).await?;
    // Shift efektif tanggal ini (assignment tukar shift bila ada).
    let shift_id = shift_swaps::effective_shift_id(user_id, &moment.date).await;
    let shift = shift_info(shift_id).await;
    let is_holiday = recap::is_holiday(&moment.date).await.is_some();
    let is_weekend = calendar::is_weekend(&moment.date);
    let window = shift
        .as_ref()
        .map(|sh| attendance_policy::shift_window(sh.start_min, sh.end_min, moment.minutes))
        .unwrap_or((moment.minutes, moment.minutes));
    let outside_kind =
        attendance_policy::check_in_outside_kind(is_holiday, is_weekend, moment.minutes, window);
    let reason = outside_reason_from(body);
    if let Some(kind) = outside_kind {
        if reason.is_empty() {
            return Err(outside_reason_required(kind));
        }
    }
    let selfie = require_selfie(body, user_id, &moment.date, "in").await?;
    bind_or_flag_device(user_id, Some(&device)).await;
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
    let note = body["note"]
        .as_str()
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_string)
        .or_else(|| {
            if reason.is_empty() {
                None
            } else {
                Some(reason.clone())
            }
        });
    let result = attendances::insert_check_in(&attendances::NewAttendance {
        user_id,
        office_id: loc.office_id,
        shift_id,
        date: &moment.date,
        check_in_at: format!("{} {}", moment.date, moment.hms),
        check_in_lat: loc.lat,
        check_in_lng: loc.lng,
        check_in_distance_m: loc.distance_m,
        status: &status,
        late_minutes,
        selfie_in_path: &selfie.0,
        selfie_in_hash: &selfie.1,
        device_id: &device,
        face_score,
        face_template_hash_in: &face_hash,
        note: note.as_deref(),
        outside_reason: if outside_kind.is_some() {
            Some(reason.as_str())
        } else {
            None
        },
        outside_kind,
        is_outside_hours: outside_kind.is_some(),
        // Luar jam tidak final: menunggu keputusan atasan/admin.
        approval_status: if outside_kind.is_some() {
            "pending"
        } else {
            "approved"
        },
        work_mode: if wfh_request_id.is_some() {
            "wfh"
        } else {
            "office"
        },
        wfh_request_id,
    })
    .await;
    match result {
        Some(id) => {
            if outside_kind.is_some() {
                let _ = crate::application::workflow::start(
                    "attendance",
                    id,
                    user_id,
                    None,
                    None,
                )
                .await;
            }
            let note = if status == "telat" {
                format!(
                    "Absen masuk tercatat pukul {} WIB (telat {}).",
                    moment.hms,
                    clock::duration_text(late_minutes)
                )
            } else if outside_kind.is_some() {
                format!(
                    "Absen masuk di luar jam kerja tercatat pukul {} WIB dan menunggu persetujuan atasan/admin. Alasan: {reason}",
                    moment.hms
                )
            } else {
                format!("Absen masuk tercatat pukul {} WIB.", moment.hms)
            };
            db::notify_target(
                user_id,
                if outside_kind.is_some() {
                    "Absen masuk menunggu persetujuan"
                } else {
                    "Absen masuk berhasil"
                },
                &note,
                "attendance",
                Some("attendance"),
                Some(id),
            )
            .await;
            if outside_kind.is_some() {
                notifications::notify_approvers(
                    user_id,
                    "Absen luar jam menunggu persetujuan",
                    &format!(
                        "{} absen masuk di luar jam kerja pada {} pukul {} WIB. Alasan: {reason}",
                        user["name"].as_str().unwrap_or("Karyawan"),
                        moment.date,
                        moment.hms
                    ),
                    "attendance",
                    false,
                )
                .await;
            }
            Ok(attendances::attendance_json(id).await)
        }
        None => Err(api_resp(
            409,
            json!({"message":"Kamu sudah absen masuk hari ini."}),
        )),
    }
}

pub async fn check_in(request: Request) -> Response {
    let Some(user) = auth(&request).await else {
        return unauthorized();
    };
    let body = body_json(&request);
    match do_check_in(&user, &body, &now_moment()).await {
        Ok(attendance) => resp(
            201,
            json!({
            "message": if attendance["approval_status"].as_str() == Some("pending") {
                "Absen masuk di luar jam kerja tercatat dan menunggu persetujuan atasan/admin."
            } else {
                "Absen masuk berhasil."
            },
            "attendance": attendance }),
        ),
        Err(r) => r.into_response(),
    }
}

type AttendanceRow = attendances::DayRow;

/// Baris absensi untuk pulang/istirahat: tanggal momen, atau kemarin
/// yang masih terbuka (shift malam melewati tengah malam).
async fn open_attendance(user_id: i64, date: &str) -> Option<AttendanceRow> {
    let today = attendances::day_row(user_id, date).await;
    let yesterday = match calendar::add_days(date, -1) {
        Some(d) => attendances::day_row(user_id, &d).await,
        None => None,
    }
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

pub(crate) async fn do_check_out(
    user: &Value,
    body: &Value,
    moment: &Moment,
) -> Result<Value, ApiError> {
    let user_id = user["id"].as_i64().unwrap_or_default();
    let Some(row) = open_attendance(user_id, &moment.date).await else {
        return Err(api_resp(
            409,
            json!({"message":"Kamu belum absen masuk hari ini."}),
        ));
    };
    let Some(check_in_at) = row.check_in_at.clone() else {
        return Err(api_resp(
            409,
            json!({"message":"Kamu belum absen masuk hari ini."}),
        ));
    };
    if row.check_out_at.is_some() {
        return Err(api_resp(
            409,
            json!({"message":"Kamu sudah absen pulang hari ini."}),
        ));
    }
    if row.break_start_at.is_some() && row.break_end_at.is_none() {
        return Err(api_err_code(
            409,
            "still_on_break",
            "Kamu masih istirahat. Akhiri istirahat dulu sebelum absen pulang.",
        ));
    }
    let wfh_approved = row.work_mode == "wfh"
        || crate::repositories::v020::approved_wfh_on(user_id, &row.date)
            .await
            .is_some();
    let loc = validate_location(
        user,
        body,
        moment.unix,
        &format!("{} {}", moment.date, moment.hms),
        wfh_approved,
    )
    .await?;
    check_device(user_id, body).await?;
    let (_, face_hash_out) = verify_face(user_id, body).await?;
    // Jendela shift absensi ini (assignment tanggal absensi bila ada).
    let shift_id = match row.shift_id {
        Some(id) => Some(id),
        None => shift_swaps::effective_shift_id(user_id, &row.date).await,
    };
    let shift = shift_info(shift_id).await;
    let (_, in_minutes) = datetime_minutes(&check_in_at).unwrap_or((row.date.clone(), 0));
    let window = shift
        .as_ref()
        .map(|sh| attendance_policy::shift_window(sh.start_min, sh.end_min, in_minutes))
        .unwrap_or((in_minutes, in_minutes));
    let out_abs = attendance_policy::checkout_abs(in_minutes, moment.minutes);
    let checkout_outside =
        shift.is_some() && attendance_policy::is_checkout_outside(out_abs, window);
    let reason = outside_reason_from(body);
    if checkout_outside && reason.is_empty() {
        return Err(outside_reason_required("late_checkout"));
    }
    let selfie = require_selfie(body, user_id, &row.date, "out").await?;
    // Jam kerja bersih = total di kantor dikurangi istirahat.
    let gross = (out_abs - in_minutes).max(0);
    let work = (gross - row.break_minutes).max(0);
    let is_holiday = recap::is_holiday(&row.date).await.is_some();
    let is_weekend = calendar::is_weekend(&row.date);
    let outside_minutes = if shift.is_some() {
        attendance_policy::outside_minutes(
            is_holiday, is_weekend, in_minutes, out_abs, work, window,
        )
    } else if is_holiday || is_weekend {
        work
    } else {
        0
    };
    let outside_kind = row.outside_kind.clone().or_else(|| {
        if checkout_outside {
            Some("late_checkout".to_string())
        } else {
            None
        }
    });
    let outside_reason = if reason.is_empty() {
        row.outside_reason.clone()
    } else {
        Some(reason.clone())
    };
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
            (
                row.reviewed_by,
                row.reviewed_at.clone(),
                row.review_note.clone(),
            )
        };
    attendances::update_check_out(
        row.id,
        &attendances::CheckOutUpdate {
            check_out_at: format!("{} {}", moment.date, moment.hms),
            check_out_lat: loc.lat,
            check_out_lng: loc.lng,
            check_out_distance_m: loc.distance_m,
            work_minutes: work,
            selfie_out_path: &selfie.0,
            selfie_out_hash: &selfie.1,
            outside_reason: outside_reason.as_deref(),
            outside_kind: outside_kind.as_deref(),
            outside_minutes,
            is_outside_hours: outside_minutes > 0 || outside_kind.is_some(),
            approval_status,
            reviewed_by,
            reviewed_at: reviewed_at.as_deref(),
            review_note: review_note.as_deref(),
            face_template_hash_out: &face_hash_out,
        },
    )
    .await;
    db::notify_target(
        user_id,
        if approval_status == "pending" {
            "Absen pulang menunggu persetujuan"
        } else {
            "Absen pulang berhasil"
        },
        &format!(
            "Absen pulang tercatat pukul {} WIB. Total kerja {}.{}",
            moment.hms,
            clock::duration_text(work),
            if approval_status == "pending" {
                " Absensi di luar jam kerja menunggu persetujuan atasan/admin."
            } else {
                ""
            }
        ),
        "attendance",
        Some("attendance"),
        Some(row.id),
    )
    .await;
    if approval_status == "pending" {
        // Mulai alur bila belum ada (mis. masuk normal, pulang
        // luar jam); start() idempoten untuk instance existing.
        let _ =
            crate::application::workflow::start("attendance", row.id, user_id, None, None).await;
    }
    if checkout_outside && approval_status == "pending" {
        notifications::notify_approvers(
            user_id,
            "Absen luar jam menunggu persetujuan",
            &format!(
                "{} absen pulang di luar jam kerja pada {} pukul {} WIB. Alasan: {}",
                user["name"].as_str().unwrap_or("Karyawan"),
                row.date,
                moment.hms,
                outside_reason.clone().unwrap_or_default()
            ),
            "attendance",
            false,
        )
        .await;
    }
    // Lembur luar jam pending dengan bukti selfie + lokasi pulang.
    // Indeks unik parsial attendance_id mencegah dobel.
    let mut overtime_outside = json!(null);
    if outside_minutes > 0 && approval_status != "rejected" {
        let (start_abs, end_abs) = if is_holiday || is_weekend {
            (in_minutes, out_abs)
        } else if checkout_outside
            && in_minutes >= window.0 - attendance_policy::EARLY_GRACE_MINUTES
        {
            (
                window.1 + attendance_policy::CHECKOUT_GRACE_MINUTES,
                out_abs,
            )
        } else {
            (in_minutes, out_abs)
        };
        let overtime_reason = outside_reason
            .clone()
            .unwrap_or_else(|| "Absen di luar jam kerja".to_string());
        if let Some(overtime_id) = overtime_app::insert_overtime(&overtime_app::NewOvertime {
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
        })
        .await
        {
            let _ = crate::application::workflow::start(
                "overtime",
                overtime_id,
                user_id,
                None,
                None,
            )
            .await;
            overtime_outside = overtime_json(overtime_id).await;
            db::notify(user_id, "Lembur luar jam diajukan",
                &format!("{} di luar jam kerja diajukan sebagai lembur dan menunggu persetujuan.", clock::duration_text(outside_minutes)),
                "overtime").await;
            notifications::notify_approvers(user_id, "Lembur luar jam menunggu persetujuan",
                &format!("{} absen di luar jam kerja pada {} ({}). Alasan: {overtime_reason}",
                    user["name"].as_str().unwrap_or("Karyawan"), row.date, clock::duration_text(outside_minutes)),
                "overtime", false).await;
        }
    }
    Ok(json!({
        "attendance": attendances::attendance_json(row.id).await,
        "overtime_outside_hours": overtime_outside,
    }))
}

pub async fn check_out(request: Request) -> Response {
    let Some(user) = auth(&request).await else {
        return unauthorized();
    };
    let body = body_json(&request);
    match do_check_out(&user, &body, &now_moment()).await {
        Ok(result) => resp(
            200,
            json!({
                "message": if result["attendance"]["approval_status"].as_str() == Some("pending") {
                    "Absen pulang di luar jam kerja tercatat dan menunggu persetujuan atasan/admin."
                } else {
                    "Absen pulang berhasil."
                },
                "attendance": result["attendance"].clone(),
                "overtime_outside_hours": result["overtime_outside_hours"].clone(),
            }),
        ),
        Err(r) => r.into_response(),
    }
}

// ---------- Jam istirahat ----------

pub(crate) async fn do_break_start(
    user: &Value,
    body: &Value,
    moment: &Moment,
) -> Result<Value, ApiError> {
    let user_id = user["id"].as_i64().unwrap_or_default();
    check_device(user_id, body).await?;
    let Some(row) = open_attendance(user_id, &moment.date).await else {
        return Err(api_err_code(
            409,
            "not_checked_in",
            "Kamu belum absen masuk hari ini. Istirahat hanya setelah absen masuk.",
        ));
    };
    if row.check_in_at.is_none() {
        return Err(api_err_code(
            409,
            "not_checked_in",
            "Kamu belum absen masuk hari ini. Istirahat hanya setelah absen masuk.",
        ));
    }
    if row.check_out_at.is_some() {
        return Err(api_err_code(
            409,
            "already_checked_out",
            "Kamu sudah absen pulang hari ini, tidak bisa mulai istirahat.",
        ));
    }
    if row.break_start_at.is_some() && row.break_end_at.is_none() {
        return Err(api_err_code(
            409,
            "already_on_break",
            "Kamu sedang istirahat.",
        ));
    }
    if row.break_end_at.is_some() {
        return Err(api_err_code(
            409,
            "break_already_taken",
            "Istirahat hari ini sudah selesai. Satu kali istirahat per hari.",
        ));
    }
    attendances::update_break_start(row.id, format!("{} {}", moment.date, moment.hms)).await;
    db::notify(
        user_id,
        "Istirahat dimulai",
        &format!("Istirahat dimulai pukul {} WIB.", moment.hms),
        "attendance",
    )
    .await;
    Ok(attendances::attendance_json(row.id).await)
}

pub async fn break_start(request: Request) -> Response {
    let Some(user) = auth(&request).await else {
        return unauthorized();
    };
    let body = body_json(&request);
    match do_break_start(&user, &body, &now_moment()).await {
        Ok(attendance) => resp(
            200,
            json!({
            "message":"Istirahat dimulai.", "attendance": attendance }),
        ),
        Err(r) => r.into_response(),
    }
}

pub(crate) async fn do_break_end(
    user: &Value,
    body: &Value,
    moment: &Moment,
) -> Result<Value, ApiError> {
    let user_id = user["id"].as_i64().unwrap_or_default();
    check_device(user_id, body).await?;
    let Some(row) = open_attendance(user_id, &moment.date).await else {
        return Err(api_err_code(
            409,
            "not_checked_in",
            "Kamu belum absen masuk hari ini.",
        ));
    };
    if row.check_in_at.is_none() || row.break_start_at.is_none() {
        return Err(api_err_code(
            409,
            "not_on_break",
            "Kamu belum mulai istirahat, tidak bisa mengakhiri istirahat.",
        ));
    }
    if row.break_end_at.is_some() {
        return Err(api_err_code(
            409,
            "break_already_taken",
            "Istirahat hari ini sudah selesai.",
        ));
    }
    if row.check_out_at.is_some() {
        return Err(api_err_code(
            409,
            "already_checked_out",
            "Kamu sudah absen pulang hari ini.",
        ));
    }
    let (start_date, start_minutes) = row
        .break_start_at
        .as_deref()
        .and_then(datetime_minutes)
        .unwrap_or((moment.date.clone(), moment.minutes));
    let day_diff = calendar::parse_date(&moment.date).map(|v| v.3).unwrap_or(0)
        - calendar::parse_date(&start_date).map(|v| v.3).unwrap_or(0);
    let break_minutes = (day_diff * 24 * 60 + moment.minutes - start_minutes).max(0);
    attendances::update_break_end(
        row.id,
        format!("{} {}", moment.date, moment.hms),
        break_minutes,
    )
    .await;
    db::notify(
        user_id,
        "Istirahat selesai",
        &format!(
            "Istirahat selesai pukul {} WIB. Durasi {}.",
            moment.hms,
            clock::duration_text(break_minutes)
        ),
        "attendance",
    )
    .await;
    Ok(json!({
        "break_minutes": break_minutes,
        "attendance": attendances::attendance_json(row.id).await,
    }))
}

pub async fn break_end(request: Request) -> Response {
    let Some(user) = auth(&request).await else {
        return unauthorized();
    };
    let body = body_json(&request);
    match do_break_end(&user, &body, &now_moment()).await {
        Ok(result) => resp(
            200,
            json!({
                "message":"Istirahat selesai.",
                "break_minutes": result["break_minutes"].clone(),
                "attendance": result["attendance"].clone(),
            }),
        ),
        Err(r) => r.into_response(),
    }
}

pub async fn attendance_history(request: Request) -> Response {
    let Some(user) = auth(&request).await else {
        return unauthorized();
    };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let month = month_param(&request);
    let (start, end) = month_range(&month);
    let history = attendances::attendances_from(
        attendances::attendance_query()
            .filter(
                col("a.user_id").eq(user_id)
                    & col("a.date").ge(start.as_str())
                    & col("a.date").lt(end.as_str()),
            )
            .order_by(col("a.date").desc()),
    )
    .await;
    resp(200, json!({"month": month, "history": history}))
}
