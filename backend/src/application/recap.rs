//! Rekap bulanan otomatis per pengguna: hari kerja Senin-Jumat
//! minus hari libur, hadir, telat, izin disetujui, alpa, lembur
//! (jam + rupiah dari amount tersimpan), dan istirahat.
//!
//! Hanya absensi final (approval_status='approved') yang dihitung:
//! absen luar jam yang pending belum final, yang ditolak tidak
//! dihitung. Lembur yang menempel pada absensi non-final juga
//! tidak dihitung.
//!
//! Alpa dihitung hanya dari hari kerja yang sudah lewat (<= hari
//! ini WIB) dikurangi hadir pada hari kerja itu dan izin
//! disetujui pada hari kerja itu, supaya hari kerja yang belum
//! tiba tidak dihitung alpa. Untuk bulan lampau seluruh hari
//! kerja dihitung.
//!
//! Rekap semua pengguna (admin) memakai query gabungan per tabel
//! dari repository, bukan query per pengguna.

use std::collections::{HashMap, HashSet};

use serde_json::{Value, json};

use crate::domain::calendar;
use crate::repositories::{holidays, recap as repo};
use crate::services::clock;

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

pub async fn holiday_dates(month: &str) -> Vec<(String, String)> {
    holidays::holiday_dates(month).await
}

pub async fn is_holiday(date: &str) -> Option<String> {
    holidays::is_holiday(date).await
}

struct MonthContext {
    holidays: Vec<(String, String)>,
    workdays: Vec<String>,
    elapsed: Vec<String>,
}

async fn month_context(month: &str) -> MonthContext {
    let (today, _, _) = clock::now_wib();
    let holidays = holiday_dates(month).await;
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

fn apply_attendance(data: &mut UserData, row: &repo::AttendanceRow) {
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

pub async fn recap(user_id: i64, month: &str) -> Value {
    let ctx = month_context(month).await;
    let (start, end) = clock::month_range(month);
    let mut data = UserData::default();

    for row in repo::attendance_rows(&start, &end, Some(user_id)).await {
        apply_attendance(&mut data, &row);
    }

    data.leave_ranges = repo::approved_leave_ranges(&start, &end, Some(user_id))
        .await
        .into_iter()
        .map(|(_, s, e)| (s, e))
        .collect();

    for (_, status, hours, amount) in
        repo::overtime_sums(&start, &end, Some(user_id)).await
    {
        data.overtime_hours.insert(status.clone(), hours);
        data.overtime_amount.insert(status, amount);
    }

    build_recap(user_id, month, &ctx, &data)
}

/// Rekap semua pengguna untuk admin: satu query per tabel
/// (absensi, izin, lembur) lalu digabung di memori per pengguna.
/// `users` adalah JSON pengguna dari presenter batch (satu query).
pub async fn recap_all(month: &str, users: &[Value]) -> Vec<Value> {
    let ctx = month_context(month).await;
    let (start, end) = clock::month_range(month);
    let mut by_user: HashMap<i64, UserData> = HashMap::new();

    for row in repo::attendance_rows(&start, &end, None).await {
        apply_attendance(by_user.entry(row.0).or_default(), &row);
    }

    for (user_id, s, e) in repo::approved_leave_ranges(&start, &end, None).await {
        by_user.entry(user_id).or_default().leave_ranges.push((s, e));
    }

    for (user_id, status, hours, amount) in
        repo::overtime_sums(&start, &end, None).await
    {
        let data = by_user.entry(user_id).or_default();
        data.overtime_hours.insert(status.clone(), hours);
        data.overtime_amount.insert(status, amount);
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
