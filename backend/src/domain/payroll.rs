//! Tarif lembur: upah sejam = gaji pokok / pembagi (bawaan 173).
//! Jam pertama dibayar `first_multiplier` (1,5x), jam berikutnya
//! `next_multiplier` (2x) — pola umum PP 35/2021. Nilai pembagi dan
//! pengali dapat diubah admin (tabel app_settings); setiap pengajuan
//! lembur menyimpan snapshot breakdown-nya sendiri.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OvertimeRates {
    pub divisor: f64,
    pub first_multiplier: f64,
    pub next_multiplier: f64,
}

impl Default for OvertimeRates {
    fn default() -> Self {
        Self { divisor: 173.0, first_multiplier: 1.5, next_multiplier: 2.0 }
    }
}

impl OvertimeRates {
    pub fn is_valid(&self) -> bool {
        self.divisor.is_finite()
            && self.divisor > 0.0
            && self.divisor <= 100_000.0
            && self.first_multiplier.is_finite()
            && (0.0..=20.0).contains(&self.first_multiplier)
            && self.next_multiplier.is_finite()
            && (0.0..=20.0).contains(&self.next_multiplier)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OvertimeBreakdown {
    pub base_salary: i64,
    pub rates: OvertimeRates,
    pub hourly_rate: f64,
    pub hours: f64,
    pub first_hours: f64,
    pub next_hours: f64,
    pub first_amount: i64,
    pub next_amount: i64,
    pub amount: i64,
}

/// Hitung breakdown lembur. Jam dibulatkan 2 desimal; tiap komponen
/// rupiah dibulatkan sendiri lalu dijumlah (snapshot yang disimpan).
pub fn overtime_breakdown(base_salary: i64, hours: f64, rates: OvertimeRates) -> OvertimeBreakdown {
    let rates = if rates.is_valid() { rates } else { OvertimeRates::default() };
    let hours = if hours.is_finite() && hours > 0.0 {
        (hours * 100.0).round() / 100.0
    } else {
        0.0
    };
    let hourly_rate = base_salary.max(0) as f64 / rates.divisor;
    let first_hours = hours.min(1.0);
    let next_hours = (hours - first_hours).max(0.0);
    let first_amount = (hourly_rate * rates.first_multiplier * first_hours).round() as i64;
    let next_amount = (hourly_rate * rates.next_multiplier * next_hours).round() as i64;
    OvertimeBreakdown {
        base_salary,
        rates,
        hourly_rate: (hourly_rate * 100.0).round() / 100.0,
        hours,
        first_hours: (first_hours * 100.0).round() / 100.0,
        next_hours: (next_hours * 100.0).round() / 100.0,
        first_amount,
        next_amount,
        amount: first_amount + next_amount,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dua_jam_gaji_lima_juta() {
        // 5.000.000/173 = 28.901,73; jam-1 1,5x = 43.353; jam-2 2x = 57.803.
        let b = overtime_breakdown(5_000_000, 2.0, OvertimeRates::default());
        assert_eq!(b.first_hours, 1.0);
        assert_eq!(b.next_hours, 1.0);
        assert_eq!(b.first_amount, 43_353);
        assert_eq!(b.next_amount, 57_803);
        assert_eq!(b.amount, 101_156);
    }

    #[test]
    fn setengah_jam_hanya_jam_pertama() {
        let b = overtime_breakdown(5_000_000, 0.5, OvertimeRates::default());
        assert_eq!(b.first_hours, 0.5);
        assert_eq!(b.next_hours, 0.0);
        assert_eq!(b.amount, 21_676);
    }

    #[test]
    fn tiga_jam_dan_tarif_kustom() {
        let b = overtime_breakdown(3_460_000, 3.0, OvertimeRates::default());
        // Sejam = 20.000; 1x30.000 + 2x40.000 = 110.000.
        assert_eq!(b.amount, 110_000);
        let custom = OvertimeRates { divisor: 200.0, first_multiplier: 1.5, next_multiplier: 2.0 };
        let b = overtime_breakdown(5_000_000, 1.0, custom);
        assert_eq!(b.amount, 37_500);
    }

    #[test]
    fn jam_nol_atau_tarif_rusak_aman() {
        assert_eq!(overtime_breakdown(5_000_000, 0.0, OvertimeRates::default()).amount, 0);
        let rusak = OvertimeRates { divisor: 0.0, first_multiplier: 1.5, next_multiplier: 2.0 };
        assert_eq!(overtime_breakdown(5_000_000, 2.0, rusak).amount, 101_156);
    }
}
