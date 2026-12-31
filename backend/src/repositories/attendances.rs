//! Repository absensi: presenter JSON (satu query JOIN kantor +
//! pengguna), baris absensi harian, tulis masuk/pulang/istirahat,
//! cek anti-replay selfie/template, lokasi terakhir anti-teleport,
//! dan jejak sinkronisasi offline.

use laravel::db::{self, col, values};
use serde_json::{Value, json};

use super::now_string;
use crate::models::{Attendance, AttendanceSyncEvent};
use crate::services::clock;

// ---------- Presenter JSON ----------

#[derive(db::FromRow)]
struct AttendanceRow {
    id: i64,
    date: String,
    check_in_at: Option<String>,
    check_out_at: Option<String>,
    status: String,
    late_minutes: i64,
    work_minutes: i64,
    check_in_lat: Option<f64>,
    check_in_lng: Option<f64>,
    check_in_distance_m: Option<f64>,
    check_out_lat: Option<f64>,
    check_out_lng: Option<f64>,
    check_out_distance_m: Option<f64>,
    selfie_in_hash: Option<String>,
    selfie_out_hash: Option<String>,
    office_name: String,
    break_start_at: Option<String>,
    break_end_at: Option<String>,
    break_minutes: i64,
    face_score: Option<f64>,
    face_verified: i64,
    shift_id: Option<i64>,
    note: Option<String>,
    outside_reason: Option<String>,
    outside_kind: Option<String>,
    outside_minutes: i64,
    is_outside_hours: i64,
    user_id: i64,
    employee_name: String,
    position: String,
    approval_status: String,
    reviewed_by: Option<i64>,
    reviewed_at: Option<String>,
    review_note: Option<String>,
    employee_number: Option<String>,
    work_mode: String,
    wfh_request_id: Option<i64>,
}

fn break_status(start: Option<&str>, end: Option<&str>) -> &'static str {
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
    let start_minutes = start
        .get(11..16)
        .and_then(clock::parse_hhmm)
        .unwrap_or(now_minutes);
    let mut diff = now_minutes - start_minutes;
    if diff < 0 {
        diff += 24 * 60;
    }
    diff
}

impl AttendanceRow {
    fn into_json(self) -> Value {
        let work_mode = self.work_mode.clone();
        let wfh_request_id = self.wfh_request_id;
        let mut item = json!({
            "id": self.id, "date": self.date,
            "check_in_at": self.check_in_at, "check_in": self.check_in_at,
            "check_out_at": self.check_out_at, "check_out": self.check_out_at,
            "status": self.status, "late_minutes": self.late_minutes,
            "work_minutes": self.work_minutes,
            "check_in_lat": self.check_in_lat, "check_in_lng": self.check_in_lng,
            "check_in_distance_m": self.check_in_distance_m,
            "check_out_lat": self.check_out_lat, "check_out_lng": self.check_out_lng,
            "check_out_distance_m": self.check_out_distance_m,
            "selfie_in_hash": self.selfie_in_hash,
            "selfie_out_hash": self.selfie_out_hash,
            "office_name": self.office_name,
            "break_start_at": self.break_start_at, "break_start": self.break_start_at,
            "break_end_at": self.break_end_at, "break_end": self.break_end_at,
            "break_minutes": break_minutes_live(
                self.break_start_at.as_deref(),
                self.break_end_at.as_deref(),
                self.break_minutes),
            "on_break": self.break_start_at.is_some() && self.break_end_at.is_none(),
            "break_status": break_status(
                self.break_start_at.as_deref(), self.break_end_at.as_deref()),
            "face_score": self.face_score,
            "face_verified": self.face_verified == 1,
            "shift_id": self.shift_id,
            "note": self.note,
            "outside_reason": self.outside_reason,
            "outside_kind": self.outside_kind,
            "outside_minutes": self.outside_minutes,
            "is_outside_hours": self.is_outside_hours == 1,
            "user_id": self.user_id,
            "employee_name": self.employee_name,
            "position": self.position,
            // Absen luar jam: pending sampai atasan/admin memutuskan;
            // absen normal langsung approved (final).
            "approval_status": self.approval_status,
            "reviewed_by": self.reviewed_by,
            "reviewed_at": self.reviewed_at,
            "review_note": self.review_note,
            "employee_number": self.employee_number
        });
        item["work_mode"] = json!(work_mode);
        item["is_wfh"] = json!(work_mode == "wfh");
        item["wfh_request_id"] = json!(wfh_request_id);
        item
    }
}

