//! Repository kantor + shift: presenter JSON, resolusi bawaan,
//! simpan/hapus admin, dan info shift untuk kebijakan absensi.

use laravel::db::{self, col, values};
use serde_json::{json, Value};

use super::now_string;
use crate::models::{Attendance, Office, Shift, User};

#[derive(db::FromRow)]
struct OfficeRow {
    id: i64,
    name: String,
    address: String,
    latitude: f64,
    longitude: f64,
    radius_m: i64,
}

impl OfficeRow {
    fn into_json(self) -> Value {
        json!({
            "id": self.id, "name": self.name,
            "address": self.address,
            "latitude": self.latitude, "lat": self.latitude,
            "longitude": self.longitude, "lng": self.longitude,
            "radius_m": self.radius_m, "radius": self.radius_m
        })
    }
}

fn office_query() -> db::Builder {
    db::table("offices").select(["id", "name", "address", "latitude", "longitude", "radius_m"])
}

pub async fn office_json(id: i64) -> Value {
    office_query()
        .filter(col("id").eq(id))
        .first::<OfficeRow>()
        .await
        .ok()
        .flatten()
        .map(OfficeRow::into_json)
        .unwrap_or_else(|| json!(null))
}

pub async fn offices_json() -> Vec<Value> {
    office_query()
        .order_by(col("id").asc())
        .get::<OfficeRow>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(OfficeRow::into_json)
        .collect()
}

#[derive(db::FromRow)]
struct ShiftRow {
    id: i64,
    name: String,
    start_time: String,
    end_time: String,
    late_tolerance_minutes: i64,
    break_start_time: String,
    break_end_time: String,
    break_duration_minutes: i64,
}

impl ShiftRow {
    fn into_json(self) -> Value {
        json!({
            "id": self.id, "name": self.name,
            "start_time": self.start_time, "end_time": self.end_time,
            "late_tolerance_minutes": self.late_tolerance_minutes,
            "break_start_time": self.break_start_time,
            "break_end_time": self.break_end_time,
            "break_duration_minutes": self.break_duration_minutes
        })
    }
}

fn shift_query() -> db::Builder {
    db::table("shifts").select([
        "id",
        "name",
        "start_time",
        "end_time",
        "late_tolerance_minutes",
        "break_start_time",
        "break_end_time",
        "break_duration_minutes",
    ])
}

pub async fn shift_json(id: i64) -> Value {
    shift_query()
        .filter(col("id").eq(id))
        .first::<ShiftRow>()
        .await
        .ok()
        .flatten()
        .map(ShiftRow::into_json)
        .unwrap_or_else(|| json!(null))
}

pub async fn shifts_json() -> Vec<Value> {
    shift_query()
        .order_by(col("id").asc())
        .get::<ShiftRow>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(ShiftRow::into_json)
        .collect()
}

/// Id kantor eksplisit bila ada, selain itu baris pertama (seed).
pub async fn resolve_office_id(requested: Option<i64>) -> Option<i64> {
    if let Some(id) = requested {
        if Office::query()
            .filter(Office::id.eq(id))
            .exists()
            .await
            .unwrap_or(false)
        {
            return Some(id);
        }
    }
    Office::query()
        .order_by(Office::id)
        .value(Office::id)
        .await
        .ok()
        .flatten()
}

/// Id shift eksplisit bila ada, selain itu baris pertama (seed).
pub async fn resolve_shift_id(requested: Option<i64>) -> Option<i64> {
    if let Some(id) = requested {
        if Shift::query()
            .filter(Shift::id.eq(id))
            .exists()
            .await
            .unwrap_or(false)
        {
            return Some(id);
        }
    }
    Shift::query()
        .order_by(Shift::id)
        .value(Shift::id)
        .await
        .ok()
        .flatten()
}

pub async fn first_office_id() -> Option<i64> {
    resolve_office_id(None).await
}

pub async fn first_shift_id() -> Option<i64> {
    resolve_shift_id(None).await
}

/// (nama, latitude, longitude, radius_m) kantor untuk geofence.
pub async fn office_geofence(id: i64) -> Option<(String, f64, f64, i64)> {
    #[derive(db::FromRow)]
    struct Row {
        name: String,
        latitude: f64,
        longitude: f64,
        radius_m: i64,
    }
    db::table("offices")
        .select(["name", "latitude", "longitude", "radius_m"])
        .filter(col("id").eq(id))
        .first::<Row>()
        .await
        .ok()
        .flatten()
        .map(|r| (r.name, r.latitude, r.longitude, r.radius_m))
}

/// (start_time, end_time, late_tolerance_minutes) shift.
pub async fn shift_window(id: i64) -> Option<(String, String, i64)> {
    #[derive(db::FromRow)]
    struct Row {
        start_time: String,
        end_time: String,
        late_tolerance_minutes: i64,
    }
    db::table("shifts")
        .select(["start_time", "end_time", "late_tolerance_minutes"])
        .filter(col("id").eq(id))
        .first::<Row>()
        .await
        .ok()
        .flatten()
        .map(|r| (r.start_time, r.end_time, r.late_tolerance_minutes))
}

