//! Handler payroll dan laporan bulanan. Statistik dari
//! repository stats (aggregate builder/ORM bawaan).

use laravel::db::col;
use laravel::prelude::*;
use serde_json::json;

use super::common::*;
use crate::repositories::{attendances, stats};

/// GET /api/payroll — ringkasan kehadiran/lembur TANPA nominal.
/// Estimasi gaji lama membocorkan gaji pokok + potongan + total
/// tanpa gerbang wajah+PIN; nominal hanya slip gaji unlock.
pub async fn payroll(request: Request) -> Response {
    let Some(user) = auth(&request).await else {
        return unauthorized();
    };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let month = month_param(&request);
    let (start, end) = month_range(&month);
    let s = stats::month_stats(user_id, &start, &end).await;
    resp(
        200,
        json!({
            "month": month, "period": month,
            "locked": true,
            "message": "Nominal gaji terkunci. Buka slip gaji dengan PIN + verifikasi wajah.",
            "payroll": {
                "period": month, "status": "locked", "locked": true, "pay_date": null
            },
            "user": {"id": user_id, "name": user["name"], "position": user["position"],
                     "employee_number": user["employee_number"],
                     "avatar_url": user["avatar_url"], "division": user["division"]},
            "present_days": s.present_days,
            "late_days": s.late_days,
            "late_minutes": s.late_minutes,
            "overtime_hours_approved": s.overtime_hours_approved,
            "overtime_hours_pending": s.overtime_hours_pending,
        }),
    )
}

pub async fn monthly_report(request: Request) -> Response {
    let Some(user) = auth(&request).await else {
        return unauthorized();
    };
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
    resp(
        200,
        json!({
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
        }),
    )
}