/// Query presenter absensi JOIN kantor + pengguna. Pemanggil
/// menyusun filter/urutan dengan kondisi builder bawaan (`col`),
/// bukan SQL mentah.
pub fn attendance_query() -> db::Builder {
    db::table("attendances as a")
        .select([
            "a.id as id",
            "a.date as date",
            "a.check_in_at as check_in_at",
            "a.check_out_at as check_out_at",
            "a.status as status",
            "a.late_minutes as late_minutes",
            "a.work_minutes as work_minutes",
            "a.check_in_lat as check_in_lat",
            "a.check_in_lng as check_in_lng",
            "a.check_in_distance_m as check_in_distance_m",
            "a.check_out_lat as check_out_lat",
            "a.check_out_lng as check_out_lng",
            "a.check_out_distance_m as check_out_distance_m",
            "a.selfie_in_hash as selfie_in_hash",
            "a.selfie_out_hash as selfie_out_hash",
            "o.name as office_name",
            "a.break_start_at as break_start_at",
            "a.break_end_at as break_end_at",
            "a.break_minutes as break_minutes",
            "a.face_score as face_score",
            "a.face_verified as face_verified",
            "a.shift_id as shift_id",
            "a.note as note",
            "a.outside_reason as outside_reason",
            "a.outside_kind as outside_kind",
            "a.outside_minutes as outside_minutes",
            "a.is_outside_hours as is_outside_hours",
            "a.user_id as user_id",
            "u.name as employee_name",
            "u.position as position",
            "a.approval_status as approval_status",
            "a.reviewed_by as reviewed_by",
            "a.reviewed_at as reviewed_at",
            "a.review_note as review_note",
            "u.employee_number as employee_number",
            "a.work_mode as work_mode",
            "a.wfh_request_id as wfh_request_id",
        ])
        .join("offices as o", col("o.id").eq(col("a.office_id")))
        .join("users as u", col("u.id").eq(col("a.user_id")))
}

pub async fn attendances_from(query: db::Builder) -> Vec<Value> {
    query
        .get::<AttendanceRow>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(AttendanceRow::into_json)
        .collect()
}

pub async fn attendance_json(id: i64) -> Value {
    attendance_query()
        .filter(col("a.id").eq(id))
        .first::<AttendanceRow>()
        .await
        .ok()
        .flatten()
        .map(AttendanceRow::into_json)
        .unwrap_or_else(|| json!(null))
}

/// Daftar absensi pending untuk approval: admin semua, atasan
/// bawahan langsung saja.
pub async fn pending_attendances(actor_id: i64, is_admin: bool) -> Vec<Value> {
    let mut query = attendance_query()
        .filter(col("a.approval_status").eq("pending"))
        .order_by(col("a.id").desc())
        .limit(100);
    if !is_admin {
        let subordinates = db::table("users")
            .select(["id"])
            .filter(col("supervisor_id").eq(actor_id));
        query = query.filter(col("a.user_id").is_in(subordinates));
    }
    attendances_from(query).await
}

/// Absensi admin per tanggal.
pub async fn attendances_on_date(date: &str) -> Vec<Value> {
    attendances_from(
        attendance_query()
            .filter(col("a.date").eq(date))
            .order_by(col("a.check_in_at").asc()),
    )
    .await
}

/// Daftar admin: pending didahulukan, lalu terbaru.
pub async fn attendances_pending_first() -> Vec<Value> {
    // Urutan "pending dulu" lewat in_order_of builder bawaan.
    attendances_from(
        attendance_query()
            .in_order_of("a.approval_status", ["pending"])
            .order_by(col("a.id").desc())
            .limit(100),
    )
    .await
}

