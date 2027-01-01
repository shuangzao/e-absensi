//! Pengaturan aplikasi (tabel app_settings, kunci-nilai).
//! Saat ini: tarif lembur yang bisa diubah admin. Akses database
//! lewat repositories::settings (ORM/query builder bawaan).

use serde_json::{Value, json};

use crate::domain::payroll::OvertimeRates;
use crate::repositories::settings as repo;

pub const KEY_DIVISOR: &str = repo::KEY_DIVISOR;
pub const KEY_FIRST: &str = repo::KEY_FIRST;
pub const KEY_NEXT: &str = repo::KEY_NEXT;

/// Cache tarif di memori: dibaca di jalur payroll/lembur,
/// ditulis hanya lewat set_overtime_rates (proses yang sama),
/// jadi cache diperbarui tepat saat admin mengubahnya.
static RATES_CACHE: std::sync::RwLock<Option<OvertimeRates>> =
    std::sync::RwLock::new(None);

pub async fn overtime_rates() -> OvertimeRates {
    if let Some(rates) = *RATES_CACHE.read().unwrap_or_else(|e| e.into_inner()) {
        return rates;
    }
    let d = OvertimeRates::default();
    let mut rates = d.clone();
    for key in [KEY_DIVISOR, KEY_FIRST, KEY_NEXT] {
        let value = repo::setting_value(key).await;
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
    *RATES_CACHE.write().unwrap_or_else(|e| e.into_inner()) = Some(rates);
    rates
}

pub async fn set_overtime_rates(rates: OvertimeRates) {
    for (key, value) in [
        (KEY_DIVISOR, rates.divisor),
        (KEY_FIRST, rates.first_multiplier),
        (KEY_NEXT, rates.next_multiplier),
    ] {
        repo::set_setting(key, &value.to_string()).await;
    }
    *RATES_CACHE.write().unwrap_or_else(|e| e.into_inner()) = Some(rates);
}

pub async fn settings_json() -> Value {
    let r = overtime_rates().await;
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
