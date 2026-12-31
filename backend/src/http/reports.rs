//! Handler rekap bulanan otomatis (pengguna + admin semua pengguna).

use laravel::prelude::*;
use serde_json::{Value, json};

use crate::application::recap;
use crate::http::handlers::{
    admin_user, auth, month_param, resp, unauthorized, user_json, users_json,
};

pub async fn recap_mine(request: Request) -> Response {
    let Some(user) = auth(&request).await else { return unauthorized() };
    let month = month_param(&request);
    let user_id = user["id"].as_i64().unwrap_or_default();
    resp(200, json!({
        "month": month,
        "user": user_json(user_id).await,
        "recap": recap::recap(user_id, &month).await,
    }))
}

/// Rekap admin: semua pengguna termasuk admin dan atasan (mereka juga
/// absen), bukan hanya role karyawan.
pub(crate) async fn admin_recap_data(month: &str) -> Value {
    // Semua pengguna termasuk admin dan atasan (mereka juga absen),
    // diambil batch: satu query pengguna + query gabungan rekap.
    let users = users_json("name").await;
    let rows = recap::recap_all(month, &users).await;
    json!({"month": month, "rows": rows})
}

pub async fn admin_recap(request: Request) -> Response {
    if let Err(r) = admin_user(&request).await {
        return r;
    }
    let month = month_param(&request);
    resp(200, admin_recap_data(&month).await)
}