// ---------- Baris absensi harian ----------

pub struct DayRow {
    pub id: i64,
    pub date: String,
    pub check_in_at: Option<String>,
    pub check_out_at: Option<String>,
    pub break_start_at: Option<String>,
    pub break_end_at: Option<String>,
    pub break_minutes: i64,
    pub shift_id: Option<i64>,
    pub outside_reason: Option<String>,
    pub outside_kind: Option<String>,
    pub approval_status: String,
    pub reviewed_by: Option<i64>,
    pub reviewed_at: Option<String>,
    pub review_note: Option<String>,
    pub work_mode: String,
}

pub async fn day_row(user_id: i64, date: &str) -> Option<DayRow> {
    #[derive(db::FromRow)]
    struct Row {
        id: i64,
        date: String,
        check_in_at: Option<String>,
        check_out_at: Option<String>,
        break_start_at: Option<String>,
        break_end_at: Option<String>,
        break_minutes: i64,
        shift_id: Option<i64>,
        outside_reason: Option<String>,
        outside_kind: Option<String>,
        approval_status: String,
        reviewed_by: Option<i64>,
        reviewed_at: Option<String>,
        review_note: Option<String>,
        work_mode: String,
    }
    db::table("attendances")
        .select([
            "id",
            "date",
            "check_in_at",
            "check_out_at",
            "break_start_at",
            "break_end_at",
            "break_minutes",
            "shift_id",
            "outside_reason",
            "outside_kind",
            "approval_status",
            "reviewed_by",
            "reviewed_at",
            "review_note",
            "work_mode",
        ])
        .filter(col("user_id").eq(user_id) & col("date").eq(date))
        .first::<Row>()
        .await
        .ok()
        .flatten()
        .map(|r| DayRow {
            id: r.id,
            date: r.date,
            check_in_at: r.check_in_at,
            check_out_at: r.check_out_at,
            break_start_at: r.break_start_at,
            break_end_at: r.break_end_at,
            break_minutes: r.break_minutes,
            shift_id: r.shift_id,
            outside_reason: r.outside_reason,
            outside_kind: r.outside_kind,
            approval_status: r.approval_status,
            reviewed_by: r.reviewed_by,
            reviewed_at: r.reviewed_at,
            review_note: r.review_note,
            work_mode: r.work_mode,
        })
}

/// (id, check_in_at) absensi pengguna pada tanggal, bila ada.
pub async fn existing_check_in(user_id: i64, date: &str) -> Option<(i64, Option<String>)> {
    #[derive(db::FromRow)]
    struct Row {
        id: i64,
        check_in_at: Option<String>,
    }
    db::table("attendances")
        .select(["id", "check_in_at"])
        .filter(col("user_id").eq(user_id) & col("date").eq(date))
        .first::<Row>()
        .await
        .ok()
        .flatten()
        .map(|r| (r.id, r.check_in_at))
}

pub struct NewAttendance<'a> {
    pub user_id: i64,
    pub office_id: i64,
    pub shift_id: Option<i64>,
    pub date: &'a str,
    pub check_in_at: String,
    pub check_in_lat: f64,
    pub check_in_lng: f64,
    pub check_in_distance_m: f64,
    pub status: &'a str,
    pub late_minutes: i64,
    pub selfie_in_path: &'a str,
    pub selfie_in_hash: &'a str,
    pub device_id: &'a str,
    pub face_score: f64,
    pub face_template_hash_in: &'a str,
    pub note: Option<&'a str>,
    pub outside_reason: Option<&'a str>,
    pub outside_kind: Option<&'a str>,
    pub is_outside_hours: bool,
    pub approval_status: &'a str,
    pub work_mode: &'a str,
    pub wfh_request_id: Option<i64>,
}

