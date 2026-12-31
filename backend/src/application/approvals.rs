//! Use-case approval terpadu (absensi luar jam, izin, lembur,
//! tukar shift, ganti wajah). Admin memutuskan semua; atasan hanya
//! bawahan langsung; ganti wajah hanya admin
//! (domain::approval::can_review).
//!
//! Daftar pending diambil satu query per jenis (JOIN nama pegawai),
//! bukan satu query per pengajuan.

use rusqlite::{Connection, params};
use serde_json::{Value, json};

use crate::application::shift_swaps::{self, AppResult, err};
use crate::domain::approval::{ApprovalKind, can_review};
use crate::services::db;

const FACE_CHANGE_SELECT: &str = "SELECT f.id,f.user_id,u.name,f.dimension,f.mode,
        f.template_version,f.selfie_hash,f.status,f.reviewed_by,f.reviewed_at,
        f.review_note,f.created_at
     FROM face_change_requests f JOIN users u ON u.id=f.user_id";

fn face_change_from_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Value> {
    Ok(json!({
        "id": r.get::<_, i64>(0)?,
        "kind": "face-change",
        "user_id": r.get::<_, i64>(1)?,
        "employee_name": r.get::<_, String>(2)?,
        "dimension": r.get::<_, i64>(3)?,
        "mode": r.get::<_, String>(4)?,
        "template_version": r.get::<_, i64>(5)?,
        "selfie_hash": r.get::<_, Option<String>>(6)?,
        "status": r.get::<_, String>(7)?,
        "reviewed_by": r.get::<_, Option<i64>>(8)?,
        "reviewed_at": r.get::<_, Option<String>>(9)?,
        "review_note": r.get::<_, Option<String>>(10)?,
        "created_at": r.get::<_, Option<String>>(11)?,
    }))
}

pub fn face_change_json(c: &Connection, id: i64) -> Value {
    c.query_row(
        &format!("{FACE_CHANGE_SELECT} WHERE f.id=?1"),
        params![id],
        face_change_from_row,
    )
    .unwrap_or_else(|_| json!(null))
}

pub fn face_changes_json(
    c: &Connection,
    where_order: &str,
    params: &[&dyn rusqlite::ToSql],
) -> Vec<Value> {
    let sql = format!("{FACE_CHANGE_SELECT} {where_order}");
    match c.prepare_cached(&sql) {
        Ok(mut stmt) => stmt
            .query_map(params, face_change_from_row)
            .map(|rows| rows.filter_map(|r| r.ok()).collect())
            .unwrap_or_default(),
        Err(_) => Vec::new(),
    }
}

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
fn status_column(kind: ApprovalKind) -> &'static str {
    match kind {
        ApprovalKind::Attendance => "approval_status",
        _ => "status",
    }
}

fn pending_status(kind: ApprovalKind) -> &'static str {
    match kind {
        ApprovalKind::ShiftSwap => "pending_approval",
        _ => "pending",
    }
}

fn owner_column(kind: ApprovalKind) -> &'static str {
    if kind == ApprovalKind::ShiftSwap { "requester_id" } else { "user_id" }
}

/// (pemilik pengajuan, atasan pemilik, status) bila pengajuan ada.
fn owner_of(c: &Connection, kind: ApprovalKind, id: i64) -> Option<(i64, Option<i64>, String)> {
    let owner_col = owner_column(kind);
    c.query_row(
        &format!(
            "SELECT t.{owner_col},u.supervisor_id,t.{} FROM {} t
             JOIN users u ON u.id=t.{owner_col} WHERE t.id=?1",
            status_column(kind),
            table_of(kind)
        ),
        params![id],
        |r| Ok((r.get::<_, i64>(0)?, r.get::<_, Option<i64>>(1)?, r.get::<_, String>(2)?)),
    )
    .ok()
}

