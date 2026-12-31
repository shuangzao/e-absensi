//! Repository izin/cuti + lembur: presenter JSON (JOIN pengguna),
//! cek tumpang tindih izin, dan sisip pengajuan beserta snapshot
//! breakdown tarif lembur.

use laravel::db::{self, col, values};
use serde_json::{json, Value};

use super::now_string;
use crate::domain::hr_contract::{clean_item, status_label};
use crate::models::LeaveRequest;
use crate::services::files;

fn attachment_fields(
    name: Option<String>,
    path: Option<String>,
    mime: Option<String>,
    size: Option<i64>,
) -> (Value, Value, Value, Value) {
    (
        json!(name),
        json!(files::attachment_url_for_path(path.as_deref())),
        json!(mime),
        json!(size),
    )
}

// ---------- Izin / cuti ----------

#[derive(db::FromRow)]
struct LeaveRow {
    id: i64,
    #[db(rename = "type")]
    kind: String,
    start_date: String,
    end_date: String,
    reason: String,
    status: String,
    created_at: Option<String>,
    reviewed_by: Option<i64>,
    reviewed_at: Option<String>,
    review_note: Option<String>,
    user_id: i64,
    attachment_name: Option<String>,
    attachment_path: Option<String>,
    attachment_mime: Option<String>,
    attachment_size: Option<i64>,
    employee_name: String,
}

impl LeaveRow {
    fn into_json(self) -> Value {
        let (attachment_name, attachment_url, attachment_mime, attachment_size) =
            attachment_fields(
                self.attachment_name,
                self.attachment_path,
                self.attachment_mime,
                self.attachment_size,
            );
        let status = self.status.clone();
        clean_item(json!({
            "id": self.id, "type": self.kind,
            "start_date": self.start_date, "end_date": self.end_date,
            "reason": self.reason, "status": self.status,
            "created_at": self.created_at,
            "reviewed_by": self.reviewed_by,
            "reviewed_at": self.reviewed_at,
            "review_note": self.review_note,
            "user_id": self.user_id,
            "attachment_name": attachment_name,
            "attachment_url": attachment_url,
            "attachment_mime": attachment_mime,
            "attachment_size": attachment_size,
            "has_attachment": !attachment_url.is_null(),
            "status_label": status_label(&status),
            "owner_id": self.user_id,
            "owner_name": self.employee_name.clone(),
            "employee_name": self.employee_name
        }))
    }
}

/// Query presenter izin JOIN pengguna.
pub fn leave_query() -> db::Builder {
    db::table("leave_requests as l")
        .select([
            "l.id as id",
            "l.type as type",
            "l.start_date as start_date",
            "l.end_date as end_date",
            "l.reason as reason",
            "l.status as status",
            "l.created_at as created_at",
            "l.reviewed_by as reviewed_by",
            "l.reviewed_at as reviewed_at",
            "l.review_note as review_note",
            "l.user_id as user_id",
            "l.attachment_name as attachment_name",
            "l.attachment_path as attachment_path",
            "l.attachment_mime as attachment_mime",
            "l.attachment_size as attachment_size",
            "u.name as employee_name",
        ])
        .join("users as u", col("u.id").eq(col("l.user_id")))
}

pub async fn leaves_from(query: db::Builder) -> Vec<Value> {
    query
        .get::<LeaveRow>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(LeaveRow::into_json)
        .collect()
}

pub async fn leave_json(id: i64) -> Value {
    leave_query()
        .filter(col("l.id").eq(id))
        .first::<LeaveRow>()
        .await
        .ok()
        .flatten()
        .map(LeaveRow::into_json)
        .unwrap_or_else(|| json!(null))
}

pub async fn pending_leaves(actor_id: i64, is_admin: bool) -> Vec<Value> {
    let mut query = leave_query()
        .filter(col("l.status").eq("pending"))
        .order_by(col("l.id").desc())
        .limit(100);
    if !is_admin {
        let subordinates = db::table("users")
            .select(["id"])
            .filter(col("supervisor_id").eq(actor_id));
        query = query.filter(col("l.user_id").is_in(subordinates));
    }
    leaves_from(query).await
}