/// Sisipkan absen masuk; None bila gagal (sudah absen hari itu).
pub async fn insert_check_in(item: &NewAttendance<'_>) -> Option<i64> {
    let now = now_string();
    db::table("attendances")
        .insert_get_id(
            values! {
                user_id: item.user_id,
                office_id: item.office_id,
                shift_id: item.shift_id,
                date: item.date,
                check_in_at: item.check_in_at.clone(),
                check_in_lat: item.check_in_lat,
                check_in_lng: item.check_in_lng,
                check_in_distance_m: item.check_in_distance_m,
                status: item.status,
                late_minutes: item.late_minutes,
                selfie_in_path: item.selfie_in_path,
                selfie_in_hash: item.selfie_in_hash,
                device_id: item.device_id,
                face_score: item.face_score,
                face_verified: 1i64,
                face_template_hash_in: item.face_template_hash_in,
                note: item.note,
                outside_reason: item.outside_reason,
                outside_kind: item.outside_kind,
                is_outside_hours: if item.is_outside_hours { 1i64 } else { 0 },
                approval_status: item.approval_status,
                work_mode: item.work_mode,
                wfh_request_id: item.wfh_request_id,
                created_at: now.clone(),
                updated_at: now,
            },
            "id",
        )
        .await
        .ok()
}

pub struct CheckOutUpdate<'a> {
    pub check_out_at: String,
    pub check_out_lat: f64,
    pub check_out_lng: f64,
    pub check_out_distance_m: f64,
    pub work_minutes: i64,
    pub selfie_out_path: &'a str,
    pub selfie_out_hash: &'a str,
    pub outside_reason: Option<&'a str>,
    pub outside_kind: Option<&'a str>,
    pub outside_minutes: i64,
    pub is_outside_hours: bool,
    pub approval_status: &'a str,
    pub reviewed_by: Option<i64>,
    pub reviewed_at: Option<&'a str>,
    pub review_note: Option<&'a str>,
    pub face_template_hash_out: &'a str,
}

pub async fn update_check_out(id: i64, item: &CheckOutUpdate<'_>) {
    let _ = db::table("attendances")
        .filter(col("id").eq(id))
        .update(values! {
            check_out_at: item.check_out_at.clone(),
            check_out_lat: item.check_out_lat,
            check_out_lng: item.check_out_lng,
            check_out_distance_m: item.check_out_distance_m,
            work_minutes: item.work_minutes,
            selfie_out_path: item.selfie_out_path,
            selfie_out_hash: item.selfie_out_hash,
            outside_reason: item.outside_reason,
            outside_kind: item.outside_kind,
            outside_minutes: item.outside_minutes,
            is_outside_hours: if item.is_outside_hours { 1i64 } else { 0 },
            approval_status: item.approval_status,
            reviewed_by: item.reviewed_by,
            reviewed_at: item.reviewed_at,
            review_note: item.review_note,
            face_template_hash_out: item.face_template_hash_out,
            updated_at: now_string(),
        })
        .await;
}

pub async fn update_break_start(id: i64, break_start_at: String) {
    let _ = db::table("attendances")
        .filter(col("id").eq(id))
        .update(values! {
            break_start_at: break_start_at,
            updated_at: now_string(),
        })
        .await;
}

pub async fn update_break_end(id: i64, break_end_at: String, break_minutes: i64) {
    let _ = db::table("attendances")
        .filter(col("id").eq(id))
        .update(values! {
            break_end_at: break_end_at,
            break_minutes: break_minutes,
            updated_at: now_string(),
        })
        .await;
}

// ---------- Anti-replay & anti-teleport ----------

/// Foto selfie persis sama pernah dipakai absensi siapa pun?
pub async fn selfie_hash_reused(hash: &str) -> bool {
    let in_used = Attendance::query()
        .filter(Attendance::selfie_in_hash.eq(hash))
        .exists()
        .await
        .unwrap_or(false);
    if in_used {
        return true;
    }
    Attendance::query()
        .filter(Attendance::selfie_out_hash.eq(hash))
        .exists()
        .await
        .unwrap_or(false)
}

