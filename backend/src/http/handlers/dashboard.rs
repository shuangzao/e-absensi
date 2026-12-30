//! Handler dashboard mobile.

use laravel::prelude::*;
use rusqlite::params;
use serde_json::{Value, json};

use super::common::*;
use super::presenters::attendance_json;
use crate::application::{recap, shift_swaps};
use crate::domain::calendar;
use crate::services::{clock, db};

pub async fn dashboard(request: Request) -> Response {
    let Some(user) = auth(&request) else { return unauthorized() };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let c = db::conn();
    let (today, _, _) = clock::now_wib();
    let month = clock::month_wib();
    let today_att: Value = c.query_row(
        "SELECT id FROM attendances WHERE user_id=?1 AND date=?2",
        params![user_id, today], |r| r.get::<_, i64>(0))
        .map(|id| attendance_json(&c, id))
        .unwrap_or(json!(null));
    let count = |sql: &str, p: &[&dyn rusqlite::ToSql]| -> i64 {
        c.query_row(sql, p, |r| r.get(0)).unwrap_or(0)
    };
    let present = count(
        "SELECT COUNT(*) FROM attendances WHERE user_id=?1 AND substr(date,1,7)=?2 AND check_in_at IS NOT NULL",
        &[&user_id, &month]);
    let late = count(
        "SELECT COUNT(*) FROM attendances WHERE user_id=?1 AND substr(date,1,7)=?2 AND status='telat'",
        &[&user_id, &month]);
    let unread = count(
        "SELECT COUNT(*) FROM notifications WHERE user_id=?1 AND is_read=0", &[&user_id]);
    let pending_leave = count(
        "SELECT COUNT(*) FROM leave_requests WHERE user_id=?1 AND status='pending'", &[&user_id]);
    let pending_overtime = count(
        "SELECT COUNT(*) FROM overtimes WHERE user_id=?1 AND status='pending'", &[&user_id]);
    let office = user["office_id"].as_i64().map(|id| office_json(&c, id)).unwrap_or(json!(null));
    let effective_shift_id = shift_swaps::effective_shift_id(&c, user_id, &today);
    let shift = effective_shift_id.map(|id| shift_json(&c, id)).unwrap_or(json!(null));
    let holiday = recap::is_holiday(&c, &today);
    let pending_shift_swap = count(
        "SELECT COUNT(*) FROM shift_swaps WHERE requester_id=?1 AND status IN ('pending_target','pending_approval')",
        &[&user_id]);
    let incoming_shift_swap = count(
        "SELECT COUNT(*) FROM shift_swaps WHERE target_user_id=?1 AND status='pending_target'",
        &[&user_id]);
    let pending_face_change = count(
        "SELECT COUNT(*) FROM face_change_requests WHERE user_id=?1 AND status='pending'",
        &[&user_id]);
    // Pending yang menunggu keputusan aktor ini (atasan bawahan langsung;
    // admin semua) untuk badge layar Persetujuan mobile.
    let is_admin = user["role"].as_str() == Some("admin");
    let pending_approvals = if is_admin {
        count("SELECT (SELECT COUNT(*) FROM leave_requests WHERE status='pending')
             + (SELECT COUNT(*) FROM overtimes WHERE status='pending')
             + (SELECT COUNT(*) FROM shift_swaps WHERE status='pending_approval')
             + (SELECT COUNT(*) FROM face_change_requests WHERE status='pending')", &[])
    } else {
        count("SELECT (SELECT COUNT(*) FROM leave_requests l JOIN users u ON u.id=l.user_id
                WHERE l.status='pending' AND u.supervisor_id=?1)
             + (SELECT COUNT(*) FROM overtimes o JOIN users u ON u.id=o.user_id
                WHERE o.status='pending' AND u.supervisor_id=?1)
             + (SELECT COUNT(*) FROM shift_swaps w JOIN users u ON u.id=w.requester_id
                WHERE w.status='pending_approval' AND u.supervisor_id=?1)",
            &[&user_id])
    };
    let face_enrolled = count(
        "SELECT COUNT(*) FROM face_templates WHERE user_id=?1", &[&user_id]) > 0;
    let on_break = today_att["on_break"].as_bool().unwrap_or(false);
    resp(200, json!({
        "user": user_json(&c, user_id), "office": office, "shift": shift,
        "effective_shift_id": effective_shift_id,
        "is_holiday": holiday.is_some(),
        "holiday_name": holiday.clone(),
        "pending_approvals": pending_approvals,
        "holiday": holiday.clone().map(|name| json!({"date": today, "name": name})),
        "is_weekend": calendar::is_weekend(&today),
        "face_enrolled": face_enrolled,
        "on_break": on_break,
        "break_status": today_att["break_status"].clone(),
        "date": today, "today": today_att.clone(), "today_attendance": today_att,
        "unread_notifications": unread,
        "month": month,
        "summary": {
            "present_days": present, "present": present,
            "late_days": late, "late": late,
            "unread_notifications": unread,
            "pending_leave": pending_leave, "pending_overtime": pending_overtime,
            "pending_shift_swap": pending_shift_swap,
            "incoming_shift_swap": incoming_shift_swap,
            "pending_face_change": pending_face_change
        }
    }))
}