pub async fn leaves_pending_first() -> Vec<Value> {
    leaves_from(
        leave_query()
            .in_order_of("l.status", ["pending"])
            .order_by(col("l.id").desc())
            .limit(100),
    )
    .await
}

/// Jumlah pengajuan izin pengguna yang tumpang tindih rentang dan
/// belum ditolak.
pub async fn overlapping_leave_count(user_id: i64, start: &str, end: &str) -> i64 {
    LeaveRequest::query()
        .filter(
            LeaveRequest::user_id.eq(user_id)
                & LeaveRequest::status.ne("ditolak")
                & LeaveRequest::start_date.le(end)
                & LeaveRequest::end_date.ge(start),
        )
        .count()
        .await
        .unwrap_or(0) as i64
}

/// Tumpang tindih izin selain baris `exclude_id` (update).
pub async fn overlapping_leave_count_excluding(
    user_id: i64,
    start: &str,
    end: &str,
    exclude_id: i64,
) -> i64 {
    LeaveRequest::query()
        .filter(
            LeaveRequest::user_id.eq(user_id)
                & LeaveRequest::id.ne(exclude_id)
                & LeaveRequest::status.ne("ditolak")
                & LeaveRequest::start_date.le(end)
                & LeaveRequest::end_date.ge(start),
        )
        .count()
        .await
        .unwrap_or(0) as i64
}

/// Ubah pengajuan izin/cuti tanpa mengubah status review.
pub async fn update_leave_fields(
    id: i64,
    kind: &str,
    start_date: &str,
    end_date: &str,
    reason: &str,
) -> u64 {
    db::table("leave_requests")
        .filter(col("id").eq(id))
        .update(values! {
            "type": kind,
            start_date: start_date,
            end_date: end_date,
            reason: reason,
            updated_at: now_string(),
        })
        .await
        .unwrap_or(0)
}

pub struct NewLeave<'a> {
    pub user_id: i64,
    pub kind: &'a str,
    pub start_date: &'a str,
    pub end_date: &'a str,
    pub reason: &'a str,
    pub attachment_name: Option<&'a str>,
    pub attachment_path: Option<&'a str>,
    pub attachment_mime: Option<&'a str>,
}

pub async fn insert_leave(item: &NewLeave<'_>) -> Option<i64> {
    let now = now_string();
    db::table("leave_requests")
        .insert_get_id(
            values! {
                user_id: item.user_id,
                "type": item.kind,
                start_date: item.start_date,
                end_date: item.end_date,
                reason: item.reason,
                status: "pending",
                attachment_name: item.attachment_name,
                attachment_path: item.attachment_path,
                attachment_mime: item.attachment_mime,
                created_at: now.clone(),
                updated_at: now,
            },
            "id",
        )
        .await
        .ok()
}

// ---------- Lembur ----------

#[derive(db::FromRow)]
struct OvertimeRow {
    id: i64,
    date: String,
    start_time: String,
    end_time: String,
    hours: f64,
    reason: String,
    status: String,
    amount: i64,
    created_at: Option<String>,
    reviewed_by: Option<i64>,
    reviewed_at: Option<String>,
    review_note: Option<String>,
    user_id: i64,
    source: String,
    attendance_id: Option<i64>,
    minutes: i64,
    #[db(rename = "evidence_selfie_path")]
    _evidence_selfie_path: Option<String>,
    #[db(rename = "evidence_selfie_hash")]
    _evidence_selfie_hash: Option<String>,
    evidence_lat: Option<f64>,
    evidence_lng: Option<f64>,
    base_salary_snapshot: i64,
    rate_divisor: f64,
    first_multiplier: f64,
    next_multiplier: f64,
    hourly_rate: f64,
    first_hours: f64,
    next_hours: f64,
    first_amount: i64,
    next_amount: i64,
    attachment_name: Option<String>,
    attachment_path: Option<String>,
    attachment_mime: Option<String>,
    attachment_size: Option<i64>,
    employee_name: String,
}

