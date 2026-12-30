//! Pengaturan aplikasi (tabel app_settings, kunci-nilai).
//! Saat ini: tarif lembur yang bisa diubah admin.

use rusqlite::{Connection, params};
use serde_json::{Value, json};

use crate::domain::payroll::OvertimeRates;

pub const KEY_DIVISOR: &str = "overtime_divisor";
pub const KEY_FIRST: &str = "overtime_first_multiplier";
pub const KEY_NEXT: &str = "overtime_next_multiplier";

fn get_f64(c: &Connection, key: &str) -> Option<f64> {
    c.query_row("SELECT value FROM app_settings WHERE key=?1", params![key], |r| {
        r.get::<_, String>(0)
    })
    .ok()
    .and_then(|v| v.trim().parse::<f64>().ok())
}

pub fn overtime_rates(c: &Connection) -> OvertimeRates {
    let d = OvertimeRates::default();
    let rates = OvertimeRates {
        divisor: get_f64(c, KEY_DIVISOR).unwrap_or(d.divisor),
        first_multiplier: get_f64(c, KEY_FIRST).unwrap_or(d.first_multiplier),
        next_multiplier: get_f64(c, KEY_NEXT).unwrap_or(d.next_multiplier),
    };
    if rates.is_valid() { rates } else { d }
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
