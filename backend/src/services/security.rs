//! Rate-limit + lockout handler sensitif (login, PIN wajah/slip,
//! pendaftaran): penghitung kegagalan persisten di database
//! (repositories::security), kunci di-hash sebelum disimpan.

use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::err_code;
use crate::repositories::security as repo;

/// Kunci percobaan: scope + identitas (user id/username) + IP.
/// IP dari request.ip() framework (X-Forwarded-For hanya dipercaya
/// dari proxy loopback, lihat app.rs trust_proxies).
pub fn attempt_key(request: &Request, scope: &str, identity: &str) -> String {
    format!(
        "{scope}:{}:{}",
        identity.trim().to_lowercase(),
        request.ip()
    )
}

pub fn locked_response(retry_after_seconds: i64) -> Response {
    err_code(
        429,
        "too_many_attempts",
        "Terlalu banyak percobaan gagal. Coba lagi nanti.",
    )
    .with_header("retry-after", &retry_after_seconds.max(1).to_string())
}

/// Tolak lebih dulu bila kunci sedang terkunci.
pub async fn check_not_locked(key: &str) -> Result<(), Response> {
    match repo::locked_for_seconds(key).await {
        Some(seconds) => Err(locked_response(seconds)),
        None => Ok(()),
    }
}

/// Catat kegagalan; Some(respons 429) bila lockout baru terpicu.
pub async fn record_failure(
    key: &str,
    max_failures: i64,
    window_seconds: i64,
    lock_seconds: i64,
) -> Option<Response> {
    repo::record_failure(key, max_failures, window_seconds, lock_seconds)
        .await
        .map(locked_response)
}

pub async fn clear(key: &str) {
    repo::clear_failures(key).await;
}

/// Batas baku: PIN 5x/15 menit kunci 15 menit; login 10x/15 menit
/// kunci 15 menit (per identitas+IP), ditambah kunci per IP saja
/// 30x untuk menahan penyapuan banyak username dari satu alamat.
pub const PIN_MAX_FAILURES: i64 = 5;
pub const LOGIN_MAX_FAILURES: i64 = 10;
pub const LOGIN_IP_MAX_FAILURES: i64 = 30;
pub const WINDOW_SECONDS: i64 = 15 * 60;
pub const LOCK_SECONDS: i64 = 15 * 60;

pub fn too_many_json(retry_after_seconds: i64) -> serde_json::Value {
    json!({
        "message": "Terlalu banyak percobaan gagal. Coba lagi nanti.",
        "code": "too_many_attempts",
        "reason": "too_many_attempts",
        "retry_after_seconds": retry_after_seconds.max(1),
    })
}
