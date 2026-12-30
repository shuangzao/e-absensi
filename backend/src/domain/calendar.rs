//! Kalender murni: tanggal sipil, hari dalam seminggu, dan parsing
//! timestamp klien (mode offline) tanpa dependensi eksternal.

/// Hari sejak 1970-01-01 untuk tanggal sipil (algoritma Hinnant).
pub fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let mp = if m > 2 { m - 3 } else { m + 9 } as u64;
    let doy = (153 * mp + 2) / 5 + d as u64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe as i64 - 719_468
}

pub fn civil_from_days(z: i64) -> (i64, u32, u32) {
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

pub fn days_in_month(y: i64, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

/// Parse "YYYY-MM-DD" yang benar-benar ada di kalender.
/// Mengembalikan (tahun, bulan, hari, hari-sejak-epoch).
pub fn parse_date(s: &str) -> Option<(i64, u32, u32, i64)> {
    let p: Vec<&str> = s.trim().split('-').collect();
    if p.len() != 3 || p[0].len() != 4 || p[1].len() != 2 || p[2].len() != 2 {
        return None;
    }
    let y: i64 = p[0].parse().ok()?;
    let m: u32 = p[1].parse().ok()?;
    let d: u32 = p[2].parse().ok()?;
    if !(2000..=2100).contains(&y) || !(1..=12).contains(&m) || d < 1 || d > days_in_month(y, m) {
        return None;
    }
    Some((y, m, d, days_from_civil(y, m, d)))
}

pub fn format_date(days: i64) -> String {
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02}")
}

pub fn add_days(date: &str, n: i64) -> Option<String> {
    parse_date(date).map(|(_, _, _, days)| format_date(days + n))
}

/// 0=Senin .. 6=Minggu.
pub fn weekday_mon0(days: i64) -> i64 {
    // 1970-01-01 (days=0) adalah Kamis (=3 pada skala Senin=0).
    (days + 3).rem_euclid(7)
}

pub fn is_weekend(date: &str) -> bool {
    parse_date(date).map(|(_, _, _, days)| weekday_mon0(days) >= 5).unwrap_or(false)
}

pub fn is_workday(date: &str) -> bool {
    parse_date(date).map(|(_, _, _, days)| weekday_mon0(days) < 5).unwrap_or(false)
}

/// Semua tanggal "YYYY-MM-DD" dalam bulan "YYYY-MM".
pub fn month_dates(month: &str) -> Vec<String> {
    let p: Vec<&str> = month.trim().split('-').collect();
    if p.len() != 2 {
        return Vec::new();
    }
    let (Ok(y), Ok(m)) = (p[0].parse::<i64>(), p[1].parse::<u32>()) else {
        return Vec::new();
    };
    if !(1..=12).contains(&m) {
        return Vec::new();
    }
    (1..=days_in_month(y, m)).map(|d| format!("{y:04}-{m:02}-{d:02}")).collect()
}

/// (tanggal, menit sejak tengah malam, "HH:MM:SS") WIB dari unix detik.
pub fn wib_from_unix(unix: i64) -> (String, i64, String) {
    let t = unix + 7 * 3600;
    let days = t.div_euclid(86_400);
    let secs = t.rem_euclid(86_400);
    (
        format_date(days),
        secs / 60,
        format!("{:02}:{:02}:{:02}", secs / 3600, (secs % 3600) / 60, secs % 60),
    )
}

/// Parse waktu kejadian klien menjadi unix detik. Menerima:
/// - angka/teks epoch detik atau milidetik,
/// - ISO "YYYY-MM-DD[T ]HH:MM[:SS][Z|+07:00|-05:00]" (tanpa zona = WIB).
pub fn parse_recorded_at(raw: &str) -> Option<i64> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    if let Ok(n) = s.parse::<i64>() {
        return Some(if n.abs() >= 100_000_000_000 { n / 1000 } else { n });
    }
    let (date_part, rest) = s.split_once(['T', ' '])?;
    let (_, _, _, days) = parse_date(date_part)?;
    let rest = rest.trim();
    // Pisahkan zona waktu di ekor: Z, +HH:MM, -HH:MM, +HHMM.
    let (time_part, offset_secs) = if let Some(t) = rest.strip_suffix(['Z', 'z']) {
        (t, 0i64)
    } else if let Some(idx) = rest.rfind(['+', '-']) {
        if idx == 0 {
            return None;
        }
        let (t, zone) = rest.split_at(idx);
        let sign = if zone.starts_with('-') { -1 } else { 1 };
        let zone = zone[1..].replace(':', "");
        if zone.len() != 4 || !zone.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        let zh: i64 = zone[..2].parse().ok()?;
        let zm: i64 = zone[2..].parse().ok()?;
        if zh > 14 || zm >= 60 {
            return None;
        }
        (t, sign * (zh * 3600 + zm * 60))
    } else {
        (rest, 7 * 3600) // tanpa zona dianggap WIB
    };
    let tp: Vec<&str> = time_part.split(':').collect();
    if tp.len() < 2 || tp.len() > 3 {
        return None;
    }
    let h: i64 = tp[0].parse().ok()?;
    let min: i64 = tp[1].parse().ok()?;
    let sec: i64 = if tp.len() == 3 {
        // Buang pecahan detik bila ada.
        tp[2].split('.').next()?.parse().ok()?
    } else {
        0
    };
    if !(0..24).contains(&h) || !(0..60).contains(&min) || !(0..60).contains(&sec) {
        return None;
    }
    Some(days * 86_400 + h * 3600 + min * 60 + sec - offset_secs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weekday_dan_weekend() {
        // 2026-12-28 Senin, 2027-01-02 Sabtu, 2027-01-03 Minggu.
        assert_eq!(weekday_mon0(parse_date("2026-12-28").unwrap().3), 0);
        assert!(is_weekend("2027-01-02"));
        assert!(is_weekend("2027-01-03"));
        assert!(is_workday("2026-12-30"));
    }

    #[test]
    fn tanggal_tidak_nyata_ditolak() {
        assert!(parse_date("2027-02-29").is_none());
        assert!(parse_date("2028-02-29").is_some());
        assert_eq!(add_days("2026-12-31", 1).unwrap(), "2027-01-01");
        assert_eq!(month_dates("2027-02").len(), 28);
    }

    #[test]
    fn parse_recorded_at_varian() {
        // 2026-12-30 08:05 WIB = 01:05 UTC.
        let a = parse_recorded_at("2026-12-30T08:05:00+07:00").unwrap();
        let b = parse_recorded_at("2026-12-30 08:05:00").unwrap();
        let c = parse_recorded_at("2026-12-30T01:05:00Z").unwrap();
        assert_eq!(a, b);
        assert_eq!(a, c);
        assert_eq!(wib_from_unix(a).0, "2026-12-30");
        assert_eq!(wib_from_unix(a).1, 8 * 60 + 5);
        assert_eq!(parse_recorded_at(&format!("{}", a * 1000)).unwrap(), a);
        assert!(parse_recorded_at("bukan-tanggal").is_none());
    }
}
