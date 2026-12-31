//! Handler dashboard mobile.
//!
//! Kehadiran bulan ini hanya menghitung absensi final
//! (approval_status='approved'), absensi luar jam yang pending
//! tampil di `today` dan dihitung terpisah. Hitungan ringkasan
//! dari repository stats (aggregate builder/ORM bawaan).

use laravel::db::col;
use laravel::prelude::*;
use serde_json::{Value, json};

use super::common::*;
use crate::application::{recap, shift_swaps};
use crate::domain::calendar;
use crate::repositories::{attendances, stats};
use crate::services::clock;

pub async fn dashboard(request: Request) -> Response {
    let Some(user) = auth(&request).await else {
        return unauthorized();
    };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let (today, _, _) = clock::now_wib();
    let month = clock::month_wib();
    let (month_start, month_end) = month_range(&month);
    let yesterday = calendar::add_days(&today, -1).unwrap_or_else(|| today.clone());
    // Hari ini, atau absensi shift malam kemarin yang masih terbuka.
    let mut today_att: Value = attendances::attendances_from(
        attendances::attendance_query()
            .filter(col("a.user_id").eq(user_id) & col("a.date").eq(today.as_str())),
    )
    .await
    .into_iter()
    .next()
    .unwrap_or(json!(null));
    if today_att.is_null() {
        today_att = attendances::attendances_from(attendances::attendance_query().filter(
            col("a.user_id").eq(user_id)
                & col("a.date").eq(yesterday.as_str())
                & col("a.check_out_at").is_null(),
        ))
        .await
        .into_iter()
        .next()
        .unwrap_or(json!(null));
    }
    let is_admin = crate::domain::rbac::Role::parse(user["role"].as_str().unwrap_or_default())
        .can_approve_any();
    let (
        present,
        late,
        unread,
        pending_leave,
        pending_overtime,
        pending_shift_swap,
        incoming_shift_swap,
        pending_face_change,
        pending_attendance,
        face_count,
        pending_approvals,
    ) = stats::dashboard_counts(user_id, &month_start, &month_end, is_admin).await;
    let office = match user["office_id"].as_i64() {
        Some(id) => office_json(id).await,
        None => json!(null),
    };
    let effective_shift_id = shift_swaps::effective_shift_id(user_id, &today).await;
    let shift = match effective_shift_id {
        Some(id) => shift_json(id).await,
        None => json!(null),
    };
    let holiday = recap::is_holiday(&today).await;
    let on_break = today_att["on_break"].as_bool().unwrap_or(false);
    let wfh_request_id = crate::repositories::v020::approved_wfh_on(user_id, &today).await;
    resp(
        200,
        json!({
            "user": user_json(user_id).await, "office": office, "shift": shift,
            "effective_shift_id": effective_shift_id,
            "is_holiday": holiday.is_some(),
            "holiday_name": holiday.clone(),
            "pending_approvals": pending_approvals,
            "holiday": holiday.clone().map(|name| json!({"date": today, "name": name})),
            "is_weekend": calendar::is_weekend(&today),
            "face_enrolled": face_count > 0,
            "wfh_approved_today": wfh_request_id.is_some(),
            "wfh_request_id": wfh_request_id,
            "work_mode_today": if wfh_request_id.is_some() { "wfh" } else { "office" },
            "on_break": on_break,
            "break_status": today_att["break_status"].clone(),
            "date": today, "today": today_att.clone(), "today_attendance": today_att,
            "unread_notifications": unread,
            "pending_attendance": pending_attendance,
            "month": month,
            "summary": {
                "present_days": present, "present": present,
                "late_days": late, "late": late,
                "unread_notifications": unread,
                "pending_leave": pending_leave, "pending_overtime": pending_overtime,
                "pending_shift_swap": pending_shift_swap,
                "incoming_shift_swap": incoming_shift_swap,
                "pending_face_change": pending_face_change,
                "pending_attendance": pending_attendance
            }
        }),
    )
}
