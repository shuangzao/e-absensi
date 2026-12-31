//! Pengaturan aplikasi (tabel app_settings, kunci-nilai).
//! Saat ini: tarif lembur yang bisa diubah admin.

use rusqlite::Connection;

use crate::repositories::{Insert, Select, col, now};
use serde_json::{Value, json};

use crate::domain::payroll::OvertimeRates;

pub const KEY_DIVISOR: &str = "overtime_divisor";
pub const KEY_FIRST: &str = "overtime_first_multiplier";
pub const KEY_NEXT: &str = "overtime_next_multiplier";

/// Cache tarif di memori: dibaca di jalur payroll/lembur,
/// ditulis hanya lewat set_overtime_rates (proses yang sama),
/// jadi cache diperbarui tepat saat admin mengubahnya.
static RATES_CACHE: std::sync::RwLock<Option<OvertimeRates>> =
    std::sync::RwLock::new(None);

pub fn overtime_rates(c: &Connection) -> OvertimeRates {
    if let Some(rates) = *RATES_CACHE.read().unwrap() {
        return rates;
    }
    let d = OvertimeRates::default();
    // Tiga kunci tarif; builder where_in hanya untuk i64, jadi
    // tiap kunci dibaca satu query sederhana (hasilnya di-cache).
    let mut rates = d.clone();
    for key in [KEY_DIVISOR, KEY_FIRST, KEY_NEXT] {
        let value: Option<String> = Select::table("app_settings")
            .columns(vec![col("value")])
            .where_eq("key", key)
            .first(c, |r| r.get(0))
            .ok();
        if let Some(parsed) = value.and_then(|v| v.trim().parse::<f64>().ok()) {
            match key {
                KEY_DIVISOR => rates.divisor = parsed,
                KEY_FIRST => rates.first_multiplier = parsed,
                KEY_NEXT => rates.next_multiplier = parsed,
                _ => {}
            }
        }
    }
    let rates = if rates.is_valid() { rates } else { d };
    *RATES_CACHE.write().unwrap() = Some(rates);
    rates
}

pub fn set_overtime_rates(c: &Connection, rates: OvertimeRates) {
    for (key, value) in [
        (KEY_DIVISOR, rates.divisor),
        (KEY_FIRST, rates.first_multiplier),
        (KEY_NEXT, rates.next_multiplier),
    ] {
        let _ = Insert::into("app_settings")
            .value("key", key)
            .value("value", value.to_string())
            .expr("created_at", now())
            .expr("updated_at", now())
            .on_conflict(
                "ON CONFLICT(key) DO UPDATE SET value=excluded.value,updated_at=datetime('now')",
            )
            .execute(c);
    }
    *RATES_CACHE.write().unwrap() = Some(rates);
}

pub fn settings_json(c: &Connection) -> Value {
    let r = overtime_rates(c);
    json!({
        "overtime": {
            "divisor": r.divisor,
            "first_multiplier": r.first_multiplier,
            "next_multiplier": r.next_multiplier,
        },
        "overtime_divisor": r.divisor,
        "divisor": r.divisor,
        "first_multiplier": r.first_multiplier,
        "next_multiplier": r.next_multiplier,
    })
}
