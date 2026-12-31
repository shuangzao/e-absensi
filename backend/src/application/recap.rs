//! Rekap bulanan otomatis per pengguna: hari kerja Senin-Jumat minus
//! hari libur, hadir, telat, izin disetujui, alpa, lembur (jam +
//! rupiah dari amount tersimpan), dan istirahat.
//!
//! Hanya absensi final (approval_status='approved') yang dihitung:
//! absen luar jam yang pending belum final, yang ditolak tidak
//! dihitung. Lembur yang menempel pada absensi non-final juga
//! tidak dihitung.
//!
//! Alpa dihitung hanya dari hari kerja yang sudah lewat (<= hari ini
//! WIB) dikurangi hadir pada hari kerja itu dan izin disetujui pada
//! hari kerja itu, supaya hari kerja yang belum tiba tidak dihitung
//! alpa. Untuk bulan lampau seluruh hari kerja dihitung.
//!
//! Rekap semua pengguna (admin) memakai query gabungan per tabel,
//! bukan query per pengguna.

use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, params};
use serde_json::{Value, json};

use crate::domain::calendar;
use crate::services::clock;

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

pub fn holiday_dates(c: &Connection, month: &str) -> Vec<(String, String)> {
    let (start, end) = clock::month_range(month);
    let mut out = Vec::new();
    if let Ok(mut stmt) =
        c.prepare_cached("SELECT date,name FROM holidays WHERE date>=?1 AND date<?2 ORDER BY date")
    {
        if let Ok(rows) = stmt.query_map(params![start, end], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        }) {
            out = rows.filter_map(|r| r.ok()).collect();
        }
    }
    out
}

pub fn is_holiday(c: &Connection, date: &str) -> Option<String> {
    c.query_row("SELECT name FROM holidays WHERE date=?1", params![date], |r| {
        r.get::<_, String>(0)
    })
    .ok()
}

struct MonthContext {
    holidays: Vec<(String, String)>,
    workdays: Vec<String>,
    elapsed: Vec<String>,
}

fn month_context(c: &Connection, month: &str) -> MonthContext {
    let (today, _, _) = clock::now_wib();
    let holidays = holiday_dates(c, month);
    let holiday_set: HashSet<&str> = holidays.iter().map(|(d, _)| d.as_str()).collect();
    let workdays: Vec<String> = calendar::month_dates(month)
        .into_iter()
        .filter(|d| calendar::is_workday(d) && !holiday_set.contains(d.as_str()))
        .collect();
    let elapsed = workdays.iter().filter(|d| d.as_str() <= today.as_str()).cloned().collect();
    MonthContext { holidays, workdays, elapsed }
}

#[derive(Default)]
struct UserData {
    present_dates: HashSet<String>,
    late_days: i64,
    late_minutes: i64,
    work_minutes: i64,
    break_minutes: i64,
    break_days: i64,
    leave_ranges: Vec<(String, String)>,
    overtime_hours: HashMap<String, f64>,
    overtime_amount: HashMap<String, i64>,
}

