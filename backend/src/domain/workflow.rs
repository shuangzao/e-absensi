//! Workflow persetujuan bertingkat: aturan murni tanpa DB/HTTP.
//!
//! Satu definisi per jenis pengajuan berisi langkah-langkah
//! peninjau. Mode `sequential`: langkah berjalan berurutan, hanya
//! langkah aktif yang boleh diputuskan. `parallel_all`: semua
//! langkah aktif bersamaan dan semuanya harus menyetujui.
//! `parallel_any`: satu persetujuan cukup. Penolakan di langkah
//! mana pun menghentikan alur (pengajuan ditolak final).
//!
//! Langkah boleh bersyarat: hanya ikut alur bila nominal pengajuan
//! >= `condition_min_amount` dan/atau lama hari >=
//! `condition_min_days` (mis. reimbursement >= Rp5 juta wajib
//! sampai Owner). Langkah yang peninjau-nya tidak ter-resolve
//! (atasan kosong, peninjau = pemohon sendiri, tidak ada pemegang
//! role selain pemohon) dilewati saat alur dimulai agar pengajuan
//! tidak pernah macet tanpa peninjau.

/// Jenis pengajuan yang memakai workflow bertingkat.
pub const KINDS: [(&str, &str); 7] = [
    ("leave", "Izin / Cuti"),
    ("overtime", "Lembur"),
    ("wfh", "WFH"),
    ("reimbursement", "Reimbursement"),
    ("attendance", "Absensi luar jam"),
    ("shift-swap", "Tukar shift"),
    ("overtime-session", "Absen lembur"),
];

pub fn normalize_kind(raw: &str) -> Option<&'static str> {
    match raw.trim().to_lowercase().as_str() {
        "leave" | "izin" | "cuti" | "leave_requests" => Some("leave"),
        "overtime" | "lembur" | "overtimes" => Some("overtime"),
        "wfh" | "wfh_requests" => Some("wfh"),
        "reimbursement" | "reimbursements" => Some("reimbursement"),
        "attendance" | "absensi" | "attendances" => Some("attendance"),
        "shift-swap" | "shift_swap" | "shift_swaps" | "tukar-shift" => Some("shift-swap"),
        "overtime-session" | "overtime_session" | "overtime_sessions" | "absen-lembur" => {
            Some("overtime-session")
        }
        _ => None,
    }
}

pub fn kind_label(kind: &str) -> &'static str {
    KINDS
        .iter()
        .find(|(k, _)| *k == kind)
        .map(|(_, label)| *label)
        .unwrap_or("Pengajuan")
}

pub fn normalize_mode(raw: &str) -> Option<&'static str> {
    match raw.trim().to_lowercase().as_str() {
        "sequential" | "berurutan" => Some("sequential"),
        "parallel_all" | "paralel_semua" => Some("parallel_all"),
        "parallel_any" | "paralel_satu" => Some("parallel_any"),
        _ => None,
    }
}

pub fn mode_label(mode: &str) -> &'static str {
    match mode {
        "parallel_all" => "Paralel — semua harus menyetujui",
        "parallel_any" => "Paralel — satu persetujuan cukup",
        _ => "Berurutan bertingkat",
    }
}

pub fn normalize_approver_type(raw: &str) -> Option<&'static str> {
    match raw.trim().to_lowercase().as_str() {
        "supervisor" | "atasan_langsung" | "direct_supervisor" => Some("supervisor"),
        "division_head" | "kepala_divisi" => Some("division_head"),
        "role" | "peran" => Some("role"),
        "user" | "karyawan" | "specific_user" => Some("user"),
        _ => None,
    }
}

pub fn approver_type_label(kind: &str) -> &'static str {
    match kind {
        "division_head" => "Kepala divisi pemohon",
        "role" => "Peran tertentu",
        "user" => "Karyawan tertentu",
        _ => "Atasan langsung pemohon",
    }
}

/// Syarat langkah ikut alur untuk satu pengajuan.
pub fn step_applies(
    condition_min_amount: Option<i64>,
    condition_min_days: Option<i64>,
    amount: Option<i64>,
    days: Option<i64>,
) -> bool {
    if let Some(min) = condition_min_amount {
        if amount.unwrap_or(0) < min {
            return false;
        }
    }
    if let Some(min) = condition_min_days {
        if days.unwrap_or(0) < min {
            return false;
        }
    }
    true
}

