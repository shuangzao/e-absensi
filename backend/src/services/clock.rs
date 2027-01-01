//! Waktu WIB (UTC+7) tanpa dependensi kalender eksternal.

use std::time::{SystemTime, UNIX_EPOCH};

pub fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// (tanggal "YYYY-MM-DD", menit sejak tengah malam, "HH:MM:SS") dalam WIB.
pub fn now_wib() -> (String, i64, String) {
    let t = now_unix() + 7 * 3600;
    let days = t.div_euclid(86_400);
    let secs = t.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    (
        format!("{y:04}-{m:02}-{d:02}"),
        secs / 60,
        format!("{:02}:{:02}:{:02}", secs / 3600, (secs % 3600) / 60, secs % 60),
    )
}

/// Timestamp UTC "YYYY-MM-DD HH:MM:SS" — format yang sama dengan
/// `datetime('now')` SQLite yang selama ini tersimpan di kolom
/// created_at/updated_at/reviewed_at/expires_at dan terkirim ke
/// klien. Query builder menulis string ini apa adanya agar format
/// data lama dan JSON tidak berubah.
pub fn format_unix_utc(unix: i64) -> String {
    let days = unix.div_euclid(86_400);
    let secs = unix.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    format!(
        "{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}",
        secs / 3600,
        (secs % 3600) / 60,
        secs % 60
    )
}

pub fn now_utc_string() -> String {
    format_unix_utc(now_unix())
}

pub fn month_wib() -> String {
    now_wib().0[..7].to_string()
}

/// "HH:MM" -> menit sejak tengah malam.
pub fn parse_hhmm(s: &str) -> Option<i64> {
    let (h, m) = s.trim().split_once(':')?;
    let h: i64 = h.parse().ok()?;
    let m: i64 = m.get(..2)?.parse().ok()?;
    if (0..24).contains(&h) && (0..60).contains(&m) {
        Some(h * 60 + m)
    } else {
        None
    }
}

/// Validasi tanggal "YYYY-MM-DD" yang benar-benar ada di kalender.
pub fn valid_date(s: &str) -> bool {
    crate::domain::calendar::parse_date(s).is_some()
}

/// "YYYY-MM" -> (tanggal awal bulan, tanggal awal bulan berikut)
/// untuk filter rentang yang memakai indeks tanggal.
pub fn month_range(month: &str) -> (String, String) {
    let year: i64 = month.get(..4).and_then(|v| v.parse().ok()).unwrap_or(2000);
    let mon: i64 = month.get(5..7).and_then(|v| v.parse().ok()).unwrap_or(1);
    let (next_year, next_mon) = if mon >= 12 { (year + 1, 1) } else { (year, mon + 1) };
    (
        format!("{year:04}-{mon:02}-01"),
        format!("{next_year:04}-{next_mon:02}-01"),
    )
}

pub fn valid_month(s: &str) -> bool {
    let p: Vec<&str> = s.split('-').collect();
    p.len() == 2
        && p[0].len() == 4
        && p[1].len() == 2
        && p[0].parse::<i64>().map(|y| (2000..=2100).contains(&y)).unwrap_or(false)
        && p[1].parse::<u32>().map(|m| (1..=12).contains(&m)).unwrap_or(false)
}

/// Durasi menit -> teks manusia: "37 menit", "5 jam 37 menit", "5 jam",
/// total panjang "2 hari 3 jam 5 menit" (bagian nol dihilangkan).
pub fn duration_text(minutes: i64) -> String {
    if minutes < 60 {
        return format!("{minutes} menit");
    }
    let d = minutes / 1440;
    let h = (minutes % 1440) / 60;
    let m = minutes % 60;
    let mut parts = Vec::new();
    if d > 0 { parts.push(format!("{d} hari")); }
    if h > 0 { parts.push(format!("{h} jam")); }
    if m > 0 { parts.push(format!("{m} menit")); }
    parts.join(" ")
}

#[cfg(test)]
mod duration_tests {
    use super::duration_text;
    #[test]
    fn durasi_manusiawi() {
        assert_eq!(duration_text(37), "37 menit");
        assert_eq!(duration_text(337), "5 jam 37 menit");
        assert_eq!(duration_text(300), "5 jam");
        assert_eq!(duration_text(1500), "1 hari 1 jam");
    }
}
