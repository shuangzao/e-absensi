//! Repository tukar shift: presenter JSON (JOIN dua pengguna +
//! dua shift), shift efektif per tanggal, dan tulis pengajuan /
//! tanggapan / assignment hasil persetujuan.

use laravel::db::{self, col, values};
use serde_json::{Value, json};

use super::now_string;
use crate::models::{ShiftAssignment, ShiftSwap, User};
use crate::services::files;

pub fn status_label(status: &str) -> &'static str {
    match status {
        "pending_target" => "Menunggu rekan",
        "pending_approval" => "Menunggu atasan/admin",
        "pending" => "Menunggu",
        "disetujui" => "Disetujui",
        "ditolak" => "Ditolak",
        _ => "Tidak diketahui",
    }
}

#[derive(db::FromRow)]
struct ShiftSwapRow {
    id: i64,
    requester_id: i64,
    target_user_id: i64,
    date: String,
    requester_shift_id: Option<i64>,
    target_shift_id: Option<i64>,
    reason: String,
    status: String,
    target_responded_at: Option<String>,
    reviewed_by: Option<i64>,
    reviewed_at: Option<String>,
    review_note: Option<String>,
    created_at: Option<String>,
    requester_name: String,
    target_name: String,
    requester_shift_name: Option<String>,
    target_shift_name: Option<String>,
    attachment_name: Option<String>,
    attachment_path: Option<String>,
    attachment_mime: Option<String>,
    attachment_size: Option<i64>,
}

impl ShiftSwapRow {
    fn into_json(self) -> Value {
        json!({
            "id": self.id,
            "kind": "shift-swap",
            "requester_id": self.requester_id,
            "user_id": self.requester_id,
            "requester_name": self.requester_name,
            "employee_name": self.requester_name,
            "target_user_id": self.target_user_id,
            "target_name": self.target_name,
            "date": self.date,
            "requester_shift_id": self.requester_shift_id,
            "requester_shift_name": self.requester_shift_name,
            "target_shift_id": self.target_shift_id,
            "target_shift_name": self.target_shift_name,
            "reason": self.reason,
            "status": self.status.clone(),
            "status_label": status_label(&self.status),
            "target_responded_at": self.target_responded_at,
            "reviewed_by": self.reviewed_by,
            "reviewed_at": self.reviewed_at,
            "review_note": self.review_note,
            "created_at": self.created_at,
            "attachment_name": self.attachment_name,
            "attachment_mime": self.attachment_mime,
            "attachment_size": self.attachment_size,
            "attachment_url": files::attachment_url_for_path(
                self.attachment_path.as_deref(),
            ),
            "has_attachment": self.attachment_path.is_some(),
        })
    }
}

/// Query presenter tukar shift JOIN pengguna + shift dua pihak.
pub fn shift_swap_query() -> db::Builder {
    db::table("shift_swaps as w")
        .select([
            "w.id as id",
            "w.requester_id as requester_id",
            "w.target_user_id as target_user_id",
            "w.date as date",
            "w.requester_shift_id as requester_shift_id",
            "w.target_shift_id as target_shift_id",
            "w.reason as reason",
            "w.status as status",
            "w.target_responded_at as target_responded_at",
            "w.reviewed_by as reviewed_by",
            "w.reviewed_at as reviewed_at",
            "w.review_note as review_note",
            "w.created_at as created_at",
            "req.name as requester_name",
            "tgt.name as target_name",
            "rs.name as requester_shift_name",
            "ts.name as target_shift_name",
            "w.attachment_name as attachment_name",
            "w.attachment_path as attachment_path",
            "w.attachment_mime as attachment_mime",
            "w.attachment_size as attachment_size",
        ])
        .join("users as req", col("req.id").eq(col("w.requester_id")))
        .join("users as tgt", col("tgt.id").eq(col("w.target_user_id")))
        .left_join("shifts as rs", col("rs.id").eq(col("w.requester_shift_id")))
        .left_join("shifts as ts", col("ts.id").eq(col("w.target_shift_id")))
}

pub async fn shift_swaps_from(query: db::Builder) -> Vec<Value> {
    query
        .get::<ShiftSwapRow>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(ShiftSwapRow::into_json)
        .collect()
}