fn build_recap(user_id: i64, month: &str, ctx: &MonthContext, data: &UserData) -> Value {
    let workday_set: HashSet<&str> = ctx.workdays.iter().map(|d| d.as_str()).collect();

    let mut leave_workdays: HashSet<String> = HashSet::new();
    for (start, end) in &data.leave_ranges {
        // Rentang dibatasi 366 hari agar data rusak tidak menggantung.
        let mut cursor = start.clone();
        for _ in 0..366 {
            if cursor > *end {
                break;
            }
            if workday_set.contains(cursor.as_str()) {
                leave_workdays.insert(cursor.clone());
            }
            match calendar::add_days(&cursor, 1) {
                Some(next) => cursor = next,
                None => break,
            }
        }
    }

    let present_work_days = data.present_dates.iter().filter(|d| workday_set.contains(d.as_str())).count() as i64;
    let present_elapsed = ctx.elapsed.iter().filter(|d| data.present_dates.contains(d.as_str())).count() as i64;
    let leave_elapsed = ctx.elapsed.iter().filter(|d| leave_workdays.contains(d.as_str())).count() as i64;
    let absent_days = (ctx.elapsed.len() as i64 - present_elapsed - leave_elapsed).max(0);

    let overtime_hours = round2(data.overtime_hours.get("disetujui").copied().unwrap_or(0.0));
    let overtime_amount = data.overtime_amount.get("disetujui").copied().unwrap_or(0);
    let overtime_hours_pending = round2(data.overtime_hours.get("pending").copied().unwrap_or(0.0));
    let overtime_amount_pending = data.overtime_amount.get("pending").copied().unwrap_or(0);

    json!({
        "user_id": user_id,
        "month": month,
        "work_days": ctx.workdays.len() as i64,
        "elapsed_work_days": ctx.elapsed.len() as i64,
        "holidays": ctx.holidays.iter().map(|(d, n)| json!({"date": d, "name": n})).collect::<Vec<_>>(),
        "holiday_days": ctx.holidays.len() as i64,
        "present_days": data.present_dates.len() as i64,
        "present": data.present_dates.len() as i64,
        "present_work_days": present_work_days,
        "late_days": data.late_days,
        "late": data.late_days,
        "late_minutes": data.late_minutes,
        "leave_approved_days": leave_workdays.len() as i64,
        "leave_approved": leave_workdays.len() as i64,
        "leave_requests_approved": data.leave_ranges.len() as i64,
        "absent_days": absent_days,
        "alpa": absent_days,
        "alpa_days": absent_days,
        "work_minutes": data.work_minutes,
        "work_hours": round2(data.work_minutes as f64 / 60.0),
        "total_work_hours": round2(data.work_minutes as f64 / 60.0),
        "overtime_hours": overtime_hours,
        "overtime_hours_approved": overtime_hours,
        "overtime_amount": overtime_amount,
        "overtime_pay": overtime_amount,
        "overtime_pay_approved": overtime_amount,
        "overtime_hours_pending": overtime_hours_pending,
        "overtime_amount_pending": overtime_amount_pending,
        "break_minutes": data.break_minutes,
        "total_break_minutes": data.break_minutes,
        "break_days": data.break_days,
        "avg_break_minutes": if data.break_days > 0 {
            (data.break_minutes as f64 / data.break_days as f64 * 10.0).round() / 10.0
        } else { 0.0 },
    })
}

type AttendanceRow = (i64, String, String, i64, i64, i64, Option<String>);

fn apply_attendance(data: &mut UserData, row: &AttendanceRow) {
    data.present_dates.insert(row.1.clone());
    if row.2 == "telat" {
        data.late_days += 1;
    }
    data.late_minutes += row.3;
    data.work_minutes += row.4;
    data.break_minutes += row.5;
    if row.6.is_some() {
        data.break_days += 1;
    }
}

const ATTENDANCE_AGG_SELECT: &str = "SELECT user_id,date,status,late_minutes,work_minutes,
        break_minutes,break_end_at
     FROM attendances
     WHERE date>=?1 AND date<?2 AND check_in_at IS NOT NULL
       AND approval_status='approved'";

const OVERTIME_SUM_SELECT: &str = "SELECT o.user_id,o.status,
        COALESCE(SUM(o.hours),0),COALESCE(SUM(o.amount),0)
     FROM overtimes o
     LEFT JOIN attendances a ON a.id=o.attendance_id
     WHERE o.date>=?1 AND o.date<?2
       AND (o.attendance_id IS NULL OR a.approval_status='approved')";