impl OvertimeRow {
    fn into_json(self) -> Value {
        let amount = self.amount;
        let first_amount = self.first_amount;
        let next_amount = self.next_amount;
        let (attachment_name, attachment_url, attachment_mime, attachment_size) =
            attachment_fields(
                self.attachment_name,
                self.attachment_path,
                self.attachment_mime,
                self.attachment_size,
            );
        let status = self.status.clone();
        clean_item(json!({
            "id": self.id, "date": self.date,
            "start_time": self.start_time, "end_time": self.end_time,
            "hours": self.hours, "reason": self.reason,
            "status": self.status, "amount": amount,
            "created_at": self.created_at,
            "reviewed_by": self.reviewed_by,
            "reviewed_at": self.reviewed_at,
            "review_note": self.review_note,
            "user_id": self.user_id,
            "source": self.source,
            "attendance_id": self.attendance_id,
            "minutes": self.minutes,
            // Path/hash selfie internal tidak dikirim; lokasi
            // bukti tetap untuk penilai.
            "evidence": {
                "latitude": self.evidence_lat,
                "longitude": self.evidence_lng,
                "lat": self.evidence_lat,
                "lng": self.evidence_lng
            },
            "evidence_lat": self.evidence_lat,
            "evidence_lng": self.evidence_lng,
            "breakdown": {
                "base_salary": self.base_salary_snapshot,
                "divisor": self.rate_divisor,
                "first_multiplier": self.first_multiplier,
                "next_multiplier": self.next_multiplier,
                "hourly_rate": self.hourly_rate,
                "first_hours": self.first_hours,
                "next_hours": self.next_hours,
                "first_amount": first_amount,
                "next_amount": next_amount,
                "amount": amount,
                "legacy": first_amount + next_amount == 0 && amount > 0
            },
            "attachment_name": attachment_name,
            "attachment_url": attachment_url,
            "attachment_mime": attachment_mime,
            "attachment_size": attachment_size,
            "has_attachment": !attachment_url.is_null(),
            "status_label": status_label(&status),
            "owner_id": self.user_id,
            "owner_name": self.employee_name.clone(),
            "employee_name": self.employee_name
        }))
    }
}

/// Query presenter lembur JOIN pengguna.
pub fn overtime_query() -> db::Builder {
    db::table("overtimes as o")
        .select([
            "o.id as id",
            "o.date as date",
            "o.start_time as start_time",
            "o.end_time as end_time",
            "o.hours as hours",
            "o.reason as reason",
            "o.status as status",
            "o.amount as amount",
            "o.created_at as created_at",
            "o.reviewed_by as reviewed_by",
            "o.reviewed_at as reviewed_at",
            "o.review_note as review_note",
            "o.user_id as user_id",
            "o.source as source",
            "o.attendance_id as attendance_id",
            "o.minutes as minutes",
            "o.evidence_selfie_path as evidence_selfie_path",
            "o.evidence_selfie_hash as evidence_selfie_hash",
            "o.evidence_lat as evidence_lat",
            "o.evidence_lng as evidence_lng",
            "o.base_salary_snapshot as base_salary_snapshot",
            "o.rate_divisor as rate_divisor",
            "o.first_multiplier as first_multiplier",
            "o.next_multiplier as next_multiplier",
            "o.hourly_rate as hourly_rate",
            "o.first_hours as first_hours",
            "o.next_hours as next_hours",
            "o.first_amount as first_amount",
            "o.next_amount as next_amount",
            "o.attachment_name as attachment_name",
            "o.attachment_path as attachment_path",
            "o.attachment_mime as attachment_mime",
            "o.attachment_size as attachment_size",
            "u.name as employee_name",
        ])
        .join("users as u", col("u.id").eq(col("o.user_id")))
}

pub async fn overtimes_from(query: db::Builder) -> Vec<Value> {
    query
        .get::<OvertimeRow>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(OvertimeRow::into_json)
        .collect()
}

