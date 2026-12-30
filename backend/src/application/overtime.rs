//! Use-case lembur: simpan pengajuan beserta snapshot breakdown tarif
//! (gaji, pembagi, pengali saat pengajuan dibuat) supaya perubahan
//! settings sesudahnya tidak mengubah upah yang sudah diajukan.

use rusqlite::{Connection, params};

use crate::domain::payroll::{OvertimeBreakdown, overtime_breakdown};
use crate::infrastructure::settings;

pub struct NewOvertime<'a> {
    pub user_id: i64,
    pub date: &'a str,
    pub start_time: &'a str,
    pub end_time: &'a str,
    pub minutes: i64,
    pub reason: &'a str,
    pub source: &'a str,
    pub attendance_id: Option<i64>,
    pub evidence_selfie_path: Option<&'a str>,
    pub evidence_selfie_hash: Option<&'a str>,
    pub evidence_lat: Option<f64>,
    pub evidence_lng: Option<f64>,
    pub attachment_name: Option<&'a str>,
    pub attachment_path: Option<&'a str>,
    pub attachment_mime: Option<&'a str>,
}

pub fn breakdown_for(c: &Connection, base_salary: i64, hours: f64) -> OvertimeBreakdown {
    overtime_breakdown(base_salary, hours, settings::overtime_rates(c))
}

/// Sisipkan lembur pending. Mengembalikan id, atau None bila gagal
/// (mis. lembur luar jam untuk absensi yang sama sudah ada — indeks
/// unik parsial menjaganya agar tidak dobel).
pub fn insert_overtime(c: &Connection, item: &NewOvertime<'_>) -> Option<i64> {
    let base_salary: i64 = c
        .query_row("SELECT base_salary FROM users WHERE id=?1", params![item.user_id], |r| {
            r.get(0)
        })
        .unwrap_or_else(|_| crate::services::db::default_base_salary());
    let hours = (item.minutes as f64 / 60.0 * 100.0).round() / 100.0;
    let b = breakdown_for(c, base_salary, hours);
    c.execute(
        "INSERT INTO overtimes(user_id,date,start_time,end_time,hours,reason,status,amount,
           source,attendance_id,minutes,evidence_selfie_path,evidence_selfie_hash,
           evidence_lat,evidence_lng,base_salary_snapshot,rate_divisor,first_multiplier,
           next_multiplier,hourly_rate,first_hours,next_hours,first_amount,next_amount,
           attachment_name,attachment_path,attachment_mime,created_at,updated_at)
         VALUES(?1,?2,?3,?4,?5,?6,'pending',?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,
           ?18,?19,?20,?21,?22,?23,?24,?25,?26,datetime('now'),datetime('now'))",
        params![
            item.user_id, item.date, item.start_time, item.end_time, b.hours, item.reason,
            b.amount, item.source, item.attendance_id, item.minutes,
            item.evidence_selfie_path, item.evidence_selfie_hash, item.evidence_lat,
            item.evidence_lng, b.base_salary, b.rates.divisor, b.rates.first_multiplier,
            b.rates.next_multiplier, b.hourly_rate, b.first_hours, b.next_hours,
            b.first_amount, b.next_amount,
            item.attachment_name, item.attachment_path, item.attachment_mime
        ],
    )
    .ok()
    .map(|_| c.last_insert_rowid())
}

/// "HH:MM" dari menit absolut (boleh melewati tengah malam).
pub fn hhmm(abs_minutes: i64) -> String {
    let m = abs_minutes.rem_euclid(24 * 60);
    format!("{:02}:{:02}", m / 60, m % 60)
}
