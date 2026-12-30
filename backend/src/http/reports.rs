//! Handler rekap bulanan otomatis (pengguna + admin semua pengguna).

use laravel::prelude::*;
use serde_json::{Value, json};

use crate::application::recap;
use crate::http::handlers::{
    admin_user, auth, month_param, resp, unauthorized, user_json, users_json,
};
use crate::services::db;

pub async fn recap_mine(request: Request) -> Response {
    let Some(user) = auth(&request) else { return unauthorized() };
    let month = month_param(&request);
    let c = db::conn();
    let user_id = user["id"].as_i64().unwrap_or_default();
    resp(200, json!({
        "month": month,
        "user": user_json(&c, user_id),
        "recap": recap::recap(&c, user_id, &month),
    }))
}

/// Rekap admin: semua pengguna termasuk admin dan atasan (mereka juga
/// absen), bukan hanya role karyawan.
pub(crate) fn admin_recap_data(c: &rusqlite::Connection, month: &str) -> Value {
    // Semua pengguna termasuk admin dan atasan (mereka juga absen),
    // diambil batch: satu query pengguna + query gabungan rekap.
    let users = users_json(c, "name");
    let rows = recap::recap_all(c, month, &users);
    json!({"month": month, "rows": rows})
}

pub async fn admin_recap(request: Request) -> Response {
    if let Err(r) = admin_user(&request) {
        return r;
    }
    let month = month_param(&request);
    let c = db::conn();
    resp(200, admin_recap_data(&c, &month))
}