pub async fn overtime_json(id: i64) -> Value {
    overtime_query()
        .filter(col("o.id").eq(id))
        .first::<OvertimeRow>()
        .await
        .ok()
        .flatten()
        .map(OvertimeRow::into_json)
        .unwrap_or_else(|| json!(null))
}

pub async fn pending_overtimes(actor_id: i64, is_admin: bool) -> Vec<Value> {
    let mut query = overtime_query()
        .filter(col("o.status").eq("pending"))
        .order_by(col("o.id").desc())
        .limit(100);
    if !is_admin {
        let subordinates = db::table("users")
            .select(["id"])
            .filter(col("supervisor_id").eq(actor_id));
        query = query.filter(col("o.user_id").is_in(subordinates));
    }
    overtimes_from(query).await
}

pub async fn overtimes_pending_first() -> Vec<Value> {
    overtimes_from(
        overtime_query()
            .in_order_of("o.status", ["pending"])
            .order_by(col("o.id").desc())
            .limit(100),
    )
    .await
}

pub struct NewOvertimeRow<'a> {
    pub user_id: i64,
    pub date: &'a str,
    pub start_time: &'a str,
    pub end_time: &'a str,
    pub hours: f64,
    pub reason: &'a str,
    pub amount: i64,
    pub source: &'a str,
    pub attendance_id: Option<i64>,
    pub minutes: i64,
    pub evidence_selfie_path: Option<&'a str>,
    pub evidence_selfie_hash: Option<&'a str>,
    pub evidence_lat: Option<f64>,
    pub evidence_lng: Option<f64>,
    pub base_salary_snapshot: i64,
    pub rate_divisor: f64,
    pub first_multiplier: f64,
    pub next_multiplier: f64,
    pub hourly_rate: f64,
    pub first_hours: f64,
    pub next_hours: f64,
    pub first_amount: i64,
    pub next_amount: i64,
    pub attachment_name: Option<&'a str>,
    pub attachment_path: Option<&'a str>,
    pub attachment_mime: Option<&'a str>,
}

/// Sisipkan lembur pending beserta snapshot breakdown. None bila
/// gagal (mis. lembur luar jam untuk absensi yang sama sudah ada —
/// indeks unik parsial menjaganya agar tidak dobel).
pub async fn insert_overtime(item: &NewOvertimeRow<'_>) -> Option<i64> {
    let now = now_string();
    db::table("overtimes")
        .insert_get_id(
            values! {
                user_id: item.user_id,
                date: item.date,
                start_time: item.start_time,
                end_time: item.end_time,
                hours: item.hours,
                reason: item.reason,
                status: "pending",
                amount: item.amount,
                source: item.source,
                attendance_id: item.attendance_id,
                minutes: item.minutes,
                evidence_selfie_path: item.evidence_selfie_path,
                evidence_selfie_hash: item.evidence_selfie_hash,
                evidence_lat: item.evidence_lat,
                evidence_lng: item.evidence_lng,
                base_salary_snapshot: item.base_salary_snapshot,
                rate_divisor: item.rate_divisor,
                first_multiplier: item.first_multiplier,
                next_multiplier: item.next_multiplier,
                hourly_rate: item.hourly_rate,
                first_hours: item.first_hours,
                next_hours: item.next_hours,
                first_amount: item.first_amount,
                next_amount: item.next_amount,
                attachment_name: item.attachment_name,
                attachment_path: item.attachment_path,
                attachment_mime: item.attachment_mime,
                created_at: now.clone(),
                updated_at: now,
            },
            "id",
        )
        .await
        .ok()
}

/// Buang snapshot gaji dari JSON lembur untuk batas non-admin:
/// amount lembur sendiri boleh terlihat pemiliknya, gaji pokok/
/// tarif per jam tidak (itu gerbang slip gaji).
pub fn strip_salary_snapshot(mut item: Value) -> Value {
    if let Some(breakdown) = item["breakdown"].as_object_mut() {
        breakdown.remove("base_salary");
        breakdown.remove("hourly_rate");
    }
    item
}