/// Rekan tujuan wajib akun approved.
pub async fn target_approved(user_id: i64) -> bool {
    db::table("users")
        .filter(col("id").eq(user_id) & col("account_status").eq("approved"))
        .exists()
        .await
        .unwrap_or(false)
}

pub async fn shift_swap_json(id: i64) -> Value {
    shift_swap_query()
        .filter(col("w.id").eq(id))
        .first::<ShiftSwapRow>()
        .await
        .ok()
        .flatten()
        .map(ShiftSwapRow::into_json)
        .unwrap_or_else(|| json!(null))
}

/// Tukar shift pending approval untuk aktor (admin semua, atasan
/// bawahan langsung pengaju).
pub async fn pending_shift_swaps(actor_id: i64, is_admin: bool) -> Vec<Value> {
    let mut query = shift_swap_query()
        .filter(col("w.status").eq("pending_approval"))
        .order_by(col("w.id").desc())
        .limit(100);
    if !is_admin {
        let subordinates = db::table("users")
            .select(["id"])
            .filter(col("supervisor_id").eq(actor_id));
        query = query.filter(col("w.requester_id").is_in(subordinates));
    }
    shift_swaps_from(query).await
}

pub async fn shift_swaps_pending_first() -> Vec<Value> {
    shift_swaps_from(
        shift_swap_query()
            .in_order_of("w.status", ["pending_approval"])
            .order_by(col("w.id").desc())
            .limit(100),
    )
    .await
}

/// Tukar shift milik pengguna (sebagai pengaju atau rekan tujuan).
pub async fn shift_swaps_for_user(user_id: i64) -> Vec<Value> {
    shift_swaps_from(
        shift_swap_query()
            .filter(col("w.requester_id").eq(user_id) | col("w.target_user_id").eq(user_id))
            .order_by(col("w.id").desc())
            .limit(100),
    )
    .await
}

/// Assignment hasil tukar yang sudah disetujui untuk pengguna.
pub async fn assignments_for_user(user_id: i64) -> Vec<Value> {
    #[derive(db::FromRow)]
    struct Row {
        date: String,
        shift_id: i64,
        shift_name: String,
    }
    db::table("shift_assignments as a")
        .select([
            "a.date as date",
            "a.shift_id as shift_id",
            "s.name as shift_name",
        ])
        .join("shifts as s", col("s.id").eq(col("a.shift_id")))
        .filter(col("a.user_id").eq(user_id))
        .order_by(col("a.date").desc())
        .limit(100)
        .get::<Row>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|r| {
            json!({
                "date": r.date,
                "shift_id": r.shift_id,
                "shift_name": r.shift_name,
            })
        })
        .collect()
}

/// Daftar rekan (selain diri sendiri) untuk memilih tujuan tukar.
pub async fn colleagues(user_id: i64) -> Vec<Value> {
    #[derive(db::FromRow)]
    struct Row {
        id: i64,
        name: String,
        position: String,
        role: String,
        shift_name: Option<String>,
        employee_number: Option<String>,
        avatar_path: Option<String>,
        division: String,
    }
    db::table("users as u")
        .select([
            "u.id as id",
            "u.name as name",
            "u.position as position",
            "u.role as role",
            "s.name as shift_name",
            "u.employee_number as employee_number",
            "u.avatar_path as avatar_path",
            "u.division as division",
        ])
        .left_join("shifts as s", col("s.id").eq(col("u.shift_id")))
        .filter(col("u.id").ne(user_id) & col("u.account_status").eq("approved"))
        .order_by(col("u.name").asc())
        .limit(200)
        .get::<Row>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|r| {
            json!({
                "id": r.id, "name": r.name,
                "position": r.position, "role": r.role,
                "shift_name": r.shift_name,
                "employee_number": r.employee_number,
                "avatar_url": files::url_of("avatars", r.avatar_path.as_deref()),
                "division": r.division,
            })
        })
        .collect()
}

/// Shift efektif pengguna pada tanggal: assignment tukar shift bila
/// ada, selain itu shift bawaan pengguna.
pub async fn effective_shift_id(user_id: i64, date: &str) -> Option<i64> {
    let assigned = ShiftAssignment::query()
        .filter(ShiftAssignment::user_id.eq(user_id) & ShiftAssignment::date.eq(date))
        .value(ShiftAssignment::shift_id)
        .await
        .ok()
        .flatten();
    match assigned {
        Some(shift_id) => Some(shift_id),
        None => User::query()
            .filter(User::id.eq(user_id))
            .value(User::shift_id)
            .await
            .ok()
            .flatten()
            .flatten(),
    }
}

