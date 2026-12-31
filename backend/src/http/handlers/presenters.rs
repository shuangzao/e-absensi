//! Presenter JSON bersama handler mobile dan admin.
//!
//! Daftar absensi diambil dalam satu query JOIN (kantor + pengguna),
//! bukan satu query per baris.

use serde_json::{Value, json};

use crate::repositories::{Select, col, query};
use crate::services::clock;

pub(crate) fn break_status(start: Option<&str>, end: Option<&str>) -> &'static str {
    match (start, end) {
        (None, _) => "belum_istirahat",
        (Some(_), None) => "sedang_istirahat",
        (Some(_), Some(_)) => "selesai_istirahat",
    }
}

/// Durasi istirahat berjalan (menit) bila sedang istirahat hari ini.
fn break_minutes_live(start: Option<&str>, end: Option<&str>, stored: i64) -> i64 {
    if end.is_some() {
        return stored;
    }
    let Some(start) = start else { return stored };
    let (today, now_minutes, _) = clock::now_wib();
    if start.get(..10) != Some(today.as_str()) {
        return stored;
    }
    let start_minutes = start.get(11..16).and_then(clock::parse_hhmm).unwrap_or(now_minutes);
    let mut diff = now_minutes - start_minutes;
    if diff < 0 {
        diff += 24 * 60;
    }
    diff
}

/// Kolom presenter absensi; satu sumber untuk builder maupun
/// helper kompleks lama di bawah.
const ATTENDANCE_COLUMNS: &[&str] = &[
    "a.id", "a.date", "a.check_in_at", "a.check_out_at", "a.status",
    "a.late_minutes", "a.work_minutes",
    "a.check_in_lat", "a.check_in_lng", "a.check_in_distance_m",
    "a.check_out_lat", "a.check_out_lng", "a.check_out_distance_m",
    "a.selfie_in_hash", "a.selfie_out_hash", "o.name",
    "a.break_start_at", "a.break_end_at", "a.break_minutes",
    "a.face_score", "a.face_verified",
    "a.shift_id", "a.note", "a.outside_reason", "a.outside_kind",
    "a.outside_minutes", "a.is_outside_hours",
    "a.user_id", "u.name", "u.position", "a.approval_status",
    "a.reviewed_by", "a.reviewed_at", "a.review_note", "u.employee_number",
];

/// Repository lokal: query absensi JOIN kantor + pengguna.
/// Pemanggil menyusun filter/urutan lewat builder, bukan SQL mentah.
pub(crate) fn attendance_select() -> Select {
    Select::table("attendances a")
        .columns(ATTENDANCE_COLUMNS.iter().map(|c| col(c)).collect())
        .join("JOIN offices o ON o.id=a.office_id")
        .join("JOIN users u ON u.id=a.user_id")
}

pub(crate) fn attendances_from(c: &rusqlite::Connection, select: Select) -> Vec<Value> {
    select.get(c, attendance_from_row)
}

fn attendance_from_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Value> {
    Ok(json!({
        "id":r.get::<_,i64>(0)?,"date":r.get::<_,String>(1)?,
        "check_in_at":r.get::<_,Option<String>>(2)?,"check_in":r.get::<_,Option<String>>(2)?,
        "check_out_at":r.get::<_,Option<String>>(3)?,"check_out":r.get::<_,Option<String>>(3)?,
        "status":r.get::<_,String>(4)?,"late_minutes":r.get::<_,i64>(5)?,
        "work_minutes":r.get::<_,i64>(6)?,
        "check_in_lat":r.get::<_,Option<f64>>(7)?,"check_in_lng":r.get::<_,Option<f64>>(8)?,
        "check_in_distance_m":r.get::<_,Option<f64>>(9)?,
        "check_out_lat":r.get::<_,Option<f64>>(10)?,"check_out_lng":r.get::<_,Option<f64>>(11)?,
        "check_out_distance_m":r.get::<_,Option<f64>>(12)?,
        "selfie_in_hash":r.get::<_,Option<String>>(13)?,
        "selfie_out_hash":r.get::<_,Option<String>>(14)?,
        "office_name":r.get::<_,String>(15)?,
        "break_start_at":r.get::<_,Option<String>>(16)?,"break_start":r.get::<_,Option<String>>(16)?,
        "break_end_at":r.get::<_,Option<String>>(17)?,"break_end":r.get::<_,Option<String>>(17)?,
        "break_minutes":break_minutes_live(r.get::<_,Option<String>>(16)?.as_deref(),
            r.get::<_,Option<String>>(17)?.as_deref(), r.get::<_,i64>(18)?),
        "on_break":r.get::<_,Option<String>>(16)?.is_some() && r.get::<_,Option<String>>(17)?.is_none(),
        "break_status":break_status(r.get::<_,Option<String>>(16)?.as_deref(),
            r.get::<_,Option<String>>(17)?.as_deref()),
        "face_score":r.get::<_,Option<f64>>(19)?,
        "face_verified":r.get::<_,i64>(20)?==1,
        "shift_id":r.get::<_,Option<i64>>(21)?,
        "note":r.get::<_,Option<String>>(22)?,
        "outside_reason":r.get::<_,Option<String>>(23)?,
        "outside_kind":r.get::<_,Option<String>>(24)?,
        "outside_minutes":r.get::<_,i64>(25)?,
        "is_outside_hours":r.get::<_,i64>(26)?==1,
        "user_id":r.get::<_,i64>(27)?,
        "employee_name":r.get::<_,String>(28)?,
        "position":r.get::<_,String>(29)?,
        // Absen luar jam: pending sampai atasan/admin memutuskan;
        // absen normal langsung approved (final).
        "approval_status":r.get::<_,String>(30)?,
        "reviewed_by":r.get::<_,Option<i64>>(31)?,
        "reviewed_at":r.get::<_,Option<String>>(32)?,
        "review_note":r.get::<_,Option<String>>(33)?,
        "employee_number":r.get::<_,Option<String>>(34)?
    }))
}

pub(crate) fn attendance_json(c: &rusqlite::Connection, id: i64) -> Value {
    attendance_select()
        .where_eq("a.id", id)
        .first(c, attendance_from_row)
        .unwrap_or_else(|_| json!(null))
}

/// Daftar absensi satu query untuk pemanggil lama (admin/approvals)
/// yang masih menyusun `where_order` internal tetap (bukan masukan
/// pengguna) dengan placeholder ?1... Pemanggil di modul handler
/// memakai `attendance_select` + `attendances_from` (builder).
pub(crate) fn attendances_json(
    c: &rusqlite::Connection,
    where_order: &str,
    params: &[&dyn rusqlite::ToSql],
) -> Vec<Value> {
    // Kompleks: JOIN kantor+pengguna dengan potongan WHERE/ORDER
    // dinamis dari pemanggil lama; builder tidak bisa menerima
    // potongan dinamis, jadi lewat complex_get di helper ini saja.
    let sql = format!(
        "SELECT {} FROM attendances a \
         JOIN offices o ON o.id=a.office_id \
         JOIN users u ON u.id=a.user_id {where_order}",
        ATTENDANCE_COLUMNS.join(",")
    );
    query::complex_get(c, &sql, params, attendance_from_row)
}
