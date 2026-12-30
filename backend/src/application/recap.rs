//! Rekap bulanan otomatis per pengguna: hari kerja Senin-Jumat minus
//! hari libur, hadir, telat, izin disetujui, alpa, lembur (jam +
//! rupiah dari amount tersimpan), dan istirahat.
//!
//! Alpa dihitung hanya dari hari kerja yang sudah lewat (<= hari ini
//! WIB) dikurangi hadir pada hari kerja itu dan izin disetujui pada
//! hari kerja itu, supaya hari kerja yang belum tiba tidak dihitung
//! alpa. Untuk bulan lampau seluruh hari kerja dihitung.

use std::collections::HashSet;

use rusqlite::{Connection, params};
use serde_json::{Value, json};

use crate::domain::calendar;
use crate::services::clock;

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

pub fn holiday_dates(c: &Connection, month: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    if let Ok(mut stmt) =
        c.prepare("SELECT date,name FROM holidays WHERE substr(date,1,7)=?1 ORDER BY date")
    {
        if let Ok(rows) = stmt.query_map(params![month], |r| {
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

pub fn recap(c: &Connection, user_id: i64, month: &str) -> Value {
    let (today, _, _) = clock::now_wib();
    let holidays = holiday_dates(c, month);
    let holiday_set: HashSet<&str> = holidays.iter().map(|(d, _)| d.as_str()).collect();
    let workdays: Vec<String> = calendar::month_dates(month)
        .into_iter()
        .filter(|d| calendar::is_workday(d) && !holiday_set.contains(d.as_str()))
        .collect();
    let workday_set: HashSet<&str> = workdays.iter().map(|d| d.as_str()).collect();
    let elapsed: Vec<&String> = workdays.iter().filter(|d| d.as_str() <= today.as_str()).collect();

    // Kehadiran bulan ini.
    let mut present_dates: HashSet<String> = HashSet::new();
    let (mut late_days, mut late_minutes, mut work_minutes) = (0i64, 0i64, 0i64);
    let (mut break_minutes, mut break_days) = (0i64, 0i64);
    if let Ok(mut stmt) = c.prepare(
        "SELECT date,status,late_minutes,work_minutes,break_minutes,break_end_at
         FROM attendances WHERE user_id=?1 AND substr(date,1,7)=?2 AND check_in_at IS NOT NULL",
    ) {
        if let Ok(rows) = stmt.query_map(params![user_id, month], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, i64>(4)?,
                r.get::<_, Option<String>>(5)?,
            ))
        }) {
            for row in rows.filter_map(|r| r.ok()) {
                present_dates.insert(row.0);
                if row.1 == "telat" {
                    late_days += 1;
                }
                late_minutes += row.2;
                work_minutes += row.3;
                break_minutes += row.4;
                if row.5.is_some() {
                    break_days += 1;
                }
            }
        }
    }

    // Izin disetujui yang tumpang tindih bulan ini: hari-hari di bulan
    // ini yang merupakan hari kerja.
    let mut leave_workdays: HashSet<String> = HashSet::new();
    let mut leave_requests_approved = 0i64;
    if let Ok(mut stmt) = c.prepare(
        "SELECT start_date,end_date FROM leave_requests
         WHERE user_id=?1 AND status='disetujui' AND start_date<=?2 AND end_date>=?3",
    ) {
        let month_end = format!("{month}-31");
        let month_start = format!("{month}-01");
        if let Ok(rows) = stmt.query_map(params![user_id, month_end, month_start], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        }) {
            for (start, end) in rows.filter_map(|r| r.ok()) {
                leave_requests_approved += 1;
                // Rentang dibatasi 366 hari agar data rusak tidak menggantung.
                let mut cursor = start.clone();
                for _ in 0..366 {
                    if cursor > end {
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
        }
    }

    let present_work_days = present_dates.iter().filter(|d| workday_set.contains(d.as_str())).count() as i64;
    let present_elapsed = elapsed.iter().filter(|d| present_dates.contains(d.as_str())).count() as i64;
    let leave_elapsed = elapsed.iter().filter(|d| leave_workdays.contains(d.as_str())).count() as i64;
    let absent_days = (elapsed.len() as i64 - present_elapsed - leave_elapsed).max(0);

    let sum_f = |status: &str| -> f64 {
        c.query_row(
            "SELECT COALESCE(SUM(hours),0) FROM overtimes
             WHERE user_id=?1 AND substr(date,1,7)=?2 AND status=?3",
            params![user_id, month, status],
            |r| r.get(0),
        )
        .unwrap_or(0.0)
    };
    let sum_i = |status: &str| -> i64 {
        c.query_row(
            "SELECT COALESCE(SUM(amount),0) FROM overtimes
             WHERE user_id=?1 AND substr(date,1,7)=?2 AND status=?3",
            params![user_id, month, status],
            |r| r.get(0),
        )
        .unwrap_or(0)
    };
    let overtime_hours = round2(sum_f("disetujui"));
    let overtime_amount = sum_i("disetujui");
    let overtime_hours_pending = round2(sum_f("pending"));
    let overtime_amount_pending = sum_i("pending");

    json!({
        "user_id": user_id,
        "month": month,
        "work_days": workdays.len() as i64,
        "elapsed_work_days": elapsed.len() as i64,
        "holidays": holidays.iter().map(|(d, n)| json!({"date": d, "name": n})).collect::<Vec<_>>(),
        "holiday_days": holidays.len() as i64,
        "present_days": present_dates.len() as i64,
        "present": present_dates.len() as i64,
        "present_work_days": present_work_days,
        "late_days": late_days,
        "late": late_days,
        "late_minutes": late_minutes,
        "leave_approved_days": leave_workdays.len() as i64,
        "leave_approved": leave_workdays.len() as i64,
        "leave_requests_approved": leave_requests_approved,
        "absent_days": absent_days,
        "alpa": absent_days,
        "alpa_days": absent_days,
        "work_minutes": work_minutes,
        "work_hours": round2(work_minutes as f64 / 60.0),
        "total_work_hours": round2(work_minutes as f64 / 60.0),
        "overtime_hours": overtime_hours,
        "overtime_hours_approved": overtime_hours,
        "overtime_amount": overtime_amount,
        "overtime_pay": overtime_amount,
        "overtime_pay_approved": overtime_amount,
        "overtime_hours_pending": overtime_hours_pending,
        "overtime_amount_pending": overtime_amount_pending,
        "break_minutes": break_minutes,
        "total_break_minutes": break_minutes,
        "break_days": break_days,
        "avg_break_minutes": if break_days > 0 {
            (break_minutes as f64 / break_days as f64 * 10.0).round() / 10.0
        } else { 0.0 },
    })
}
