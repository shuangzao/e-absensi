//! Kebijakan absen di luar jam kerja.
//!
//! - Check-in terlalu awal (lebih dari `EARLY_GRACE_MINUTES` sebelum
//!   jam mulai shift), jauh sesudah jam pulang + grace, pada hari
//!   libur, atau akhir pekan = di luar jam kerja: wajib alasan +
//!   selfie + lokasi (selfie/lokasi memang selalu wajib), dan
//!   absensinya tidak final (approval_status pending) sampai
//!   atasan/admin menyetujui.
//! - Check-out lewat jam pulang + `CHECKOUT_GRACE_MINUTES` = di luar
//!   jam kerja: wajib alasan, dan menit luar jamnya menjadi pengajuan
//!   lembur pending (source=outside_hours) dengan bukti selfie/lokasi.
//! - Hari libur/akhir pekan: seluruh menit kerja bersih adalah menit
//!   luar jam. Hari kerja: menit yang benar-benar dikerjakan sebelum
//!   batas awal (mulai-grace) ditambah menit sesudah batas pulang
//!   (selesai+grace), dibatasi menit kerja bersih.

pub const EARLY_GRACE_MINUTES: i64 = 60;
pub const CHECKOUT_GRACE_MINUTES: i64 = 30;

/// Jendela shift dalam menit absolut relatif tengah malam tanggal
/// absensi. Shift malam (selesai <= mulai) yang check-in dini hari
/// dianggap kelanjutan shift yang mulai kemarin malam.
pub fn shift_window(start_min: i64, end_min: i64, check_in_min: i64) -> (i64, i64) {
    if end_min <= start_min {
        if check_in_min < end_min {
            (start_min - 24 * 60, end_min)
        } else {
            (start_min, end_min + 24 * 60)
        }
    } else {
        (start_min, end_min)
    }
}

/// Menit absolut check-out: sesudah tengah malam = +24 jam.
pub fn checkout_abs(check_in_min: i64, check_out_min: i64) -> i64 {
    if check_out_min < check_in_min {
        check_out_min + 24 * 60
    } else {
        check_out_min
    }
}

/// Jenis luar-jam saat check-in, bila ada.
pub fn check_in_outside_kind(
    is_holiday: bool,
    is_weekend: bool,
    check_in_min: i64,
    window: (i64, i64),
) -> Option<&'static str> {
    if is_holiday {
        return Some("holiday");
    }
    if is_weekend {
        return Some("weekend");
    }
    if check_in_min < window.0 - EARLY_GRACE_MINUTES {
        return Some("early");
    }
    if check_in_min > window.1 + CHECKOUT_GRACE_MINUTES {
        return Some("after_hours");
    }
    None
}

pub fn is_checkout_outside(check_out_abs: i64, window: (i64, i64)) -> bool {
    check_out_abs > window.1 + CHECKOUT_GRACE_MINUTES
}

/// Menit luar jam yang benar-benar dikerjakan.
pub fn outside_minutes(
    is_holiday: bool,
    is_weekend: bool,
    check_in_min: i64,
    check_out_abs: i64,
    work_minutes: i64,
    window: (i64, i64),
) -> i64 {
    if work_minutes <= 0 {
        return 0;
    }
    if is_holiday || is_weekend {
        return work_minutes;
    }
    let early_boundary = window.0 - EARLY_GRACE_MINUTES;
    let early_worked = (check_out_abs.min(early_boundary) - check_in_min).max(0);
    let late_worked = (check_out_abs - (window.1 + CHECKOUT_GRACE_MINUTES)).max(0);
    (early_worked + late_worked).min(work_minutes)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Shift pagi 08:00-17:00.
    const PAGI: (i64, i64) = (8 * 60, 17 * 60);

    #[test]
    fn check_in_terlalu_awal_libur_weekend() {
        assert_eq!(check_in_outside_kind(false, false, 6 * 60, PAGI), Some("early"));
        assert_eq!(check_in_outside_kind(false, false, 7 * 60 + 30, PAGI), None);
        assert_eq!(check_in_outside_kind(false, false, 20 * 60, PAGI), Some("after_hours"));
        assert_eq!(check_in_outside_kind(false, false, 17 * 60 + 20, PAGI), None);
        assert_eq!(check_in_outside_kind(true, false, 8 * 60, PAGI), Some("holiday"));
        assert_eq!(check_in_outside_kind(false, true, 8 * 60, PAGI), Some("weekend"));
    }

    #[test]
    fn menit_luar_jam_pulang_terlambat() {
        // Masuk 08:00, pulang 19:00, grace 30 -> 90 menit luar jam.
        let out = checkout_abs(8 * 60, 19 * 60);
        assert!(is_checkout_outside(out, PAGI));
        assert_eq!(outside_minutes(false, false, 8 * 60, out, 600, PAGI), 90);
        // Pulang 17:20 masih dalam grace.
        let out = checkout_abs(8 * 60, 17 * 60 + 20);
        assert!(!is_checkout_outside(out, PAGI));
        assert_eq!(outside_minutes(false, false, 8 * 60, out, 560, PAGI), 0);
    }

    #[test]
    fn menit_luar_jam_masuk_awal_dibatasi_kerja_nyata() {
        // Masuk 05:00 (batas awal 07:00), pulang 17:00 -> 120 menit.
        let out = checkout_abs(5 * 60, 17 * 60);
        assert_eq!(outside_minutes(false, false, 5 * 60, out, 660, PAGI), 120);
        // Masuk 05:00 pulang 05:10 -> hanya 10 menit yang dikerjakan.
        let out = checkout_abs(5 * 60, 5 * 60 + 10);
        assert_eq!(outside_minutes(false, false, 5 * 60, out, 10, PAGI), 10);
    }

    #[test]
    fn libur_seluruh_kerja_luar_jam_dan_shift_malam() {
        let out = checkout_abs(8 * 60, 12 * 60);
        assert_eq!(outside_minutes(true, false, 8 * 60, out, 240, PAGI), 240);
        // Shift malam 21:00-05:00, masuk 21:00 pulang 06:00 -> 30 menit
        // sesudah batas 05:30.
        let window = shift_window(21 * 60, 5 * 60, 21 * 60);
        assert_eq!(window, (21 * 60, 29 * 60));
        let out = checkout_abs(21 * 60, 6 * 60);
        assert_eq!(outside_minutes(false, false, 21 * 60, out, 480, window), 30);
        // Check-in dini hari 01:00 pada shift malam bukan "terlalu awal".
        let window = shift_window(21 * 60, 5 * 60, 60);
        assert_eq!(check_in_outside_kind(false, false, 60, window), None);
    }
}
