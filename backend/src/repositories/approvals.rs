//! Repository approval: pemilik/status pengajuan per jenis dan
//! tulis keputusan. Tabel/kolom per jenis dipetakan ke string
//! statis internal agar tetap lewat query builder bawaan.

use laravel::db::{self, col, values};

use super::now_string;
use crate::domain::approval::ApprovalKind;

fn table_of(kind: ApprovalKind) -> &'static str {
    match kind {
        ApprovalKind::Attendance => "attendances",
        ApprovalKind::Leave => "leave_requests",
        ApprovalKind::Overtime => "overtimes",
        ApprovalKind::ShiftSwap => "shift_swaps",
        ApprovalKind::FaceChange => "face_change_requests",
    }
}

/// Kolom status per jenis: absensi memakai approval_status
/// (pending/approved/rejected), lainnya status
/// (pending/disetujui/ditolak; tukar shift pending_approval).
pub fn status_column(kind: ApprovalKind) -> &'static str {
    match kind {
        ApprovalKind::Attendance => "approval_status",
        _ => "status",
    }
}

pub fn pending_status(kind: ApprovalKind) -> &'static str {
    match kind {
        ApprovalKind::ShiftSwap => "pending_approval",
        _ => "pending",
    }
}

/// (pemilik pengajuan, atasan pemilik, status) bila pengajuan ada.
pub async fn owner_of(
    kind: ApprovalKind,
    id: i64,
) -> Option<(i64, Option<i64>, String)> {
    let (table, owner_col, status_col) = match kind {
        ApprovalKind::Attendance => {
            ("attendances as t", "t.user_id as owner_id", "t.approval_status as status")
        }
        ApprovalKind::Leave => {
            ("leave_requests as t", "t.user_id as owner_id", "t.status as status")
        }
        ApprovalKind::Overtime => {
            ("overtimes as t", "t.user_id as owner_id", "t.status as status")
        }
        ApprovalKind::ShiftSwap => {
            ("shift_swaps as t", "t.requester_id as owner_id", "t.status as status")
        }
        ApprovalKind::FaceChange => {
            ("face_change_requests as t", "t.user_id as owner_id", "t.status as status")
        }
    };
    let owner_join = match kind {
        ApprovalKind::ShiftSwap => col("u.id").eq(col("t.requester_id")),
        _ => col("u.id").eq(col("t.user_id")),
    };
    #[derive(db::FromRow)]
    struct Row {
        owner_id: i64,
        supervisor_id: Option<i64>,
        status: String,
    }
    db::table(table)
        .select([owner_col, "u.supervisor_id as supervisor_id", status_col])
        .join("users as u", owner_join)
        .filter(col("t.id").eq(id))
        .first::<Row>()
        .await
        .ok()
        .flatten()
        .map(|r| (r.owner_id, r.supervisor_id, r.status))
}

/// Status approval absensi yang menempel pada lembur luar jam,
/// bila lembur terhubung ke absensi.
pub async fn overtime_attendance_status(overtime_id: i64) -> Option<String> {
    db::table("overtimes as o")
        .join("attendances as a", col("a.id").eq(col("o.attendance_id")))
        .filter(col("o.id").eq(overtime_id))
        .value::<String>("a.approval_status")
        .await
        .ok()
        .flatten()
}

/// Tulis keputusan hanya bila status masih pending (penjaga
/// balapan dua peninjau). Mengembalikan jumlah baris berubah.
pub async fn apply_review(
    kind: ApprovalKind,
    id: i64,
    new_status: &str,
    actor_id: i64,
    note: &str,
) -> u64 {
    let now = now_string();
    let values = match kind {
        ApprovalKind::Attendance => values! {
            approval_status: new_status,
            reviewed_by: actor_id,
            reviewed_at: now.clone(),
            review_note: note,
            updated_at: now,
        },
        _ => values! {
            status: new_status,
            reviewed_by: actor_id,
            reviewed_at: now.clone(),
            review_note: note,
            updated_at: now,
        },
    };
    db::table(table_of(kind))
        .filter(
            col("id").eq(id)
                & col(status_column(kind)).eq(pending_status(kind)),
        )
        .update(values)
        .await
        .unwrap_or(0)
}

/// Lembur luar jam dari absensi yang ditolak ikut ditolak agar
/// tidak terhitung.
pub async fn reject_linked_overtime(attendance_id: i64, actor_id: i64) {
    let now = now_string();
    let _ = db::table("overtimes")
        .filter(
            col("attendance_id").eq(attendance_id)
                & col("source").eq("outside_hours")
                & col("status").ne("ditolak"),
        )
        .update(values! {
            status: "ditolak",
            reviewed_by: actor_id,
            reviewed_at: now.clone(),
            review_note: "Absensi luar jam terkait ditolak.",
            updated_at: now,
        })
        .await;
}
