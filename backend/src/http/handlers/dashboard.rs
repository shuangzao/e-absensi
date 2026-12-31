//! Handler dashboard mobile.
//!
//! Semua hitungan ringkasan diambil dalam satu query gabungan;
//! kehadiran bulan ini hanya menghitung absensi final
//! (approval_status='approved'), absensi luar jam yang pending
//! tampil di `today` dan dihitung terpisah.

use laravel::prelude::*;
use serde_json::{Value, json};

use super::common::*;
use super::presenters::{attendance_select, attendances_from};
use crate::application::{recap, shift_swaps};
use crate::domain::calendar;
use crate::repositories::query;
use crate::services::{clock, db};

pub async fn dashboard(request: Request) -> Response {
    let Some(user) = auth(&request) else { return unauthorized() };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let c = db::conn();
    let (today, _, _) = clock::now_wib();
    let month = clock::month_wib();
    let (month_start, month_end) = month_range(&month);
    let yesterday = calendar::add_days(&today, -1).unwrap_or_else(|| today.clone());
    // Hari ini, atau absensi shift malam kemarin yang masih terbuka.
    let today_att: Value = attendances_from(
        &c,
        attendance_select()
            .where_eq("a.user_id", user_id)
            .where_eq("a.date", today.as_str()),
    )
    .into_iter()
    .next()
    .or_else(|| {
        attendances_from(
            &c,
            attendance_select()
                .where_eq("a.user_id", user_id)
                .where_eq("a.date", yesterday.as_str())
                .where_expr("a.check_out_at IS NULL"),
        )
        .into_iter()
        .next()
    })
    .unwrap_or(json!(null));
    let is_admin = user["role"].as_str() == Some("admin");
    let counts = dashboard_counts(&c, user_id, &month_start, &month_end, is_admin);
    let (
        present, late, unread, pending_leave, pending_overtime,
        pending_shift_swap, incoming_shift_swap, pending_face_change,
        pending_attendance, face_count, pending_approvals,
    ) = counts;
    let office = user["office_id"].as_i64().map(|id| office_json(&c, id)).unwrap_or(json!(null));
    let effective_shift_id = shift_swaps::effective_shift_id(&c, user_id, &today);
    let shift = effective_shift_id.map(|id| shift_json(&c, id)).unwrap_or(json!(null));
    let holiday = recap::is_holiday(&c, &today);
    let on_break = today_att["on_break"].as_bool().unwrap_or(false);
    resp(200, json!({
        "user": user_json(&c, user_id), "office": office, "shift": shift,
        "effective_shift_id": effective_shift_id,
        "is_holiday": holiday.is_some(),
        "holiday_name": holiday.clone(),
        "pending_approvals": pending_approvals,
        "holiday": holiday.clone().map(|name| json!({"date": today, "name": name})),
        "is_weekend": calendar::is_weekend(&today),
        "face_enrolled": face_count > 0,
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
    }))
}

/// Repository lokal: semua hitungan dashboard + badge approval.
///
/// Kompleks: 11 subquery agregat lintas tabel (termasuk cabang
/// admin vs atasan) dalam satu query agar dashboard tidak menjadi
/// belasan query hitung terpisah; builder tidak mendukung subquery
/// skalar, jadi lewat complex_first di helper ini saja.
fn dashboard_counts(
    c: &rusqlite::Connection,
    user_id: i64,
    month_start: &str,
    month_end: &str,
    is_admin: bool,
) -> (i64, i64, i64, i64, i64, i64, i64, i64, i64, i64, i64) {
    let is_admin = is_admin as i64;
    query::complex_first(
        c,
        "SELECT
       (SELECT COUNT(*) FROM attendances WHERE user_id=?1
          AND date>=?2 AND date<?3 AND check_in_at IS NOT NULL
          AND approval_status='approved'),
       (SELECT COUNT(*) FROM attendances WHERE user_id=?1
          AND date>=?2 AND date<?3 AND status='telat'
          AND approval_status='approved'),
       (SELECT COUNT(*) FROM notifications WHERE user_id=?1 AND is_read=0),
       (SELECT COUNT(*) FROM leave_requests WHERE user_id=?1 AND status='pending'),
       (SELECT COUNT(*) FROM overtimes WHERE user_id=?1 AND status='pending'),
       (SELECT COUNT(*) FROM shift_swaps WHERE requester_id=?1
          AND status IN ('pending_target','pending_approval')),
       (SELECT COUNT(*) FROM shift_swaps WHERE target_user_id=?1
          AND status='pending_target'),
       (SELECT COUNT(*) FROM face_change_requests
          WHERE user_id=?1 AND status='pending'),
       (SELECT COUNT(*) FROM attendances
          WHERE user_id=?1 AND approval_status='pending'),
       (SELECT COUNT(*) FROM face_templates WHERE user_id=?1),
       CASE WHEN ?4=1 THEN
         (SELECT COUNT(*) FROM attendances WHERE approval_status='pending')
         + (SELECT COUNT(*) FROM leave_requests WHERE status='pending')
         + (SELECT COUNT(*) FROM overtimes WHERE status='pending')
         + (SELECT COUNT(*) FROM shift_swaps WHERE status='pending_approval')
         + (SELECT COUNT(*) FROM face_change_requests WHERE status='pending')
       ELSE
         (SELECT COUNT(*) FROM attendances a JOIN users u ON u.id=a.user_id
            WHERE a.approval_status='pending' AND u.supervisor_id=?1)
         + (SELECT COUNT(*) FROM leave_requests l JOIN users u ON u.id=l.user_id
            WHERE l.status='pending' AND u.supervisor_id=?1)
         + (SELECT COUNT(*) FROM overtimes o JOIN users u ON u.id=o.user_id
            WHERE o.status='pending' AND u.supervisor_id=?1)
         + (SELECT COUNT(*) FROM shift_swaps w JOIN users u ON u.id=w.requester_id
            WHERE w.status='pending_approval' AND u.supervisor_id=?1)
       END",
        &[&user_id, &month_start, &month_end, &is_admin],
        |r| {
            Ok((
                r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?,
                r.get::<_, i64>(3)?, r.get::<_, i64>(4)?, r.get::<_, i64>(5)?,
                r.get::<_, i64>(6)?, r.get::<_, i64>(7)?, r.get::<_, i64>(8)?,
                r.get::<_, i64>(9)?, r.get::<_, i64>(10)?,
            ))
        },
    )
    .unwrap_or_default()
}