pub struct OfficeInput<'a> {
    pub name: &'a str,
    pub address: &'a str,
    pub latitude: f64,
    pub longitude: f64,
    pub radius_m: i64,
}

/// Simpan kantor: Ok(id) / Err(()) nama dipakai; update yang tidak
/// menemukan baris = Ok(0) di jalur lama, di sini None dibedakan
/// lewat enum hasil.
pub enum SaveResult {
    Saved(i64),
    NotFound,
    Conflict,
}

pub async fn save_office(id: Option<i64>, item: &OfficeInput<'_>) -> SaveResult {
    let now = now_string();
    match id {
        Some(id) => {
            match db::table("offices")
                .filter(col("id").eq(id))
                .update(values! {
                    name: item.name,
                    address: item.address,
                    latitude: item.latitude,
                    longitude: item.longitude,
                    radius_m: item.radius_m,
                    updated_at: now,
                })
                .await
            {
                Ok(0) => SaveResult::NotFound,
                Ok(_) => SaveResult::Saved(id),
                Err(_) => SaveResult::Conflict,
            }
        }
        None => {
            match db::table("offices")
                .insert_get_id(
                    values! {
                        name: item.name,
                        address: item.address,
                        latitude: item.latitude,
                        longitude: item.longitude,
                        radius_m: item.radius_m,
                        created_at: now.clone(),
                        updated_at: now,
                    },
                    "id",
                )
                .await
            {
                Ok(id) => SaveResult::Saved(id),
                Err(_) => SaveResult::Conflict,
            }
        }
    }
}

pub struct ShiftInput<'a> {
    pub name: &'a str,
    pub start_time: &'a str,
    pub end_time: &'a str,
    pub late_tolerance_minutes: i64,
    pub break_start_time: &'a str,
    pub break_end_time: &'a str,
    pub break_duration_minutes: i64,
}

pub async fn save_shift(id: Option<i64>, item: &ShiftInput<'_>) -> SaveResult {
    let now = now_string();
    match id {
        Some(id) => {
            match db::table("shifts")
                .filter(col("id").eq(id))
                .update(values! {
                    name: item.name,
                    start_time: item.start_time,
                    end_time: item.end_time,
                    late_tolerance_minutes: item.late_tolerance_minutes,
                    break_start_time: item.break_start_time,
                    break_end_time: item.break_end_time,
                    break_duration_minutes: item.break_duration_minutes,
                    updated_at: now,
                })
                .await
            {
                Ok(0) => SaveResult::NotFound,
                Ok(_) => SaveResult::Saved(id),
                Err(_) => SaveResult::Conflict,
            }
        }
        None => {
            match db::table("shifts")
                .insert_get_id(
                    values! {
                        name: item.name,
                        start_time: item.start_time,
                        end_time: item.end_time,
                        late_tolerance_minutes: item.late_tolerance_minutes,
                        break_start_time: item.break_start_time,
                        break_end_time: item.break_end_time,
                        break_duration_minutes: item.break_duration_minutes,
                        created_at: now.clone(),
                        updated_at: now,
                    },
                    "id",
                )
                .await
            {
                Ok(id) => SaveResult::Saved(id),
                Err(_) => SaveResult::Conflict,
            }
        }
    }
}

/// Kantor masih dipakai karyawan/absensi?
pub async fn office_in_use(id: i64) -> bool {
    let users = User::query()
        .filter(User::office_id.eq(id))
        .count()
        .await
        .unwrap_or(0);
    let attendances = Attendance::query()
        .filter(Attendance::office_id.eq(id))
        .count()
        .await
        .unwrap_or(0);
    users + attendances > 0
}

pub async fn delete_office(id: i64) {
    let _ = Office::query().filter(Office::id.eq(id)).delete().await;
}

/// Shift masih dipakai karyawan?
pub async fn shift_in_use(id: i64) -> bool {
    User::query()
        .filter(User::shift_id.eq(id))
        .count()
        .await
        .unwrap_or(0)
        > 0
}

pub async fn delete_shift(id: i64) {
    let _ = Shift::query().filter(Shift::id.eq(id)).delete().await;
}

pub async fn office_exists(id: i64) -> bool {
    db::table("offices")
        .filter(col("id").eq(id))
        .exists()
        .await
        .unwrap_or(false)
}

/// Id karyawan approved di satu kantor (audiens pengumuman office).
pub async fn office_member_ids(office_id: i64) -> Vec<i64> {
    #[derive(db::FromRow)]
    struct Row {
        id: i64,
    }
    db::table("users")
        .select(["id"])
        .filter(
            col("office_id").eq(office_id)
                & (col("account_status").is_null() | col("account_status").eq("approved")),
        )
        .limit(1000)
        .get::<Row>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|r| r.id)
        .collect()
}