/// Pengajuan pending dua arah pada tanggal yang sama sudah ada?
pub async fn pending_pair_exists(requester_id: i64, target_id: i64, date: &str) -> bool {
    ShiftSwap::query()
        .filter(
            ShiftSwap::date.eq(date)
                & ShiftSwap::status.is_in(["pending_target", "pending_approval"])
                & ((ShiftSwap::requester_id.eq(requester_id)
                    & ShiftSwap::target_user_id.eq(target_id))
                    | (ShiftSwap::requester_id.eq(target_id)
                        & ShiftSwap::target_user_id.eq(requester_id))),
        )
        .exists()
        .await
        .unwrap_or(false)
}

pub struct NewShiftSwap<'a> {
    pub requester_id: i64,
    pub target_user_id: i64,
    pub date: &'a str,
    pub requester_shift_id: i64,
    pub target_shift_id: i64,
    pub reason: &'a str,
}

pub async fn insert_shift_swap(item: &NewShiftSwap<'_>) -> Option<i64> {
    let now = now_string();
    db::table("shift_swaps")
        .insert_get_id(
            values! {
                requester_id: item.requester_id,
                target_user_id: item.target_user_id,
                date: item.date,
                requester_shift_id: item.requester_shift_id,
                target_shift_id: item.target_shift_id,
                reason: item.reason,
                status: "pending_target",
                created_at: now.clone(),
                updated_at: now,
            },
            "id",
        )
        .await
        .ok()
}

/// (requester_id, target_user_id, date, status) satu pengajuan.
pub async fn shift_swap_parties(id: i64) -> Option<(i64, i64, String, String)> {
    #[derive(db::FromRow)]
    struct Row {
        requester_id: i64,
        target_user_id: i64,
        date: String,
        status: String,
    }
    db::table("shift_swaps")
        .select(["requester_id", "target_user_id", "date", "status"])
        .filter(col("id").eq(id))
        .first::<Row>()
        .await
        .ok()
        .flatten()
        .map(|r| (r.requester_id, r.target_user_id, r.date, r.status))
}

/// Tanggapan rekan: hanya dari status pending_target.
pub async fn respond_shift_swap(id: i64, new_status: &str) {
    let now = now_string();
    let _ = db::table("shift_swaps")
        .filter(col("id").eq(id) & col("status").eq("pending_target"))
        .update(values! {
            status: new_status,
            target_responded_at: now.clone(),
            updated_at: now,
        })
        .await;
}

/// (requester_id, target_user_id, date, requester_shift_id,
/// target_shift_id) untuk menerapkan hasil persetujuan.
pub async fn shift_swap_apply_row(id: i64) -> Option<(i64, i64, String, Option<i64>, Option<i64>)> {
    #[derive(db::FromRow)]
    struct Row {
        requester_id: i64,
        target_user_id: i64,
        date: String,
        requester_shift_id: Option<i64>,
        target_shift_id: Option<i64>,
    }
    db::table("shift_swaps")
        .select([
            "requester_id",
            "target_user_id",
            "date",
            "requester_shift_id",
            "target_shift_id",
        ])
        .filter(col("id").eq(id))
        .first::<Row>()
        .await
        .ok()
        .flatten()
        .map(|r| {
            (
                r.requester_id,
                r.target_user_id,
                r.date,
                r.requester_shift_id,
                r.target_shift_id,
            )
        })
}

/// Assignment shift per tanggal (upsert per user+date).
pub async fn upsert_assignment(user_id: i64, date: &str, shift_id: i64, swap_id: i64) {
    let now = now_string();
    let _ = db::table("shift_assignments")
        .upsert(
            values! {
                user_id: user_id,
                date: date,
                shift_id: shift_id,
                source: "shift_swap",
                swap_id: swap_id,
                created_at: now.clone(),
                updated_at: now.clone(),
            },
            ["user_id", "date"],
            values! {
                shift_id: db::excluded("shift_id"),
                source: "shift_swap",
                swap_id: db::excluded("swap_id"),
                updated_at: now,
            },
        )
        .await;
}
