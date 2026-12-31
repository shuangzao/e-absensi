//! Handler payroll dan laporan bulanan. Statistik dari
//! repository stats (aggregate builder/ORM bawaan).

use laravel::db::col;
use laravel::prelude::*;
use serde_json::json;

use super::common::*;
use crate::infrastructure::settings;
use crate::repositories::{attendances, stats};
use crate::services::db;

pub async fn payroll(request: Request) -> Response {
    let Some(user) = auth(&request).await else { return unauthorized() };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let month = month_param(&request);
    let (start, end) = month_range(&month);
    let s = stats::month_stats(user_id, &start, &end).await;
    let base_salary = user["base_salary"].as_i64().unwrap_or_else(db::default_base_salary);
    // Potongan telat: per menit = gaji pokok / (22 hari x 8 jam x 60 menit).
    let per_minute = base_salary as f64 / (22.0 * 8.0 * 60.0);
    let late_deduction = (per_minute * s.late_minutes as f64).round() as i64;
    let rates = settings::overtime_rates().await;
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
    let Some(user) = auth(&request).await else { return unauthorized() };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let month = month_param(&request);
    let (start, end) = month_range(&month);
    let s = stats::month_stats(user_id, &start, &end).await;
    let days = attendances::attendances_from(
        attendances::attendance_query()
            .filter(
                col("a.user_id").eq(user_id)
                    & col("a.date").ge(start.as_str())
                    & col("a.date").lt(end.as_str()),
            )
            .order_by(col("a.date").asc()),
    )
    .await;
    let leave_count = stats::leave_count_in_month(user_id, &start, &end).await;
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
