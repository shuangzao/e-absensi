//! Handler payroll dan laporan bulanan.

use laravel::prelude::*;
use rusqlite::params;
use serde_json::{Value, json};

use super::common::*;
use super::presenters::attendance_json;
use crate::infrastructure::settings;
use crate::services::db;

// ---------- Payroll & laporan ----------

pub(crate) struct MonthStats {
    pub(crate) present_days: i64,
    pub(crate) late_days: i64,
    pub(crate) late_minutes: i64,
    pub(crate) work_minutes: i64,
    pub(crate) leave_days: i64,
    pub(crate) overtime_hours_approved: f64,
    pub(crate) overtime_amount_approved: i64,
    pub(crate) overtime_hours_pending: f64,
    pub(crate) overtime_amount_pending: i64,
    pub(crate) break_minutes: i64,
    pub(crate) break_days: i64,
}

pub(crate) fn month_stats(c: &rusqlite::Connection, user_id: i64, month: &str) -> MonthStats {
    let one = |sql: &str| -> i64 {
        c.query_row(sql, params![user_id, month], |r| r.get(0)).unwrap_or(0)
    };
    let one_f = |sql: &str| -> f64 {
        c.query_row(sql, params![user_id, month], |r| r.get(0)).unwrap_or(0.0)
    };
    MonthStats {
        present_days: one("SELECT COUNT(*) FROM attendances WHERE user_id=?1 AND substr(date,1,7)=?2 AND check_in_at IS NOT NULL"),
        late_days: one("SELECT COUNT(*) FROM attendances WHERE user_id=?1 AND substr(date,1,7)=?2 AND status='telat'"),
        late_minutes: one("SELECT COALESCE(SUM(late_minutes),0) FROM attendances WHERE user_id=?1 AND substr(date,1,7)=?2"),
        work_minutes: one("SELECT COALESCE(SUM(work_minutes),0) FROM attendances WHERE user_id=?1 AND substr(date,1,7)=?2"),
        leave_days: one("SELECT COUNT(*) FROM leave_requests WHERE user_id=?1 AND substr(start_date,1,7)=?2 AND status='disetujui'"),
        overtime_hours_approved: one_f("SELECT COALESCE(SUM(hours),0) FROM overtimes WHERE user_id=?1 AND substr(date,1,7)=?2 AND status='disetujui'"),
        overtime_amount_approved: one("SELECT COALESCE(SUM(amount),0) FROM overtimes WHERE user_id=?1 AND substr(date,1,7)=?2 AND status='disetujui'"),
        overtime_hours_pending: one_f("SELECT COALESCE(SUM(hours),0) FROM overtimes WHERE user_id=?1 AND substr(date,1,7)=?2 AND status='pending'"),
        overtime_amount_pending: one("SELECT COALESCE(SUM(amount),0) FROM overtimes WHERE user_id=?1 AND substr(date,1,7)=?2 AND status='pending'"),
        break_minutes: one("SELECT COALESCE(SUM(break_minutes),0) FROM attendances WHERE user_id=?1 AND substr(date,1,7)=?2"),
        break_days: one("SELECT COUNT(*) FROM attendances WHERE user_id=?1 AND substr(date,1,7)=?2 AND break_end_at IS NOT NULL"),
    }
}