/// Template wajah persis sama pernah dipakai absensi pengguna ini?
pub async fn face_template_hash_replayed(user_id: i64, hash: &str) -> bool {
    let in_used = Attendance::query()
        .filter(Attendance::user_id.eq(user_id) & Attendance::face_template_hash_in.eq(hash))
        .exists()
        .await
        .unwrap_or(false);
    if in_used {
        return true;
    }
    Attendance::query()
        .filter(Attendance::user_id.eq(user_id) & Attendance::face_template_hash_out.eq(hash))
        .exists()
        .await
        .unwrap_or(false)
}

/// Lokasi absensi terakhir (masuk atau pulang) sebelum waktu acuan
/// lokal WIB "YYYY-MM-DD HH:MM:SS", beserta selisih detiknya,
/// untuk cek anti-teleport.
pub async fn last_attendance_location(
    user_id: i64,
    reference_local: &str,
) -> Option<(f64, f64, f64)> {
    #[derive(db::FromRow)]
    struct Loc {
        lat: Option<f64>,
        lng: Option<f64>,
        at: Option<String>,
    }
    let latest_in = db::table("attendances")
        .select([
            "check_in_lat as lat",
            "check_in_lng as lng",
            "check_in_at as at",
        ])
        .filter(col("user_id").eq(user_id) & col("check_in_lat").is_not_null())
        .order_by(col("check_in_at").desc())
        .first::<Loc>()
        .await
        .ok()
        .flatten();
    let latest_out = db::table("attendances")
        .select([
            "check_out_lat as lat",
            "check_out_lng as lng",
            "check_out_at as at",
        ])
        .filter(col("user_id").eq(user_id) & col("check_out_lat").is_not_null())
        .order_by(col("check_out_at").desc())
        .first::<Loc>()
        .await
        .ok()
        .flatten();
    let reference = local_seconds(reference_local)?;
    [latest_in, latest_out]
        .into_iter()
        .flatten()
        .filter_map(|loc| {
            let secs = reference - local_seconds(loc.at.as_deref()?)?;
            (secs > 0).then_some((loc.lat?, loc.lng?, secs as f64, loc.at?))
        })
        .max_by(|a, b| a.3.cmp(&b.3))
        .map(|(lat, lng, secs, _)| (lat, lng, secs))
}

/// Detik absolut string lokal "YYYY-MM-DD HH:MM:SS" (selisih saja
/// yang dipakai, zona tidak penting).
fn local_seconds(value: &str) -> Option<i64> {
    let date = value.get(..10)?;
    let days = crate::domain::calendar::parse_date(date)?.3;
    let h: i64 = value.get(11..13)?.parse().ok()?;
    let m: i64 = value.get(14..16)?.parse().ok()?;
    let s: i64 = value.get(17..19).and_then(|v| v.parse().ok()).unwrap_or(0);
    Some(days * 86_400 + h * 3600 + m * 60 + s)
}

// ---------- Sinkronisasi offline ----------

/// Hasil tersimpan event offline (idempoten per client_event_id).
pub async fn sync_event_result(user_id: i64, client_event_id: &str) -> Option<String> {
    AttendanceSyncEvent::query()
        .filter(
            AttendanceSyncEvent::user_id.eq(user_id)
                & AttendanceSyncEvent::client_event_id.eq(client_event_id),
        )
        .value(AttendanceSyncEvent::result)
        .await
        .ok()
        .flatten()
}

pub struct NewSyncEvent<'a> {
    pub user_id: i64,
    pub client_event_id: &'a str,
    pub kind: &'a str,
    pub recorded_at: String,
    pub status: &'a str,
    pub result: String,
    pub attendance_id: Option<i64>,
}

pub async fn insert_sync_event(item: &NewSyncEvent<'_>) {
    let now = now_string();
    let _ = db::table("attendance_sync_events")
        .insert_or_ignore(values! {
            user_id: item.user_id,
            client_event_id: item.client_event_id,
            kind: item.kind,
            recorded_at: item.recorded_at.clone(),
            status: item.status,
            result: item.result.clone(),
            attendance_id: item.attendance_id,
            created_at: now.clone(),
            updated_at: now,
        })
        .await;
}
