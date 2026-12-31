//! Use-case tukar shift: ajukan ke rekan untuk satu tanggal, rekan
//! menerima/menolak, lalu atasan/admin menyetujui. Persetujuan menulis
//! shift_assignments untuk dua pihak pada tanggal itu; dashboard dan
//! check-in memakai assignment tanggal tersebut.

use rusqlite::{Connection, params};
use serde_json::{Value, json};

use crate::infrastructure::notifications;
use crate::services::{clock, db};

pub type AppResult = Result<Value, (u16, Value)>;

pub fn err(status: u16, code: &str, message: &str) -> (u16, Value) {
    (status, json!({"message": message, "code": code, "reason": code}))
}

/// Shift efektif pengguna pada tanggal: assignment tukar shift bila
/// ada, selain itu shift bawaan pengguna.
pub fn effective_shift_id(c: &Connection, user_id: i64, date: &str) -> Option<i64> {
    // Assignment tanggal itu bila ada, selain itu shift bawaan: satu query.
    c.query_row(
        "SELECT COALESCE(
           (SELECT shift_id FROM shift_assignments WHERE user_id=?1 AND date=?2),
           (SELECT shift_id FROM users WHERE id=?1))",
        params![user_id, date],
        |r| r.get::<_, Option<i64>>(0),
    )
    .ok()
    .flatten()
}

fn user_name(c: &Connection, id: i64) -> String {
    c.query_row("SELECT name FROM users WHERE id=?1", params![id], |r| r.get(0))
        .unwrap_or_default()
}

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

const SHIFT_SWAP_SELECT: &str = "SELECT w.id,w.requester_id,w.target_user_id,w.date,
        w.requester_shift_id,w.target_shift_id,w.reason,w.status,
        w.target_responded_at,w.reviewed_by,w.reviewed_at,w.review_note,w.created_at,
        req.name,tgt.name,rs.name,ts.name
     FROM shift_swaps w
     JOIN users req ON req.id=w.requester_id
     JOIN users tgt ON tgt.id=w.target_user_id
     LEFT JOIN shifts rs ON rs.id=w.requester_shift_id
     LEFT JOIN shifts ts ON ts.id=w.target_shift_id";

fn shift_swap_from_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Value> {
    let status = r.get::<_, String>(7)?;
    Ok(json!({
        "id": r.get::<_, i64>(0)?,
        "kind": "shift-swap",
        "requester_id": r.get::<_, i64>(1)?,
        "user_id": r.get::<_, i64>(1)?,
        "requester_name": r.get::<_, String>(13)?,
        "employee_name": r.get::<_, String>(13)?,
        "target_user_id": r.get::<_, i64>(2)?,
        "target_name": r.get::<_, String>(14)?,
        "date": r.get::<_, String>(3)?,
        "requester_shift_id": r.get::<_, Option<i64>>(4)?,
        "requester_shift_name": r.get::<_, Option<String>>(15)?,
        "target_shift_id": r.get::<_, Option<i64>>(5)?,
        "target_shift_name": r.get::<_, Option<String>>(16)?,
        "reason": r.get::<_, String>(6)?,
        "status": status,
        "status_label": status_label(&r.get::<_, String>(7)?),
        "target_responded_at": r.get::<_, Option<String>>(8)?,
        "reviewed_by": r.get::<_, Option<i64>>(9)?,
        "reviewed_at": r.get::<_, Option<String>>(10)?,
        "review_note": r.get::<_, Option<String>>(11)?,
        "created_at": r.get::<_, Option<String>>(12)?,
    }))
}

pub fn shift_swap_json(c: &Connection, id: i64) -> Value {
    c.query_row(
        &format!("{SHIFT_SWAP_SELECT} WHERE w.id=?1"),
        params![id],
        shift_swap_from_row,
    )
    .unwrap_or_else(|_| json!(null))
}

/// Daftar tukar shift satu query; `where_order` potongan SQL internal tetap.
pub fn shift_swaps_json(
    c: &Connection,
    where_order: &str,
    params: &[&dyn rusqlite::ToSql],
) -> Vec<Value> {
    let sql = format!("{SHIFT_SWAP_SELECT} {where_order}");
    match c.prepare_cached(&sql) {
        Ok(mut stmt) => stmt
            .query_map(params, shift_swap_from_row)
            .map(|rows| rows.filter_map(|r| r.ok()).collect())
            .unwrap_or_default(),
        Err(_) => Vec::new(),
    }
}

