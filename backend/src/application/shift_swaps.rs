//! Use-case tukar shift: ajukan ke rekan untuk satu tanggal,
//! rekan menerima/menolak, lalu atasan/admin menyetujui.
//! Persetujuan menulis shift_assignments untuk dua pihak pada
//! tanggal itu; dashboard dan check-in memakai assignment
//! tanggal tersebut. Akses database lewat repository.

use serde_json::{Value, json};

use crate::infrastructure::notifications;
use crate::repositories::{shift_swaps as repo, users};
use crate::services::{clock, db};

pub type AppResult = Result<Value, (u16, Value)>;

pub fn err(status: u16, code: &str, message: &str) -> (u16, Value) {
    (
        status,
        json!({"message": message, "code": code, "reason": code}),
    )
}

/// Shift efektif pengguna pada tanggal: assignment tukar shift
/// bila ada, selain itu shift bawaan pengguna.
pub async fn effective_shift_id(user_id: i64, date: &str) -> Option<i64> {
    repo::effective_shift_id(user_id, date).await
}

pub fn status_label(status: &str) -> &'static str {
    repo::status_label(status)
}

pub async fn shift_swap_json(id: i64) -> Value {
    repo::shift_swap_json(id).await
}

pub async fn shift_swaps_for_user(user_id: i64) -> Vec<Value> {
    repo::shift_swaps_for_user(user_id).await
}

pub async fn create(requester_id: i64, body: &Value) -> AppResult {
    // Alias tujuan Android/dashboard wajib konsisten.
    let targets: Vec<i64> = ["target_user_id", "coworker_id", "target_id", "colleague_id"]
        .iter()
        .filter_map(|key| body[key].as_i64())
        .collect();
    if targets.iter().any(|id| *id != targets[0]) {
        return Err(err(
            422,
            "validation",
            "Rekan tujuan dikirim dengan nilai berbeda di field alias.",
        ));
    }
    let Some(target_id) = targets.first().copied() else {
        return Err(err(
            422,
            "validation",
            "Rekan tujuan tukar shift wajib dipilih.",
        ));
    };
    let dates: Vec<&str> = ["date", "swap_date"]
        .iter()
        .filter_map(|key| body[key].as_str())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .collect();
    if dates.iter().any(|value| *value != dates[0]) {
        return Err(err(
            422,
            "validation",
            "Tanggal tukar shift dikirim dengan nilai berbeda di field alias.",
        ));
    }
    let date = dates.first().copied().unwrap_or_default().to_string();
    let reason = body["reason"]
        .as_str()
        .unwrap_or_default()
        .trim()
        .to_string();
    if reason.chars().count() < 3 || reason.chars().count() > 1000 {
        return Err(err(
            422,
            "validation",
            "Alasan tukar shift wajib diisi (3-1000 karakter).",
        ));
    }
    if target_id == requester_id {
        return Err(err(
            422,
            "validation",
            "Tidak bisa tukar shift dengan diri sendiri.",
        ));
    }
    if !clock::valid_date(&date) {
        return Err(err(422, "validation", "Tanggal tukar shift tidak valid."));
    }
    let (today, _, _) = clock::now_wib();
    if date < today {
        return Err(err(
            422,
            "validation",
            "Tanggal tukar shift tidak boleh sudah lewat.",
        ));
    }
    if !repo::target_approved(target_id).await {
        return Err(err(
            422,
            "validation",
            "Rekan tujuan tidak ditemukan atau akunnya belum disetujui.",
        ));
    }
    let requester_shift = effective_shift_id(requester_id, &date).await;
    let target_shift = effective_shift_id(target_id, &date).await;
    let (Some(requester_shift), Some(target_shift)) = (requester_shift, target_shift) else {
        return Err(err(
            422,
            "validation",
            "Kedua pihak harus punya shift untuk bertukar.",
        ));
    };
    if requester_shift == target_shift {
        return Err(err(
            422,
            "validation",
            "Shift kalian sama pada tanggal itu, tidak perlu ditukar.",
        ));
    }
    if repo::pending_pair_exists(requester_id, target_id, &date).await {
        return Err(err(
            409,
            "duplicate",
            "Sudah ada pengajuan tukar shift kalian pada tanggal itu.",
        ));
    }
    match repo::insert_shift_swap(&repo::NewShiftSwap {
        requester_id,
        target_user_id: target_id,
        date: &date,
        requester_shift_id: requester_shift,
        target_shift_id: target_shift,
        reason: &reason,
    })
    .await
    {
        Some(id) => {
            db::notify(target_id, "Permintaan tukar shift",
                &format!("{} meminta tukar shift pada {date}. Buka aplikasi untuk menerima atau menolak.",
                    users::user_name(requester_id).await),
                "shift_swap").await;
            Ok(shift_swap_json(id).await)
        }
        None => Err(err(
            500,
            "server_error",
            "Pengajuan tukar shift gagal disimpan.",
        )),
    }
}

pub async fn respond(actor_id: i64, id: i64, accept: bool) -> AppResult {
    let Some((requester_id, target_id, date, status)) = repo::shift_swap_parties(id).await else {
        return Err(err(
            404,
            "not_found",
            "Pengajuan tukar shift tidak ditemukan.",
        ));
    };
    if actor_id != target_id {
        return Err(err(
            403,
            "forbidden",
            "Hanya rekan tujuan yang boleh menanggapi tukar shift ini.",
        ));
    }
    if status != "pending_target" {
        return Err(err(
            409,
            "already_responded",
            "Pengajuan tukar shift ini sudah ditanggapi.",
        ));
    }
    let new_status = if accept {
        "pending_approval"
    } else {
        "ditolak"
    };
    repo::respond_shift_swap(id, new_status).await;
    if accept {
        // Alur bertingkat dimulai sesudah rekan menerima.
        let _ = crate::application::workflow::start("shift-swap", id, requester_id, None, None)
            .await;
        db::notify(requester_id, "Tukar shift diterima rekan",
            &format!("Rekan menerima tukar shift {date}. Menunggu persetujuan atasan/admin."),
            "shift_swap",
        )
        .await;
        notifications::notify_approvers(
            requester_id,
            "Tukar shift menunggu persetujuan",
            &format!(
                "{} dan {} bertukar shift pada {date}; rekan sudah menerima.",
                users::user_name(requester_id).await,
                users::user_name(target_id).await
            ),
            "shift_swap",
            false,
        )
        .await;
    } else {
        db::notify(
            requester_id,
            "Tukar shift ditolak rekan",
            &format!("Rekan menolak permintaan tukar shift pada {date}."),
            "shift_swap",
        )
        .await;
    }
    Ok(shift_swap_json(id).await)
}

/// Terapkan hasil tukar yang disetujui: assignment per tanggal
/// untuk dua pihak (masing-masing mendapat shift pihak lain).
pub async fn apply_approved(id: i64) {
    let Some((requester_id, target_id, date, requester_shift, target_shift)) =
        repo::shift_swap_apply_row(id).await
    else {
        return;
    };
    for (user_id, shift_id) in [(requester_id, target_shift), (target_id, requester_shift)] {
        if let Some(shift_id) = shift_id {
            repo::upsert_assignment(user_id, &date, shift_id, id).await;
        }
    }
    for user_id in [requester_id, target_id] {
        db::notify(
            user_id,
            "Tukar shift disetujui",
            &format!(
                "Tukar shift pada {date} disetujui. Shift kamu hari itu mengikuti hasil tukar."
            ),
            "shift_swap",
        )
        .await;
    }
}
