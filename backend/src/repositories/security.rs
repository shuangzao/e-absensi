//! Repository keamanan v0.2.1: penghitung percobaan gagal
//! (rate-limit + lockout PIN/login, bertahan restart) dan token
//! unlock slip gaji sekali pakai. Hanya hash yang disimpan;
//! akses lewat query builder bawaan Laravel-Rust.

use laravel::db::{self, col, values};

use super::now_string;
use crate::services::{auth as authsvc, clock};

fn key_hash(key: &str) -> String {
    authsvc::sha256_hex(key)
}

/// Sisa detik lockout untuk `key`, bila sedang terkunci.
pub async fn locked_for_seconds(key: &str) -> Option<i64> {
    #[derive(db::FromRow)]
    struct Row {
        locked_until: Option<String>,
    }
    let row = db::table("security_attempts")
        .select(["locked_until"])
        .filter(col("key_hash").eq(key_hash(key)))
        .first::<Row>()
        .await
        .ok()
        .flatten()?;
    let locked_until = row.locked_until?;
    let remaining = parse_utc(&locked_until)? - clock::now_unix();
    (remaining > 0).then_some(remaining)
}

/// Catat satu kegagalan. `max_failures` kegagalan dalam jendela
/// `window_seconds` mengunci selama `lock_seconds` (berlipat dua
/// tiap kelipatan berikutnya, maks 1 jam). Mengembalikan sisa
/// detik lockout bila percobaan ini memicu/masih terkunci.
/// Transaksi + kunci tulis SQLite membuat hitungan tidak balapan.
pub async fn record_failure(
    key: &str,
    max_failures: i64,
    window_seconds: i64,
    lock_seconds: i64,
) -> Option<i64> {
    let hash = key_hash(key);
    let now = clock::now_unix();
    let result = db::transaction(async |_tx| {
        #[derive(db::FromRow)]
        struct Row {
            failures: i64,
            window_started_at: Option<String>,
            locked_until: Option<String>,
        }
        let existing = db::table("security_attempts")
            .select(["failures", "window_started_at", "locked_until"])
            .filter(col("key_hash").eq(hash.clone()))
            .first::<Row>()
            .await
            .ok()
            .flatten();
        if let Some(row) = &existing {
            if let Some(remaining) = row
                .locked_until
                .as_deref()
                .and_then(parse_utc)
                .map(|until| until - now)
                .filter(|remaining| *remaining > 0)
            {
                return Ok(Some(remaining));
            }
        }
        let window_start = existing
            .as_ref()
            .and_then(|row| row.window_started_at.as_deref())
            .and_then(parse_utc)
            .filter(|start| now - start < window_seconds);
        let (failures, window_started_at) = match (existing.as_ref(), window_start) {
            (Some(row), Some(start)) => (row.failures + 1, start),
            _ => (1, now),
        };
        let locked_until = if failures >= max_failures {
            let rounds = failures / max_failures.max(1);
            let lock = (lock_seconds << (rounds - 1).min(3)).min(3600);
            Some(now + lock)
        } else {
            None
        };
        let now_string = now_string();
        let values = values! {
            key_hash: hash.clone(),
            failures: failures,
            window_started_at: clock::format_unix_utc(window_started_at),
            locked_until: locked_until.map(clock::format_unix_utc),
            created_at: now_string.clone(),
            updated_at: now_string,
        };
        let _ = db::table("security_attempts")
            .upsert(
                values,
                ["key_hash"],
                values! {
                    failures: failures,
                    window_started_at: clock::format_unix_utc(window_started_at),
                    locked_until: locked_until.map(clock::format_unix_utc),
                    updated_at: super::now_string(),
                },
            )
            .await;
        Ok(locked_until.map(|until| until - now))
    })
    .await;
    result.ok().flatten()
}

/// Sukses: hapus penghitung kegagalan kunci ini.
pub async fn clear_failures(key: &str) {
    let _ = db::table("security_attempts")
        .filter(col("key_hash").eq(key_hash(key)))
        .delete()
        .await;
}

/// "YYYY-MM-DD HH:MM:SS" UTC -> unix detik (kebalikan
/// clock::format_unix_utc, tanpa dependensi kalender).
fn parse_utc(value: &str) -> Option<i64> {
    let date = crate::domain::calendar::parse_date(value.get(..10)?)?;
    let time = value.get(11..19)?;
    let mut parts = time.split(':');
    let hour: i64 = parts.next()?.parse().ok()?;
    let minute: i64 = parts.next()?.parse().ok()?;
    let second: i64 = parts.next()?.parse().ok()?;
    if !(0..24).contains(&hour) || !(0..60).contains(&minute) || !(0..60).contains(&second) {
        return None;
    }
    // date.3 = hari sejak epoch menurut domain::calendar.
    Some(date.3 * 86_400 + hour * 3600 + minute * 60 + second)
}

// ---------- Token unlock slip gaji sekali pakai ----------

/// Terbitkan token unlock acak berumur pendek, terikat pengguna +
/// slip + hash sesi pemilik. Yang disimpan hanya hash token.
pub async fn issue_payslip_unlock(
    user_id: i64,
    payslip_id: i64,
    session_hash: &str,
    ttl_seconds: i64,
) -> Option<String> {
    let token = authsvc::random_token();
    let now = now_string();
    let inserted = db::table("payslip_unlock_tokens")
        .insert(values! {
            user_id: user_id,
            payslip_id: payslip_id,
            token_hash: authsvc::sha256_hex(&token),
            session_hash: session_hash,
            expires_at: clock::format_unix_utc(clock::now_unix() + ttl_seconds),
            used_at: Option::<String>::None,
            created_at: now.clone(),
            updated_at: now,
        })
        .await
        .is_ok();
    inserted.then_some(token)
}

/// Pakai token unlock tepat sekali: update bersyarat
/// (belum dipakai + belum kedaluwarsa + ikatan cocok) adalah
/// kuncinya; pemakaian kedua selalu gagal walau balapan.
pub async fn consume_payslip_unlock(
    user_id: i64,
    payslip_id: i64,
    session_hash: &str,
    token: &str,
) -> bool {
    if token.len() != 64 || !token.bytes().all(|b| b.is_ascii_hexdigit()) {
        return false;
    }
    let now = now_string();
    db::table("payslip_unlock_tokens")
        .filter(
            col("token_hash").eq(authsvc::sha256_hex(token))
                & col("user_id").eq(user_id)
                & col("payslip_id").eq(payslip_id)
                & col("session_hash").eq(session_hash)
                & col("used_at").is_null()
                & col("expires_at").gt(now.clone()),
        )
        .update(values! { used_at: now.clone(), updated_at: now })
        .await
        .unwrap_or(0)
        == 1
}

/// Bersihkan token unlock kedaluwarsa/terpakai lama (scheduler).
pub async fn cleanup_payslip_unlock_tokens() -> u64 {
    let cutoff = clock::format_unix_utc(clock::now_unix() - 86_400);
    db::table("payslip_unlock_tokens")
        .filter(col("expires_at").le(cutoff))
        .delete()
        .await
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_utc_bolak_balik() {
        for unix in [1_700_000_000, 1_800_000_000] {
            assert_eq!(parse_utc(&clock::format_unix_utc(unix)), Some(unix));
        }
        assert_eq!(parse_utc("bukan-tanggal"), None);
        assert_eq!(parse_utc("2026-13-01 00:00:00"), None);
    }
}
