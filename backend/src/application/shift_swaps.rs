//! Use-case tukar shift: ajukan ke rekan untuk satu tanggal, rekan
//! menerima/menolak, lalu atasan/admin menyetujui. Persetujuan menulis
//! shift_assignments untuk dua pihak pada tanggal itu; dashboard dan
//! check-in memakai assignment tanggal tersebut.

use rusqlite::Connection;

use crate::repositories::{
    Insert, Select, Update, col, now,
    query::{complex_first, complex_get},
};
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
    // Kompleks: COALESCE dua subquery (assignment tanggal itu,
    // selain itu shift bawaan) dalam satu query; builder tidak
    // mendukung subquery berparameter di kolom.
    complex_first(
        c,
        "SELECT COALESCE(
           (SELECT shift_id FROM shift_assignments WHERE user_id=?1 AND date=?2),
           (SELECT shift_id FROM users WHERE id=?1))",
        &[&user_id, &date],
        |r| r.get::<_, Option<i64>>(0),
    )
    .ok()
    .flatten()
}

fn user_name(c: &Connection, id: i64) -> String {
    Select::table("users")
        .columns(vec![col("name")])
        .where_eq("id", id)
        .first(c, |r| r.get(0))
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

/// Presenter satu tukar shift lewat builder; urutan kolom sama
/// persis dengan SHIFT_SWAP_SELECT untuk daftar kompleks di bawah.
fn shift_swap_select() -> Select {
    Select::table("shift_swaps w")
        .columns(vec![
            col("w.id"), col("w.requester_id"), col("w.target_user_id"), col("w.date"),
            col("w.requester_shift_id"), col("w.target_shift_id"), col("w.reason"),
            col("w.status"), col("w.target_responded_at"), col("w.reviewed_by"),
            col("w.reviewed_at"), col("w.review_note"), col("w.created_at"),
            col("req.name"), col("tgt.name"), col("rs.name"), col("ts.name"),
        ])
        .join("JOIN users req ON req.id=w.requester_id")
        .join("JOIN users tgt ON tgt.id=w.target_user_id")
        .join("LEFT JOIN shifts rs ON rs.id=w.requester_shift_id")
        .join("LEFT JOIN shifts ts ON ts.id=w.target_shift_id")
}

pub fn shift_swap_json(c: &Connection, id: i64) -> Value {
    shift_swap_select()
        .where_eq("w.id", id)
        .first(c, shift_swap_from_row)
        .unwrap_or_else(|_| json!(null))
}

/// Daftar tukar shift satu query; `where_order` potongan SQL internal tetap.
pub fn shift_swaps_json(
    c: &Connection,
    where_order: &str,
    params: &[&dyn rusqlite::ToSql],
) -> Vec<Value> {
    // Kompleks: join majemuk empat tabel + fragmen WHERE/ORDER
    // dinamis dari pemanggil (approval/admin, di luar cakupan
    // refactor ini) yang tidak bisa dinyatakan builder.
    let sql = format!("{SHIFT_SWAP_SELECT} {where_order}");
    complex_get(c, &sql, params, shift_swap_from_row)
}

/// Tukar shift milik pengguna (sebagai pengaju atau rekan tujuan).
pub fn shift_swaps_for_user(c: &Connection, user_id: i64) -> Vec<Value> {
    // Kompleks: join majemuk empat tabel + OR dua peran dengan
    // parameter yang sama; builder hanya meng-AND-kan kondisi.
    complex_get(
        c,
        &format!(
            "{SHIFT_SWAP_SELECT} WHERE w.requester_id=?1 OR w.target_user_id=?1
             ORDER BY w.id DESC LIMIT 100"
        ),
        &[&user_id],
        shift_swap_from_row,
    )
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
    let target_exists = Select::table("users")
        .where_eq("id", target_id)
        .exists(c);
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
    // Duplikat dua arah: cek tiap arah lewat builder (OR pasangan
    // tidak bisa dinyatakan builder yang hanya meng-AND-kan).
    let pending_pair = |requester: i64, target: i64| {
        Select::table("shift_swaps")
            .where_eq("date", date.as_str())
            .where_expr("status IN ('pending_target','pending_approval')")
            .where_eq("requester_id", requester)
            .where_eq("target_user_id", target)
            .exists(c)
    };
    if pending_pair(requester_id, target_id) || pending_pair(target_id, requester_id) {
        return Err(err(409, "duplicate", "Sudah ada pengajuan tukar shift kalian pada tanggal itu."));
    }
    match Insert::into("shift_swaps")
        .value("requester_id", requester_id)
        .value("target_user_id", target_id)
        .value("date", date.as_str())
        .value("requester_shift_id", requester_shift)
        .value("target_shift_id", target_shift)
        .value("reason", reason.as_str())
        .value("status", "pending_target")
        .expr("created_at", now())
        .expr("updated_at", now())
        .execute(c)
    {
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
    let row = Select::table("shift_swaps")
        .columns(vec![
            col("requester_id"), col("target_user_id"), col("date"), col("status"),
        ])
        .where_eq("id", id)
        .first(c, |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?))
        });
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
    let _ = Update::table("shift_swaps")
        .set("status", new_status)
        .set_expr("target_responded_at", now())
        .set_expr("updated_at", now())
        .where_eq("id", id)
        .where_eq("status", "pending_target")
        .execute(c);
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
    let row = Select::table("shift_swaps")
        .columns(vec![
            col("requester_id"), col("target_user_id"), col("date"),
            col("requester_shift_id"), col("target_shift_id"),
        ])
        .where_eq("id", id)
        .first(c, |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?,
                r.get::<_, Option<i64>>(3)?, r.get::<_, Option<i64>>(4)?))
        });
    let Ok((requester_id, target_id, date, requester_shift, target_shift)) = row else {
        return;
    };
    for (user_id, shift_id) in [(requester_id, target_shift), (target_id, requester_shift)] {
        if let Some(shift_id) = shift_id {
            let _ = Insert::into("shift_assignments")
                .value("user_id", user_id)
                .value("date", date.as_str())
                .value("shift_id", shift_id)
                .value("source", "shift_swap")
                .value("swap_id", id)
                .expr("created_at", now())
                .expr("updated_at", now())
                .on_conflict(
                    "ON CONFLICT(user_id,date) DO UPDATE SET shift_id=excluded.shift_id,
                     source='shift_swap',swap_id=excluded.swap_id,updated_at=datetime('now')",
                )
                .execute(c);
        }
    }
    for user_id in [requester_id, target_id] {
        db::notify(c, user_id, "Tukar shift disetujui",
            &format!("Tukar shift pada {date} disetujui. Shift kamu hari itu mengikuti hasil tukar."),
            "shift_swap");
    }
}
