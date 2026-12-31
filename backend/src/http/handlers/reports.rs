//! Handler payroll dan laporan bulanan.

use laravel::prelude::*;
use serde_json::json;

use super::common::*;
use super::presenters::{attendance_select, attendances_from};
use crate::infrastructure::settings;
use crate::repositories::{Select, col, raw};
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
    // Tiga query gabungan (absensi final, izin, lembur per status),
    // bukan satu query per angka. Absensi pending/ditolak dan
    // lembur terkait absensi non-final tidak dihitung.
    let (start, end) = month_range(month);
    // Agregat absensi final lewat builder (kolom raw ekspresi SUM).
    let attendance = Select::table("attendances")
        .columns(vec![
            raw("COALESCE(SUM(check_in_at IS NOT NULL),0)"),
            raw("COALESCE(SUM(status='telat'),0)"),
            raw("COALESCE(SUM(late_minutes),0)"),
            raw("COALESCE(SUM(work_minutes),0)"),
            raw("COALESCE(SUM(break_minutes),0)"),
            raw("COALESCE(SUM(break_end_at IS NOT NULL),0)"),
        ])
        .where_eq("user_id", user_id)
        .where_op("date", ">=", start.as_str())
        .where_op("date", "<", end.as_str())
        .where_expr("approval_status='approved'")
        .first(c, |r| {
            Ok((
                r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?,
                r.get::<_, i64>(3)?, r.get::<_, i64>(4)?, r.get::<_, i64>(5)?,
            ))
        })
        .unwrap_or_default();
    let leave_days: i64 = Select::table("leave_requests")
        .where_eq("user_id", user_id)
        .where_op("start_date", ">=", start.as_str())
        .where_op("start_date", "<", end.as_str())
        .where_expr("status='disetujui'")
        .count(c);
    let (mut overtime_hours_approved, mut overtime_amount_approved) = (0.0f64, 0i64);
    let (mut overtime_hours_pending, mut overtime_amount_pending) = (0.0f64, 0i64);
    // Agregat lembur per status JOIN absensi lewat builder.
    let overtime_rows = Select::table("overtimes o")
        .columns(vec![
            col("o.status"),
            raw("COALESCE(SUM(o.hours),0)"),
            raw("COALESCE(SUM(o.amount),0)"),
        ])
        .join("LEFT JOIN attendances a ON a.id=o.attendance_id")
        .where_eq("o.user_id", user_id)
        .where_op("o.date", ">=", start.as_str())
        .where_op("o.date", "<", end.as_str())
        .where_expr("(o.attendance_id IS NULL OR a.approval_status='approved')")
        .group_by("o.status")
        .get(c, |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, f64>(1)?, r.get::<_, i64>(2)?))
        });
    for (status, hours, amount) in overtime_rows {
        match status.as_str() {
            "disetujui" => {
                overtime_hours_approved = hours;
                overtime_amount_approved = amount;
            }
            "pending" => {
                overtime_hours_pending = hours;
                overtime_amount_pending = amount;
            }
            _ => {}
        }
    }
    MonthStats {
        present_days: attendance.0,
        late_days: attendance.1,
        late_minutes: attendance.2,
        work_minutes: attendance.3,
        leave_days,
        overtime_hours_approved,
        overtime_amount_approved,
        overtime_hours_pending,
        overtime_amount_pending,
        break_minutes: attendance.4,
        break_days: attendance.5,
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
    let rates = settings::overtime_rates(&c);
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
        "user": {"id": user_id, "name": user["name"], "position": user["position"],
                 "employee_number": user["employee_number"],
                 "avatar_url": user["avatar_url"], "division": user["division"]},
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
        "overtime_rates": {
            "divisor": rates.divisor,
            "first_multiplier": rates.first_multiplier,
            "next_multiplier": rates.next_multiplier
        },
        "formula": format!("total = gaji_pokok - (menit_telat x gaji_pokok/10560) + lembur_disetujui (amount tersimpan); upah lembur sejam = gaji_pokok/{}; jam pertama {}x, berikutnya {}x",
            rates.divisor, rates.first_multiplier, rates.next_multiplier)
    }))
}

pub async fn monthly_report(request: Request) -> Response {
    let Some(user) = auth(&request) else { return unauthorized() };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let month = month_param(&request);
    let c = db::conn();
    let s = month_stats(&c, user_id, &month);
    let (start, end) = month_range(&month);
    let days = attendances_from(
        &c,
        attendance_select()
            .where_eq("a.user_id", user_id)
            .where_op("a.date", ">=", start.as_str())
            .where_op("a.date", "<", end.as_str())
            .order_by("a.date ASC"),
    );
    let leave_count: i64 = Select::table("leave_requests")
        .where_eq("user_id", user_id)
        .where_op("start_date", ">=", start.as_str())
        .where_op("start_date", "<", end.as_str())
        .count(&c);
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