pub fn item_json(c: &Connection, kind: ApprovalKind, id: i64) -> Value {
    let mut item = match kind {
        ApprovalKind::Attendance => crate::http::handlers::attendance_json(c, id),
        ApprovalKind::Leave => crate::http::handlers::leave_json(c, id),
        ApprovalKind::Overtime => crate::http::handlers::overtime_json(c, id),
        ApprovalKind::ShiftSwap => shift_swaps::shift_swap_json(c, id),
        ApprovalKind::FaceChange => face_change_json(c, id),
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

/// Pengajuan pending yang berhak diputuskan aktor untuk satu jenis,
/// dalam satu query. Admin semua; atasan bawahan langsung saja;
/// ganti wajah hanya admin.
fn pending_items(c: &Connection, actor_id: i64, actor_role: &str, kind: ApprovalKind) -> Vec<Value> {
    if actor_role != "admin" && kind == ApprovalKind::FaceChange {
        return Vec::new();
    }
    // Alias tabel per presenter: a/l/o/w/f; pemilik lewat JOIN users
    // di presenter masing-masing, jadi saring lewat subquery pemilik.
    let (alias, owner_col) = match kind {
        ApprovalKind::Attendance => ("a", "user_id"),
        ApprovalKind::Leave => ("l", "user_id"),
        ApprovalKind::Overtime => ("o", "user_id"),
        ApprovalKind::ShiftSwap => ("w", "requester_id"),
        ApprovalKind::FaceChange => ("f", "user_id"),
    };
    let scope = if actor_role == "admin" {
        String::new()
    } else {
        format!(
            " AND {alias}.{owner_col} IN (SELECT id FROM users WHERE supervisor_id=?2)"
        )
    };
    let where_order = format!(
        "WHERE {alias}.{}=?1{scope} ORDER BY {alias}.id DESC LIMIT 100",
        status_column(kind)
    );
    let pending = pending_status(kind);
    let params: Vec<&dyn rusqlite::ToSql> = if actor_role == "admin" {
        vec![&pending]
    } else {
        vec![&pending, &actor_id]
    };
    let items = match kind {
        ApprovalKind::Attendance => {
            crate::http::handlers::attendances_json(c, &where_order, &params)
        }
        ApprovalKind::Leave => crate::http::handlers::leaves_json(c, &where_order, &params),
        ApprovalKind::Overtime => crate::http::handlers::overtimes_json(c, &where_order, &params),
        ApprovalKind::ShiftSwap => shift_swaps::shift_swaps_json(c, &where_order, &params),
        ApprovalKind::FaceChange => face_changes_json(c, &where_order, &params),
    };
    with_kind(items, kind)
}

/// Daftar pengajuan pending yang berhak diputuskan aktor, terpisah
/// per jenis + daftar gabungan `approvals`.
pub fn list_pending(c: &Connection, actor_id: i64, actor_role: &str) -> Value {
    let attendances = pending_items(c, actor_id, actor_role, ApprovalKind::Attendance);
    let leaves = pending_items(c, actor_id, actor_role, ApprovalKind::Leave);
    let overtimes = pending_items(c, actor_id, actor_role, ApprovalKind::Overtime);
    let shift_swaps = pending_items(c, actor_id, actor_role, ApprovalKind::ShiftSwap);
    let face_changes = pending_items(c, actor_id, actor_role, ApprovalKind::FaceChange);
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
pub fn review(
    c: &Connection,
    actor_id: i64,
    actor_role: &str,
    kind: ApprovalKind,
    id: i64,
    approve: bool,
    note: &str,
) -> AppResult {
    let Some((owner_id, supervisor_id, status)) = owner_of(c, kind, id) else {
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
    if status != pending_status(kind) {
        return Err(err(409, "already_reviewed", "Pengajuan ini sudah diputuskan sebelumnya."));
    }
    if kind == ApprovalKind::Overtime {
        // Lembur luar jam menempel pada absensi: absensinya harus
        // final dulu, kalau tidak upah bisa terhitung dari absensi
        // yang kemudian ditolak.
        let attendance_status: Option<String> = c
            .query_row(
                "SELECT a.approval_status FROM overtimes o
                 JOIN attendances a ON a.id=o.attendance_id WHERE o.id=?1",
                params![id],
                |r| r.get(0),
            )
            .ok();
        if attendance_status.as_deref() == Some("pending") {
            return Err(err(409, "attendance_pending",
                "Absensi luar jam terkait masih menunggu persetujuan. Putuskan absensinya dulu."));
        }
        if attendance_status.as_deref() == Some("rejected") {
            return Err(err(409, "attendance_rejected",
                "Absensi terkait sudah ditolak, lemburnya tidak bisa diputuskan."));
        }
    }
    let new_status = match kind {
        ApprovalKind::Attendance => if approve { "approved" } else { "rejected" },
        _ => if approve { "disetujui" } else { "ditolak" },
    };
    let updated = c
        .execute(
            &format!(
                "UPDATE {} SET {}=?1,reviewed_by=?2,reviewed_at=datetime('now'),
                 review_note=?3,updated_at=datetime('now') WHERE id=?4 AND {}=?5",
                table_of(kind),
                status_column(kind),
                status_column(kind)
            ),
            params![new_status, actor_id, note, id, pending_status(kind)],
        )
        .unwrap_or(0);
    if updated == 0 {
        return Err(err(409, "already_reviewed", "Pengajuan ini sudah diputuskan sebelumnya."));
    }
    if approve {
        match kind {
            ApprovalKind::ShiftSwap => shift_swaps::apply_approved(c, id),
            ApprovalKind::FaceChange => apply_face_change(c, id),
            _ => {}
        }
    }
    if kind == ApprovalKind::Attendance && !approve {
        // Lembur luar jam dari absensi yang ditolak tidak terhitung.
        let _ = c.execute(
            "UPDATE overtimes SET status='ditolak',reviewed_by=?1,
               reviewed_at=datetime('now'),
               review_note='Absensi luar jam terkait ditolak.',
               updated_at=datetime('now')
             WHERE attendance_id=?2 AND source='outside_hours' AND status!='ditolak'",
            params![actor_id, id],
        );
    }
    let label = kind.label();
    let decision_label = if approve { "disetujui" } else { "ditolak" };
    db::notify(c, owner_id, &format!("Pengajuan {label} {decision_label}"),
        &format!("Pengajuan {label} kamu {decision_label}.{}",
            if note.is_empty() { String::new() } else { format!(" Catatan: {note}") }),
        match kind {
            ApprovalKind::Attendance => "attendance",
            ApprovalKind::Leave => "leave",
            ApprovalKind::Overtime => "overtime",
            ApprovalKind::ShiftSwap => "shift_swap",
            ApprovalKind::FaceChange => "face",
        });
    Ok(json!({
        "id": id,
        "kind": kind.as_str(),
        "status": new_status,
        "item": item_json(c, kind, id),
    }))
}

fn apply_face_change(c: &Connection, id: i64) {
    let row = c.query_row(
        "SELECT user_id,new_template,new_template_hash,selfie_hash,dimension,mode,template_version
         FROM face_change_requests WHERE id=?1",
        params![id],
        |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?,
                r.get::<_, Option<String>>(3)?, r.get::<_, i64>(4)?, r.get::<_, String>(5)?,
                r.get::<_, i64>(6)?)),
    );
    if let Ok((user_id, template, hash, selfie_hash, dimension, mode, version)) = row {
        // Template diganti; pin_hash tidak disentuh.
        let _ = c.execute(
            "UPDATE face_templates SET template=?1,template_hash=?2,selfie_hash=?3,
             dimension=?4,mode=?5,template_version=?6,updated_at=datetime('now')
             WHERE user_id=?7",
            params![template, hash, selfie_hash, dimension, mode, version, user_id],
        );
    }
}
