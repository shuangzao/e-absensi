//! Use-case approval terpadu (absensi luar jam, izin, lembur,
//! tukar shift, ganti wajah). Admin memutuskan semua; atasan
//! hanya bawahan langsung; ganti wajah hanya admin
//! (domain::approval::can_review).
//!
//! Daftar pending diambil satu query per jenis dari repository
//! (JOIN nama pegawai), bukan satu query per pengajuan.

use serde_json::{Value, json};

use crate::application::shift_swaps::{self, AppResult, err};
use crate::domain::approval::{ApprovalKind, can_review};
use crate::domain::rbac::Role;
use crate::repositories::{
    approvals as repo, attendances, face, face_changes, leave_overtime,
    shift_swaps as shift_swaps_repo,
};
use crate::services::db;

pub async fn face_change_json(id: i64) -> Value {
    face_changes::face_change_json(id).await
}

pub async fn item_json(kind: ApprovalKind, id: i64) -> Value {
    let mut item = match kind {
        ApprovalKind::Attendance => attendances::attendance_json(id).await,
        ApprovalKind::Leave => leave_overtime::leave_json(id).await,
        ApprovalKind::Overtime => leave_overtime::overtime_json(id).await,
        ApprovalKind::ShiftSwap => shift_swaps::shift_swap_json(id).await,
        ApprovalKind::FaceChange => face_change_json(id).await,
    };
    if item.is_object() {
        item["kind"] = json!(kind.as_str());
    }
    item
}

fn with_kind(mut items: Vec<Value>, kind: ApprovalKind) -> Vec<Value> {
    for item in &mut items {
        item["kind"] = json!(kind.as_str());
    }
    items
}

/// Pengajuan pending yang berhak diputuskan aktor untuk satu
/// jenis, dalam satu query. Admin semua; atasan bawahan langsung
/// saja; ganti wajah hanya admin.
async fn pending_items(actor_id: i64, actor_role: &str, kind: ApprovalKind) -> Vec<Value> {
    let is_admin = Role::parse(actor_role).can_approve_any();
    if !is_admin && kind == ApprovalKind::FaceChange {
        return Vec::new();
    }
    let items = match kind {
        ApprovalKind::Attendance => attendances::pending_attendances(actor_id, is_admin).await,
        ApprovalKind::Leave => leave_overtime::pending_leaves(actor_id, is_admin).await,
        ApprovalKind::Overtime => leave_overtime::pending_overtimes(actor_id, is_admin).await,
        ApprovalKind::ShiftSwap => shift_swaps_repo::pending_shift_swaps(actor_id, is_admin).await,
        ApprovalKind::FaceChange => face_changes::pending_face_changes().await,
    };
    with_kind(items, kind)
}

/// Daftar pengajuan pending yang berhak diputuskan aktor,
/// terpisah per jenis + daftar gabungan `approvals`.
pub async fn list_pending(actor_id: i64, actor_role: &str) -> Value {
    let attendances = pending_items(actor_id, actor_role, ApprovalKind::Attendance).await;
    let leaves = pending_items(actor_id, actor_role, ApprovalKind::Leave).await;
    let overtimes = pending_items(actor_id, actor_role, ApprovalKind::Overtime).await;
    let shift_swaps = pending_items(actor_id, actor_role, ApprovalKind::ShiftSwap).await;
    let face_changes = pending_items(actor_id, actor_role, ApprovalKind::FaceChange).await;
    let mut all: Vec<Value> = Vec::new();
    all.extend(attendances.iter().cloned());
    all.extend(leaves.iter().cloned());
    all.extend(overtimes.iter().cloned());
    all.extend(shift_swaps.iter().cloned());
    all.extend(face_changes.iter().cloned());
    json!({
        "approvals": all,
        "attendances": attendances,
        "leaves": leaves,
        "overtimes": overtimes,
        "shift_swaps": shift_swaps,
        "face_changes": face_changes,
        "pending_count": all.len(),
    })
}