/// Hasil satu keputusan terhadap keseluruhan alur.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlowOutcome {
    /// Masih ada langkah menunggu; pengajuan tetap pending.
    Advanced,
    /// Semua syarat persetujuan terpenuhi; pengajuan final disetujui.
    FinalApproved,
    /// Ditolak di satu langkah; pengajuan final ditolak.
    FinalRejected,
}

/// Tentukan hasil alur sesudah satu langkah diputuskan.
/// `approved`/`pending` = jumlah langkah berstatus itu SESUDAH
/// keputusan ini dicatat (langkah yang baru diputuskan sudah
/// termasuk di `approved` bila menyetujui).
pub fn outcome(mode: &str, approve: bool, approved: usize, pending: usize) -> FlowOutcome {
    if !approve {
        return FlowOutcome::FinalRejected;
    }
    match mode {
        "parallel_any" => {
            if approved >= 1 {
                FlowOutcome::FinalApproved
            } else {
                FlowOutcome::Advanced
            }
        }
        _ => {
            if pending == 0 {
                FlowOutcome::FinalApproved
            } else {
                FlowOutcome::Advanced
            }
        }
    }
}

/// Label manusiawi tahap alur untuk mobile/dashboard, mis.
/// "Tahap 1 dari 2 · Menunggu HR".
pub fn workflow_label(
    status: &str,
    current_position: i64,
    total_steps: i64,
    waiting: &str,
) -> String {
    match status {
        "approved" => format!("Selesai · {total_steps} tahap disetujui"),
        "rejected" => "Ditolak di alur persetujuan".to_string(),
        "cancelled" => "Alur persetujuan dibatalkan".to_string(),
        _ => {
            if waiting.is_empty() {
                format!("Tahap {current_position} dari {total_steps}")
            } else {
                format!("Tahap {current_position} dari {total_steps} · Menunggu {waiting}")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jenis_dan_mode_dinormalisasi() {
        assert_eq!(normalize_kind("Cuti"), Some("leave"));
        assert_eq!(normalize_kind("shift_swap"), Some("shift-swap"));
        assert_eq!(normalize_kind("face-change"), None);
        assert_eq!(normalize_mode("parallel_any"), Some("parallel_any"));
        assert_eq!(normalize_mode("acak"), None);
        assert_eq!(kind_label("wfh"), "WFH");
    }

    #[test]
    fn syarat_nominal_dan_hari() {
        // Langkah Owner hanya untuk reimbursement >= Rp5 juta.
        assert!(!step_applies(Some(5_000_000), None, Some(4_999_999), None));
        assert!(step_applies(Some(5_000_000), None, Some(5_000_000), None));
        // Langkah Manajer hanya cuti >= 3 hari.
        assert!(!step_applies(None, Some(3), None, Some(2)));
        assert!(step_applies(None, Some(3), None, Some(3)));
        assert!(step_applies(None, None, None, None));
    }

    #[test]
    fn hasil_alur_per_mode() {
        // Berurutan: tahap 1 setuju, masih 1 menunggu -> lanjut.
        assert_eq!(outcome("sequential", true, 1, 1), FlowOutcome::Advanced);
        assert_eq!(
            outcome("sequential", true, 2, 0),
            FlowOutcome::FinalApproved
        );
        // Paralel semua: sama seperti berurutan soal kelengkapan.
        assert_eq!(outcome("parallel_all", true, 1, 2), FlowOutcome::Advanced);
        assert_eq!(
            outcome("parallel_all", true, 3, 0),
            FlowOutcome::FinalApproved
        );
        // Paralel satu: persetujuan pertama langsung final.
        assert_eq!(
            outcome("parallel_any", true, 1, 2),
            FlowOutcome::FinalApproved
        );
        // Tolak di mana pun = final ditolak, semua mode.
        for mode in ["sequential", "parallel_all", "parallel_any"] {
            assert_eq!(outcome(mode, false, 1, 1), FlowOutcome::FinalRejected);
        }
    }

    #[test]
    fn label_tahap_manusiawi() {
        assert_eq!(
            workflow_label("pending", 1, 2, "HR"),
            "Tahap 1 dari 2 · Menunggu HR"
        );
        assert_eq!(
            workflow_label("approved", 2, 2, ""),
            "Selesai · 2 tahap disetujui"
        );
    }
}