pub async fn payroll(request: Request) -> Response {
    let Some(user) = auth(&request) else { return unauthorized() };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let month = month_param(&request);
    let c = db::conn();
    let s = month_stats(&c, user_id, &month);
    let base_salary = user["base_salary"].as_i64().unwrap_or_else(db::default_base_salary);
    // Potongan telat: per menit = gaji pokok / (22 hari x 8 jam x 60 menit).
    let per_minute = base_salary as f64 / (22.0 * 8.0 * 60.0);
    let late_deduction = (per_minute * s.late_minutes as f64).round() as i64;
    let total = base_salary - late_deduction + s.overtime_amount_approved;
    resp(200, json!({
        "month": month, "period": month,
        "payroll": {
            "period": month, "basic_salary": base_salary, "allowance": 0,
            "overtime_pay": s.overtime_amount_approved,
            "deduction": late_deduction, "total": total,
            "status": "estimasi", "pay_date": null
        },
        "basic_salary": base_salary, "deduction": late_deduction,
        "overtime_pay": s.overtime_amount_approved, "total": total,
        "user": {"id": user_id, "name": user["name"], "position": user["position"]},
        "base_salary": base_salary,
        "present_days": s.present_days,
        "late_days": s.late_days,
        "late_minutes": s.late_minutes,
        "late_deduction": late_deduction,
        "overtime_hours_approved": s.overtime_hours_approved,
        "overtime_pay_approved": s.overtime_amount_approved,
        "overtime_hours_pending": s.overtime_hours_pending,
        "overtime_pay_pending": s.overtime_amount_pending,
        "total_pay": total,
        "overtime_rates": settings::settings_json(&c)["overtime"].clone(),
        "formula": format!("total = gaji_pokok - (menit_telat x gaji_pokok/10560) + lembur_disetujui (amount tersimpan); upah lembur sejam = gaji_pokok/{}; jam pertama {}x, berikutnya {}x",
            settings::overtime_rates(&c).divisor,
            settings::overtime_rates(&c).first_multiplier,
            settings::overtime_rates(&c).next_multiplier)
    }))
}

pub async fn monthly_report(request: Request) -> Response {
    let Some(user) = auth(&request) else { return unauthorized() };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let month = month_param(&request);
    let c = db::conn();
    let s = month_stats(&c, user_id, &month);
    let ids: Vec<i64> = c.prepare(
        "SELECT id FROM attendances WHERE user_id=?1 AND substr(date,1,7)=?2 ORDER BY date ASC")
        .and_then(|mut st| st.query_map(params![user_id, month], |r| r.get(0))
            .map(|rows| rows.filter_map(|r| r.ok()).collect()))
        .unwrap_or_default();
    let days: Vec<Value> = ids.iter().map(|id| attendance_json(&c, *id)).collect();
    let leave_count: i64 = c.query_row(
        "SELECT COUNT(*) FROM leave_requests WHERE user_id=?1 AND substr(start_date,1,7)=?2",
        params![user_id, month], |r| r.get(0)).unwrap_or(0);
    resp(200, json!({
        "month": month,
        "present": s.present_days, "late": s.late_days,
        "leave": leave_count,
        "overtime_hours": s.overtime_hours_approved + s.overtime_hours_pending,
        "total_work_hours": (s.work_minutes as f64 / 60.0 * 100.0).round() / 100.0,
        "total_break_minutes": s.break_minutes,
        "break_days": s.break_days,
        "avg_break_minutes": if s.break_days > 0 {
            (s.break_minutes as f64 / s.break_days as f64 * 10.0).round() / 10.0
        } else { 0.0 },
        "summary": {
            "month": month,
            "present_days": s.present_days, "present": s.present_days,
            "late_days": s.late_days, "late": s.late_days,
            "leave": leave_count,
            "overtime_hours": s.overtime_hours_approved + s.overtime_hours_pending,
            "total_work_hours": (s.work_minutes as f64 / 60.0 * 100.0).round() / 100.0,
            "late_minutes": s.late_minutes,
            "work_minutes": s.work_minutes,
            "leave_requests": leave_count,
            "leave_approved": s.leave_days,
            "overtime_hours_approved": s.overtime_hours_approved,
            "overtime_hours_pending": s.overtime_hours_pending,
            "total_break_minutes": s.break_minutes,
            "break_days": s.break_days,
            "avg_break_minutes": if s.break_days > 0 {
                (s.break_minutes as f64 / s.break_days as f64 * 10.0).round() / 10.0
            } else { 0.0 }
        },
        "days": days
    }))
}