/// Putuskan satu pengajuan. Efek samping: tukar shift yang
/// disetujui menulis assignment; ganti wajah yang disetujui
/// mengganti template aktif (PIN tetap); absensi luar jam yang
/// ditolak ikut menolak lembur luar jam terkait agar tidak
/// terhitung; lembur terkait absensi yang masih pending belum
/// boleh diputuskan.
pub async fn review(
    actor_id: i64,
    actor_role: &str,
    kind: ApprovalKind,
    id: i64,
    approve: bool,
    note: &str,
) -> AppResult {
    let Some((owner_id, supervisor_id, status)) = repo::owner_of(kind, id).await else {
        return Err(err(404, "not_found", "Pengajuan tidak ditemukan."));
    };
    if !can_review(actor_role, actor_id, owner_id, supervisor_id, kind) {
        let message = if kind == ApprovalKind::FaceChange {
            "Ganti wajah hanya boleh diputuskan admin."
        } else {
            "Kamu hanya boleh memutuskan pengajuan bawahan langsungmu."
        };
        return Err(err(403, "forbidden", message));
    }
    if status != repo::pending_status(kind) {
        return Err(err(
            409,
            "already_reviewed",
            "Pengajuan ini sudah diputuskan sebelumnya.",
        ));
    }
    if kind == ApprovalKind::Overtime {
        // Lembur luar jam menempel pada absensi: absensinya harus
        // final dulu, kalau tidak upah bisa terhitung dari absensi
        // yang kemudian ditolak.
        let attendance_status = repo::overtime_attendance_status(id).await;
        if attendance_status.as_deref() == Some("pending") {
            return Err(err(
                409,
                "attendance_pending",
                "Absensi luar jam terkait masih menunggu persetujuan. Putuskan absensinya dulu.",
            ));
        }
        if attendance_status.as_deref() == Some("rejected") {
            return Err(err(
                409,
                "attendance_rejected",
                "Absensi terkait sudah ditolak, lemburnya tidak bisa diputuskan.",
            ));
        }
    }
    let new_status = match kind {
        ApprovalKind::Attendance => {
            if approve {
                "approved"
            } else {
                "rejected"
            }
        }
        _ => {
            if approve {
                "disetujui"
            } else {
                "ditolak"
            }
        }
    };
    let updated = repo::apply_review(kind, id, new_status, actor_id, note).await;
    if updated == 0 {
        return Err(err(
            409,
            "already_reviewed",
            "Pengajuan ini sudah diputuskan sebelumnya.",
        ));
    }
    if approve {
        match kind {
            ApprovalKind::ShiftSwap => shift_swaps::apply_approved(id).await,
            ApprovalKind::FaceChange => face::apply_face_change(id).await,
            _ => {}
        }
    }
    if kind == ApprovalKind::Attendance && !approve {
        repo::reject_linked_overtime(id, actor_id).await;
    }
    // Jejak audit persetujuan: siapa memutuskan apa, kapan, catatan.
    {
        let actor = crate::repositories::users::user_json(actor_id).await;
        crate::repositories::v020::audit(
            &actor,
            &format!("approval.{}", kind.as_str()),
            kind.as_str(),
            Some(id),
            if approve { "disetujui" } else { "ditolak" },
            note,
            json!({"owner_id": owner_id, "status": new_status}),
        )
        .await;
    }
    let label = kind.label();
    let decision_label = if approve { "disetujui" } else { "ditolak" };
    db::notify(
        owner_id,
        &format!("Pengajuan {label} {decision_label}"),
        &format!(
            "Pengajuan {label} kamu {decision_label}.{}",
            if note.is_empty() {
                String::new()
            } else {
                format!(" Catatan: {note}")
            }
        ),
        match kind {
            ApprovalKind::Attendance => "attendance",
            ApprovalKind::Leave => "leave",
            ApprovalKind::Overtime => "overtime",
            ApprovalKind::ShiftSwap => "shift_swap",
            ApprovalKind::FaceChange => "face",
        },
    )
    .await;
    Ok(json!({
        "id": id,
        "kind": kind.as_str(),
        "status": new_status,
        "item": item_json(kind, id).await,
    }))
}
