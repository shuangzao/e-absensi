//! Handler pengaturan tarif lembur (admin): pembagi + pengali jam
//! pertama/berikutnya di tabel app_settings.

use laravel::prelude::*;
use serde_json::{Value, json};

use crate::domain::payroll::OvertimeRates;
use crate::http::handlers::{admin_user, body_json, err_code, resp};
use crate::infrastructure::settings;
use crate::services::cache;

pub async fn admin_get(request: Request) -> Response {
    if let Err(r) = admin_user(&request).await {
        return r;
    }
    let settings = cache::remember_json(cache::SETTINGS_KEY, cache::SETTINGS_TTL_MINUTES, || async { settings::settings_json().await }).await;
    resp(200, json!({"settings": settings}))
}

pub(crate) async fn save_settings(body: &Value) -> Result<Value, Response> {
    let current = settings::overtime_rates().await;
    let nested = &body["overtime"];
    let pick = |keys: &[&str]| -> Option<f64> {
        keys.iter().find_map(|k| body[*k].as_f64().or_else(|| nested[*k].as_f64()))
    };
    let rates = OvertimeRates {
        divisor: pick(&["divisor", "overtime_divisor"]).unwrap_or(current.divisor),
        first_multiplier: pick(&["first_multiplier"]).unwrap_or(current.first_multiplier),
        next_multiplier: pick(&["next_multiplier"]).unwrap_or(current.next_multiplier),
    };
    if !rates.is_valid() {
        return Err(err_code(422, "validation",
            "Pembagi harus > 0 dan pengali lembur antara 0 sampai 20."));
    }
    settings::set_overtime_rates(rates).await;
    cache::forget_settings().await;
    Ok(settings::settings_json().await)
}

pub async fn admin_update(request: Request) -> Response {
    if let Err(r) = admin_user(&request).await {
        return r;
    }
    match save_settings(&body_json(&request)).await {
        Ok(settings) => resp(200, json!({
            "message":"Pengaturan lembur diperbarui.", "settings": settings })),
        Err(r) => r,
    }
}
