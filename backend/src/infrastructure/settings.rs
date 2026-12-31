//! Pengaturan aplikasi (tabel app_settings, kunci-nilai).
//! Saat ini: tarif lembur yang bisa diubah admin.

use rusqlite::{Connection, params};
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
    // Tiga kunci dalam satu query.
    let mut rates = d.clone();
    if let Ok(mut stmt) = c.prepare_cached(
        "SELECT key,value FROM app_settings WHERE key IN (?1,?2,?3)",
    ) {
        if let Ok(rows) = stmt.query_map(params![KEY_DIVISOR, KEY_FIRST, KEY_NEXT], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        }) {
            for (key, value) in rows.filter_map(|r| r.ok()) {
                if let Ok(parsed) = value.trim().parse::<f64>() {
                    match key.as_str() {
                        KEY_DIVISOR => rates.divisor = parsed,
                        KEY_FIRST => rates.first_multiplier = parsed,
                        KEY_NEXT => rates.next_multiplier = parsed,
                        _ => {}
                    }
                }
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
        let _ = c.execute(
            "INSERT INTO app_settings(key,value,created_at,updated_at)
             VALUES(?1,?2,datetime('now'),datetime('now'))
             ON CONFLICT(key) DO UPDATE SET value=excluded.value,updated_at=datetime('now')",
            params![key, value.to_string()],
        );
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
