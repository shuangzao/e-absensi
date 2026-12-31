//! Otorisasi approval: owner/HR memutuskan semua pengajuan; atasan
//! hanya bawahan langsungnya (users.supervisor_id); ganti wajah
//! hanya owner/HR.

use crate::domain::rbac::Role;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApprovalKind {
    Attendance,
    Leave,
    Overtime,
    ShiftSwap,
    FaceChange,
}

impl ApprovalKind {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_lowercase().as_str() {
            "attendance" | "absensi" | "absen" => Some(Self::Attendance),
            "leave" | "izin" | "cuti" => Some(Self::Leave),
            "overtime" | "lembur" => Some(Self::Overtime),
            "shift-swap" | "shift_swap" | "shiftswap" | "tukar-shift" => Some(Self::ShiftSwap),
            "face-change" | "face_change" | "facechange" | "ganti-wajah" => Some(Self::FaceChange),
            _ => None,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Attendance => "attendance",
            Self::Leave => "leave",
            Self::Overtime => "overtime",
            Self::ShiftSwap => "shift-swap",
            Self::FaceChange => "face-change",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Attendance => "absensi luar jam",
            Self::Leave => "izin/cuti",
            Self::Overtime => "lembur",
            Self::ShiftSwap => "tukar shift",
            Self::FaceChange => "ganti wajah",
        }
    }
}

/// Bolehkan aktor memutuskan pengajuan milik `owner_id` yang atasannya
/// `owner_supervisor_id`? Admin: semua. Selain itu hanya atasan
/// langsung pemilik, dan tidak pernah untuk ganti wajah.
pub fn can_review(
    actor_role: &str,
    actor_id: i64,
    owner_id: i64,
    owner_supervisor_id: Option<i64>,
    kind: ApprovalKind,
) -> bool {
    if Role::parse(actor_role).can_approve_any() {
        return true;
    }
    if kind == ApprovalKind::FaceChange {
        return false;
    }
    actor_id != owner_id && owner_supervisor_id == Some(actor_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atasan_hanya_bawahan_langsung() {
        // Atasan id=2, bawahan id=3 (supervisor 2), orang lain id=4 (supervisor 9).
        assert!(can_review("atasan", 2, 3, Some(2), ApprovalKind::Leave));
        assert!(!can_review("atasan", 2, 4, Some(9), ApprovalKind::Leave));
        assert!(!can_review("atasan", 2, 2, Some(2), ApprovalKind::Leave));
        assert!(!can_review(
            "karyawan",
            5,
            3,
            Some(2),
            ApprovalKind::Overtime
        ));
    }

    #[test]
    fn ganti_wajah_admin_saja_admin_semua() {
        assert!(!can_review(
            "atasan",
            2,
            3,
            Some(2),
            ApprovalKind::FaceChange
        ));
        assert!(can_review("admin", 1, 3, Some(2), ApprovalKind::FaceChange));
        assert!(can_review("admin", 1, 4, None, ApprovalKind::ShiftSwap));
    }
}
