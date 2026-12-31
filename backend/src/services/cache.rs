//! Cache baca bersama lewat API bawaan Laravel-Rust
//! (`laravel::cache`, docs/cache.md): store dipilih env
//! `CACHE_STORE` (memory bawaan, `redis`, atau `failover`
//! redis -> memory; lihat config/cache.rs).
//!
//! Hanya data bersama yang jarang berubah dan tidak sensitif:
//! daftar kantor, daftar shift, daftar hari libur per bulan,
//! dan pengaturan tarif lembur. Data per-pengguna (token,
//! wajah, payroll pribadi) TIDAK pernah masuk cache ini.
//!
//! Semua helper bersifat fail-open: bila store cache error
//! (mis. `CACHE_STORE=redis` tetapi Redis mati), nilai dihitung
//! langsung dari database dan invalidasi yang gagal hanya
//! berarti data lama hidup sampai TTL habis. Cache mati tidak
//! boleh menjatuhkan absensi.
//!
//! Key berprefix versi `eabsensi:v1:` (di atas `CACHE_PREFIX`
//! framework) agar perubahan bentuk JSON cukup menaikkan versi
//! key, tanpa perlu flush Redis.

use laravel::cache;
use laravel::prelude::*;
use serde_json::{Value, json};

pub const OFFICES_KEY: &str = "eabsensi:v1:offices";
pub const SHIFTS_KEY: &str = "eabsensi:v1:shifts";
pub const SETTINGS_KEY: &str = "eabsensi:v1:settings:overtime";

/// TTL daftar kantor/shift/libur: berubah hanya saat admin
/// mengedit (dan saat itu di-forget), 10 menit membatasi
/// basi bila invalidasi gagal.
pub const LIST_TTL_MINUTES: i64 = 10;
/// TTL tarif lembur: sama, di-forget saat admin menyimpan.
pub const SETTINGS_TTL_MINUTES: i64 = 10;

pub fn holidays_key(month: &str) -> String {
    format!("eabsensi:v1:holidays:{month}")
}

/// Bulan (`YYYY-MM`) dari tanggal `YYYY-MM-DD`, bila valid.
pub fn month_of_date(date: &str) -> Option<String> {
    let month = date.get(..7)?;
    crate::services::clock::valid_month(month).then(|| month.to_string())
}

/// Nilai cache untuk `key`, atau hitung lewat `compute` async
/// (repository ORM) lalu simpan selama `ttl_minutes`.
/// Error store apa pun jatuh ke `compute` langsung (fail-open):
/// cache mati tidak boleh menjatuhkan absensi.
pub async fn remember_json<F, Fut>(key: &str, ttl_minutes: i64, compute: F) -> Value
where
    F: FnOnce() -> Fut,
    Fut: std::future::Future<Output = Value>,
{
    if let Ok(Some(value)) = cache::get::<Value>(key).await {
        return value;
    }
    let value = compute().await;
    let _ = cache::put(key, value.clone(), ttl_minutes.minutes()).await;
    value
}

/// Hapus satu key (invalidasi setelah admin mengubah data).
/// Gagal = diam: TTL membatasi basi, absensi tidak boleh gagal
/// hanya karena cache tidak bisa dihubungi.
pub async fn forget(key: &str) {
    let _ = cache::forget(key).await;
}

pub async fn forget_offices() {
    forget(OFFICES_KEY).await;
}

pub async fn forget_shifts() {
    forget(SHIFTS_KEY).await;
}

pub async fn forget_settings() {
    forget(SETTINGS_KEY).await;
}

/// Invalidasi daftar libur untuk bulan-bulan terkait (bulan
/// lama dan baru bila tanggal libur berpindah bulan).
pub async fn forget_holiday_months(months: &[String]) {
    for month in months {
        forget(&holidays_key(month)).await;
    }
}

/// Store cache aktif menurut env (tanpa membuka koneksi).
pub fn store_name() -> String {
    std::env::var("CACHE_STORE")
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "memory".to_string())
}

/// Status cache untuk health endpoint: store aktif, apakah
/// Redis terlibat, dan hasil ping ringan ke koneksi `cache`
/// (timeout 800 ms) bila store memakai Redis. Tidak pernah
/// membocorkan URL/kredensial, dan tidak pernah error:
/// Redis mati dilaporkan `degraded`, bukan health gagal.
pub async fn health_json() -> Value {
    let store = store_name();
    let uses_redis = matches!(store.as_str(), "redis" | "failover");
    let redis_url_configured = std::env::var("REDIS_URL")
        .map(|value| !value.trim().is_empty())
        .unwrap_or(false);
    let (cache_status, redis_ping) = if !uses_redis {
        ("ok", "skipped")
    } else {
        match ping_redis().await {
            true => ("ok", "ok"),
            false => ("degraded", "error"),
        }
    };
    json!({
        "cache_store": store,
        "cache_status": cache_status,
        "redis_configured": uses_redis,
        "redis_url_configured": redis_url_configured,
        "redis_ping": redis_ping,
    })
}

async fn ping_redis() -> bool {
    let Ok(connection) = laravel::redis::connection("cache") else {
        return false;
    };
    let ping: Result<laravel::Result<String>, tokio::time::error::Elapsed> = tokio::time::timeout(
        std::time::Duration::from_millis(800),
        connection.command::<String>("PING"),
    )
    .await;
    matches!(ping, Ok(Ok(reply)) if reply.eq_ignore_ascii_case("PONG"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_versioned_and_month_scoped() {
        assert_eq!(OFFICES_KEY, "eabsensi:v1:offices");
        assert_eq!(SHIFTS_KEY, "eabsensi:v1:shifts");
        assert_eq!(SETTINGS_KEY, "eabsensi:v1:settings:overtime");
        assert_eq!(holidays_key("2026-12"), "eabsensi:v1:holidays:2026-12");
    }

    #[test]
    fn month_of_date_validates() {
        assert_eq!(month_of_date("2026-12-25"), Some("2026-12".to_string()));
        assert_eq!(month_of_date("2026-13-01"), None);
        assert_eq!(month_of_date("bukan-tanggal"), None);
        assert_eq!(month_of_date(""), None);
    }
}
