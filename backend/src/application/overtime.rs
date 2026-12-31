//! Use-case lembur: simpan pengajuan beserta snapshot breakdown
//! tarif (gaji, pembagi, pengali saat pengajuan dibuat) supaya
//! perubahan settings sesudahnya tidak mengubah upah yang sudah
//! diajukan. Akses database lewat repository.

use crate::domain::payroll::{OvertimeBreakdown, overtime_breakdown};
use crate::infrastructure::settings;
use crate::repositories::{leave_overtime, users};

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

pub async fn breakdown_for(base_salary: i64, hours: f64) -> OvertimeBreakdown {
    overtime_breakdown(base_salary, hours, settings::overtime_rates().await)
}

/// Sisipkan lembur pending. Mengembalikan id, atau None bila gagal
/// (mis. lembur luar jam untuk absensi yang sama sudah ada —
/// indeks unik parsial menjaganya agar tidak dobel).
pub async fn insert_overtime(item: &NewOvertime<'_>) -> Option<i64> {
    let base_salary = users::base_salary_of(item.user_id)
        .await
        .unwrap_or_else(crate::services::db::default_base_salary);
    let hours = (item.minutes as f64 / 60.0 * 100.0).round() / 100.0;
    let b = breakdown_for(base_salary, hours).await;
    leave_overtime::insert_overtime(&leave_overtime::NewOvertimeRow {
        user_id: item.user_id,
        date: item.date,
        start_time: item.start_time,
        end_time: item.end_time,
        hours: b.hours,
        reason: item.reason,
        amount: b.amount,
        source: item.source,
        attendance_id: item.attendance_id,
        minutes: item.minutes,
        evidence_selfie_path: item.evidence_selfie_path,
        evidence_selfie_hash: item.evidence_selfie_hash,
        evidence_lat: item.evidence_lat,
        evidence_lng: item.evidence_lng,
        base_salary_snapshot: b.base_salary,
        rate_divisor: b.rates.divisor,
        first_multiplier: b.rates.first_multiplier,
        next_multiplier: b.rates.next_multiplier,
        hourly_rate: b.hourly_rate,
        first_hours: b.first_hours,
        next_hours: b.next_hours,
        first_amount: b.first_amount,
        next_amount: b.next_amount,
        attachment_name: item.attachment_name,
        attachment_path: item.attachment_path,
        attachment_mime: item.attachment_mime,
    })
    .await
}

/// "HH:MM" dari menit absolut (boleh melewati tengah malam).
pub fn hhmm(abs_minutes: i64) -> String {
    let m = abs_minutes.rem_euclid(24 * 60);
    format!("{:02}:{:02}", m / 60, m % 60)
}