pub fn recap(c: &Connection, user_id: i64, month: &str) -> Value {
    let ctx = month_context(c, month);
    let (start, end) = clock::month_range(month);
    let mut data = UserData::default();

    if let Ok(mut stmt) = c.prepare_cached(&format!("{ATTENDANCE_AGG_SELECT} AND user_id=?3")) {
        if let Ok(rows) = stmt.query_map(params![start, end, user_id], |r| {
            Ok((
                r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?, r.get::<_, i64>(4)?, r.get::<_, i64>(5)?,
                r.get::<_, Option<String>>(6)?,
            ))
        }) {
            for row in rows.filter_map(|r| r.ok()) {
                apply_attendance(&mut data, &row);
            }
        }
    }

    if let Ok(mut stmt) = c.prepare_cached(
        "SELECT start_date,end_date FROM leave_requests
         WHERE user_id=?1 AND status='disetujui' AND start_date<?3 AND end_date>=?2",
    ) {
        if let Ok(rows) = stmt.query_map(params![user_id, start, end], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        }) {
            data.leave_ranges = rows.filter_map(|r| r.ok()).collect();
        }
    }

    if let Ok(mut stmt) = c.prepare_cached(&format!("{OVERTIME_SUM_SELECT} AND o.user_id=?3 GROUP BY o.status")) {
        if let Ok(rows) = stmt.query_map(params![start, end, user_id], |r| {
            Ok((
                r.get::<_, i64>(0)?, r.get::<_, String>(1)?,
                r.get::<_, f64>(2)?, r.get::<_, i64>(3)?,
            ))
        }) {
            for (_, status, hours, amount) in rows.filter_map(|r| r.ok()) {
                data.overtime_hours.insert(status.clone(), hours);
                data.overtime_amount.insert(status, amount);
            }
        }
    }

    build_recap(user_id, month, &ctx, &data)
}

/// Rekap semua pengguna untuk admin: satu query per tabel
/// (absensi, izin, lembur) lalu digabung di memori per pengguna.
/// `users` adalah JSON pengguna dari presenter batch (satu query).
pub fn recap_all(c: &Connection, month: &str, users: &[Value]) -> Vec<Value> {
    let ctx = month_context(c, month);
    let (start, end) = clock::month_range(month);
    let mut by_user: HashMap<i64, UserData> = HashMap::new();

    if let Ok(mut stmt) = c.prepare_cached(ATTENDANCE_AGG_SELECT) {
        if let Ok(rows) = stmt.query_map(params![start, end], |r| {
            Ok((
                r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?, r.get::<_, i64>(4)?, r.get::<_, i64>(5)?,
                r.get::<_, Option<String>>(6)?,
            ))
        }) {
            for row in rows.filter_map(|r| r.ok()) {
                apply_attendance(by_user.entry(row.0).or_default(), &row);
            }
        }
    }

    if let Ok(mut stmt) = c.prepare_cached(
        "SELECT user_id,start_date,end_date FROM leave_requests
         WHERE status='disetujui' AND start_date<?2 AND end_date>=?1",
    ) {
        if let Ok(rows) = stmt.query_map(params![start, end], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?))
        }) {
            for (user_id, s, e) in rows.filter_map(|r| r.ok()) {
                by_user.entry(user_id).or_default().leave_ranges.push((s, e));
            }
        }
    }

    if let Ok(mut stmt) = c.prepare_cached(&format!("{OVERTIME_SUM_SELECT} GROUP BY o.user_id,o.status")) {
        if let Ok(rows) = stmt.query_map(params![start, end], |r| {
            Ok((
                r.get::<_, i64>(0)?, r.get::<_, String>(1)?,
                r.get::<_, f64>(2)?, r.get::<_, i64>(3)?,
            ))
        }) {
            for (user_id, status, hours, amount) in rows.filter_map(|r| r.ok()) {
                let data = by_user.entry(user_id).or_default();
                data.overtime_hours.insert(status.clone(), hours);
                data.overtime_amount.insert(status, amount);
            }
        }
    }

    let empty = UserData::default();
    users
        .iter()
        .map(|user| {
            let user_id = user["id"].as_i64().unwrap_or_default();
            let mut row = build_recap(
                user_id,
                month,
                &ctx,
                by_user.get(&user_id).unwrap_or(&empty),
            );
            row["name"] = user["name"].clone();
            row["position"] = user["position"].clone();
            row["role"] = user["role"].clone();
            row["supervisor"] = user["supervisor"].clone();
            row["supervisor_id"] = user["supervisor_id"].clone();
            row["employee_number"] = user["employee_number"].clone();
            row["division"] = user["division"].clone();
            row["avatar_url"] = user["avatar_url"].clone();
            row
        })
        .collect()
}
