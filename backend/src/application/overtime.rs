//! Use-case lembur: simpan pengajuan beserta snapshot breakdown tarif
//! (gaji, pembagi, pengali saat pengajuan dibuat) supaya perubahan
//! settings sesudahnya tidak mengubah upah yang sudah diajukan.

use rusqlite::Connection;

use crate::repositories::{Insert, Select, col, now};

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
    let base_salary: i64 = Select::table("users")
        .columns(vec![col("base_salary")])
        .where_eq("id", item.user_id)
        .first(c, |r| r.get(0))
        .unwrap_or_else(|_| crate::services::db::default_base_salary());
    let hours = (item.minutes as f64 / 60.0 * 100.0).round() / 100.0;
    let b = breakdown_for(c, base_salary, hours);
    Insert::into("overtimes")
        .value("user_id", item.user_id)
        .value("date", item.date)
        .value("start_time", item.start_time)
        .value("end_time", item.end_time)
        .value("hours", b.hours)
        .value("reason", item.reason)
        .value("status", "pending")
        .value("amount", b.amount)
        .value("source", item.source)
        .value("attendance_id", item.attendance_id)
        .value("minutes", item.minutes)
        .value("evidence_selfie_path", item.evidence_selfie_path)
        .value("evidence_selfie_hash", item.evidence_selfie_hash)
        .value("evidence_lat", item.evidence_lat)
        .value("evidence_lng", item.evidence_lng)
        .value("base_salary_snapshot", b.base_salary)
        .value("rate_divisor", b.rates.divisor)
        .value("first_multiplier", b.rates.first_multiplier)
        .value("next_multiplier", b.rates.next_multiplier)
        .value("hourly_rate", b.hourly_rate)
        .value("first_hours", b.first_hours)
        .value("next_hours", b.next_hours)
        .value("first_amount", b.first_amount)
        .value("next_amount", b.next_amount)
        .value("attachment_name", item.attachment_name)
        .value("attachment_path", item.attachment_path)
        .value("attachment_mime", item.attachment_mime)
        .expr("created_at", now())
        .expr("updated_at", now())
        .execute(c)
    .ok()
    .map(|_| c.last_insert_rowid())
}

/// "HH:MM" dari menit absolut (boleh melewati tengah malam).
pub fn hhmm(abs_minutes: i64) -> String {
    let m = abs_minutes.rem_euclid(24 * 60);
    format!("{:02}:{:02}", m / 60, m % 60)
}
