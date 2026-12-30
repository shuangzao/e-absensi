//! Use-case approval terpadu (izin, lembur, tukar shift, ganti wajah).
//! Admin memutuskan semua; atasan hanya bawahan langsung; ganti wajah
//! hanya admin (domain::approval::can_review).

use rusqlite::{Connection, params};
use serde_json::{Value, json};

use crate::application::shift_swaps::{self, AppResult, err};
use crate::domain::approval::{ApprovalKind, can_review};
use crate::services::db;

pub fn face_change_json(c: &Connection, id: i64) -> Value {
    c.query_row(
        "SELECT f.id,f.user_id,u.name,f.dimension,f.mode,f.template_version,f.selfie_hash,
                f.status,f.reviewed_by,f.reviewed_at,f.review_note,f.created_at
         FROM face_change_requests f JOIN users u ON u.id=f.user_id WHERE f.id=?1",
        params![id],
        |r| {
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
        },
    )
    .unwrap_or_else(|_| json!(null))
}

fn table_of(kind: ApprovalKind) -> &'static str {
    match kind {
        ApprovalKind::Leave => "leave_requests",
        ApprovalKind::Overtime => "overtimes",
        ApprovalKind::ShiftSwap => "shift_swaps",
        ApprovalKind::FaceChange => "face_change_requests",
    }
}

fn pending_status(kind: ApprovalKind) -> &'static str {
    match kind {
        ApprovalKind::ShiftSwap => "pending_approval",
        _ => "pending",
    }
}

/// (pemilik pengajuan, atasan pemilik, status) bila pengajuan ada.
fn owner_of(c: &Connection, kind: ApprovalKind, id: i64) -> Option<(i64, Option<i64>, String)> {
    let owner_col = if kind == ApprovalKind::ShiftSwap { "requester_id" } else { "user_id" };
    c.query_row(
        &format!(
            "SELECT t.{owner_col},u.supervisor_id,t.status FROM {} t
             JOIN users u ON u.id=t.{owner_col} WHERE t.id=?1",
            table_of(kind)
        ),
        params![id],
        |r| Ok((r.get::<_, i64>(0)?, r.get::<_, Option<i64>>(1)?, r.get::<_, String>(2)?)),
    )
    .ok()
}

pub fn item_json(c: &Connection, kind: ApprovalKind, id: i64) -> Value {
    let mut item = match kind {
        ApprovalKind::Leave => crate::http::handlers::leave_json(c, id),
        ApprovalKind::Overtime => crate::http::handlers::overtime_json(c, id),
        ApprovalKind::ShiftSwap => shift_swaps::shift_swap_json(c, id),
        ApprovalKind::FaceChange => face_change_json(c, id),
    };
    if item.is_object() {
        item["kind"] = json!(kind.as_str());
        if item.get("employee_name").is_none() || item["employee_name"].is_null() {
            if let Some(user_id) = item["user_id"].as_i64() {
                let name: String = c
                    .query_row("SELECT name FROM users WHERE id=?1", params![user_id], |r| r.get(0))
                    .unwrap_or_default();
                item["employee_name"] = json!(name);
            }
        }
    }
    item
}

fn pending_ids(c: &Connection, actor_id: i64, actor_role: &str, kind: ApprovalKind) -> Vec<i64> {
    let owner_col = if kind == ApprovalKind::ShiftSwap { "requester_id" } else { "user_id" };
    let scope = if actor_role == "admin" {
        ""
    } else if kind == ApprovalKind::FaceChange {
        return Vec::new();
    } else {
        " AND u.supervisor_id=?2"
    };
    let sql = format!(
        "SELECT t.id FROM {} t JOIN users u ON u.id=t.{owner_col}
         WHERE t.status=?1{scope} ORDER BY t.id DESC LIMIT 100",
        table_of(kind)
    );
    let mut stmt = match c.prepare(&sql) {
        Ok(s) => s,
        Err(_) => return Vec::new(),
    };
    if actor_role == "admin" {
        stmt.query_map(params![pending_status(kind)], |r| r.get::<_, i64>(0))
            .map(|rows| rows.filter_map(|r| r.ok()).collect())
            .unwrap_or_default()
    } else {
        stmt.query_map(params![pending_status(kind), actor_id], |r| r.get::<_, i64>(0))
            .map(|rows| rows.filter_map(|r| r.ok()).collect())
            .unwrap_or_default()
    }
}

/// Daftar pengajuan pending yang berhak diputuskan aktor, terpisah per
/// jenis + daftar gabungan `approvals`.
pub fn list_pending(c: &Connection, actor_id: i64, actor_role: &str) -> Value {
    let leaves: Vec<Value> = pending_ids(c, actor_id, actor_role, ApprovalKind::Leave)
        .iter().map(|id| item_json(c, ApprovalKind::Leave, *id)).collect();
    let overtimes: Vec<Value> = pending_ids(c, actor_id, actor_role, ApprovalKind::Overtime)
        .iter().map(|id| item_json(c, ApprovalKind::Overtime, *id)).collect();
    let shift_swaps: Vec<Value> = pending_ids(c, actor_id, actor_role, ApprovalKind::ShiftSwap)
        .iter().map(|id| item_json(c, ApprovalKind::ShiftSwap, *id)).collect();
    let face_changes: Vec<Value> = pending_ids(c, actor_id, actor_role, ApprovalKind::FaceChange)
        .iter().map(|id| item_json(c, ApprovalKind::FaceChange, *id)).collect();
    let mut all: Vec<Value> = Vec::new();
    all.extend(leaves.iter().cloned());
    all.extend(overtimes.iter().cloned());
    all.extend(shift_swaps.iter().cloned());
    all.extend(face_changes.iter().cloned());
    json!({
        "approvals": all,
        "leaves": leaves,
        "overtimes": overtimes,
        "shift_swaps": shift_swaps,
        "face_changes": face_changes,
        "pending_count": all.len(),
    })
}

/// Putuskan satu pengajuan. Efek samping: tukar shift yang disetujui
/// menulis assignment; ganti wajah yang disetujui mengganti template
/// aktif (PIN tetap).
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
    let new_status = if approve { "disetujui" } else { "ditolak" };
    let updated = c
        .execute(
            &format!(
                "UPDATE {} SET status=?1,reviewed_by=?2,reviewed_at=datetime('now'),
                 review_note=?3,updated_at=datetime('now') WHERE id=?4 AND status=?5",
                table_of(kind)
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
    let label = kind.label();
    db::notify(c, owner_id, &format!("Pengajuan {label} {new_status}"),
        &format!("Pengajuan {label} kamu {new_status}.{}",
            if note.is_empty() { String::new() } else { format!(" Catatan: {note}") }),
        match kind {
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