pub fn create(c: &Connection, requester_id: i64, body: &Value) -> AppResult {
    let target_id = body["target_user_id"]
        .as_i64()
        .or_else(|| body["coworker_id"].as_i64())
        .or_else(|| body["target_id"].as_i64());
    let Some(target_id) = target_id else {
        return Err(err(422, "validation", "Rekan tujuan tukar shift wajib dipilih."));
    };
    let date = body["date"].as_str().unwrap_or_default().trim().to_string();
    let reason = body["reason"].as_str().unwrap_or_default().trim().to_string();
    if target_id == requester_id {
        return Err(err(422, "validation", "Tidak bisa tukar shift dengan diri sendiri."));
    }
    if !clock::valid_date(&date) {
        return Err(err(422, "validation", "Tanggal tukar shift tidak valid."));
    }
    let (today, _, _) = clock::now_wib();
    if date < today {
        return Err(err(422, "validation", "Tanggal tukar shift tidak boleh sudah lewat."));
    }
    let target_exists: bool = c
        .query_row("SELECT COUNT(*) FROM users WHERE id=?1", params![target_id], |r| {
            r.get::<_, i64>(0)
        })
        .map(|n| n > 0)
        .unwrap_or(false);
    if !target_exists {
        return Err(err(404, "not_found", "Rekan tujuan tidak ditemukan."));
    }
    let requester_shift = effective_shift_id(c, requester_id, &date);
    let target_shift = effective_shift_id(c, target_id, &date);
    let (Some(requester_shift), Some(target_shift)) = (requester_shift, target_shift) else {
        return Err(err(422, "validation", "Kedua pihak harus punya shift untuk bertukar."));
    };
    if requester_shift == target_shift {
        return Err(err(422, "validation", "Shift kalian sama pada tanggal itu, tidak perlu ditukar."));
    }
    let duplicate: i64 = c
        .query_row(
            "SELECT COUNT(*) FROM shift_swaps WHERE date=?1
               AND status IN ('pending_target','pending_approval')
               AND ((requester_id=?2 AND target_user_id=?3)
                 OR (requester_id=?3 AND target_user_id=?2))",
            params![date, requester_id, target_id],
            |r| r.get(0),
        )
        .unwrap_or(0);
    if duplicate > 0 {
        return Err(err(409, "duplicate", "Sudah ada pengajuan tukar shift kalian pada tanggal itu."));
    }
    match c.execute(
        "INSERT INTO shift_swaps(requester_id,target_user_id,date,requester_shift_id,
           target_shift_id,reason,status,created_at,updated_at)
         VALUES(?1,?2,?3,?4,?5,?6,'pending_target',datetime('now'),datetime('now'))",
        params![requester_id, target_id, date, requester_shift, target_shift, reason],
    ) {
        Ok(_) => {
            let id = c.last_insert_rowid();
            db::notify(c, target_id, "Permintaan tukar shift",
                &format!("{} meminta tukar shift pada {date}. Buka aplikasi untuk menerima atau menolak.",
                    user_name(c, requester_id)),
                "shift_swap");
            Ok(shift_swap_json(c, id))
        }
        Err(_) => Err(err(500, "server_error", "Pengajuan tukar shift gagal disimpan.")),
    }
}

pub fn respond(c: &Connection, actor_id: i64, id: i64, accept: bool) -> AppResult {
    let row = c.query_row(
        "SELECT requester_id,target_user_id,date,status FROM shift_swaps WHERE id=?1",
        params![id],
        |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?)),
    );
    let Ok((requester_id, target_id, date, status)) = row else {
        return Err(err(404, "not_found", "Pengajuan tukar shift tidak ditemukan."));
    };
    if actor_id != target_id {
        return Err(err(403, "forbidden", "Hanya rekan tujuan yang boleh menanggapi tukar shift ini."));
    }
    if status != "pending_target" {
        return Err(err(409, "already_responded", "Pengajuan tukar shift ini sudah ditanggapi."));
    }
    let new_status = if accept { "pending_approval" } else { "ditolak" };
    let _ = c.execute(
        "UPDATE shift_swaps SET status=?1,target_responded_at=datetime('now'),
         updated_at=datetime('now') WHERE id=?2 AND status='pending_target'",
        params![new_status, id],
    );
    if accept {
        db::notify(c, requester_id, "Tukar shift diterima rekan",
            &format!("Rekan menerima tukar shift {date}. Menunggu persetujuan atasan/admin."),
            "shift_swap");
        notifications::notify_approvers(c, requester_id, "Tukar shift menunggu persetujuan",
            &format!("{} dan {} bertukar shift pada {date}; rekan sudah menerima.",
                user_name(c, requester_id), user_name(c, target_id)),
            "shift_swap", false);
    } else {
        db::notify(c, requester_id, "Tukar shift ditolak rekan",
            &format!("Rekan menolak permintaan tukar shift pada {date}."), "shift_swap");
    }
    Ok(shift_swap_json(c, id))
}

/// Terapkan hasil tukar yang disetujui: assignment per tanggal untuk
/// dua pihak (masing-masing mendapat shift pihak lain).
pub fn apply_approved(c: &Connection, id: i64) {
    let row = c.query_row(
        "SELECT requester_id,target_user_id,date,requester_shift_id,target_shift_id
         FROM shift_swaps WHERE id=?1",
        params![id],
        |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?,
                r.get::<_, Option<i64>>(3)?, r.get::<_, Option<i64>>(4)?)),
    );
    let Ok((requester_id, target_id, date, requester_shift, target_shift)) = row else {
        return;
    };
    for (user_id, shift_id) in [(requester_id, target_shift), (target_id, requester_shift)] {
        if let Some(shift_id) = shift_id {
            let _ = c.execute(
                "INSERT INTO shift_assignments(user_id,date,shift_id,source,swap_id,created_at,updated_at)
                 VALUES(?1,?2,?3,'shift_swap',?4,datetime('now'),datetime('now'))
                 ON CONFLICT(user_id,date) DO UPDATE SET shift_id=excluded.shift_id,
                   source='shift_swap',swap_id=excluded.swap_id,updated_at=datetime('now')",
                params![user_id, date, shift_id, id],
            );
        }
    }
    for user_id in [requester_id, target_id] {
        db::notify(c, user_id, "Tukar shift disetujui",
            &format!("Tukar shift pada {date} disetujui. Shift kamu hari itu mengikuti hasil tukar."),
            "shift_swap");
    }
}
