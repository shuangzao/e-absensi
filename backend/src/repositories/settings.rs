//! Repository pengaturan aplikasi (tabel app_settings,
//! kunci-nilai): tarif lembur yang bisa diubah admin.

use laravel::db::{self, values};

use super::now_string;
use crate::models::AppSetting;

pub const KEY_DIVISOR: &str = "overtime_divisor";
pub const KEY_FIRST: &str = "overtime_first_multiplier";
pub const KEY_NEXT: &str = "overtime_next_multiplier";

pub async fn setting_value(key: &str) -> Option<String> {
    AppSetting::query()
        .filter(AppSetting::key.eq(key))
        .value(AppSetting::value)
        .await
        .ok()
        .flatten()
}

/// Upsert satu pengaturan.
pub async fn set_setting(key: &str, value: &str) {
    let now = now_string();
    let _ = db::table("app_settings")
        .upsert(
            values! {
                key: key,
                value: value,
                created_at: now.clone(),
                updated_at: now.clone(),
            },
            ["key"],
            values! {
                value: db::excluded("value"),
                updated_at: now,
            },
        )
        .await;
}

/// Seed bawaan tarif lembur (tidak menimpa yang sudah diubah
/// admin).
pub async fn seed_defaults() {
    let now = now_string();
    let _ = db::table("app_settings")
        .insert_or_ignore([
            values! {
                key: KEY_DIVISOR, value: "173",
                created_at: now.clone(), updated_at: now.clone(),
            },
            values! {
                key: KEY_FIRST, value: "1.5",
                created_at: now.clone(), updated_at: now.clone(),
            },
            values! {
                key: KEY_NEXT, value: "2",
                created_at: now.clone(), updated_at: now,
            },
        ])
        .await;
}
