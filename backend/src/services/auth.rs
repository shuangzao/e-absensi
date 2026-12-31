use std::num::NonZeroU32;

use rand::RngCore;
use sha2::{Digest, Sha256};

pub fn sha256_hex(input: &str) -> String {
    Sha256::digest(input.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

pub fn sha256_hex_bytes(input: &[u8]) -> String {
    Sha256::digest(input)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Iterasi PBKDF2-HMAC-SHA256 untuk hash baru (rekomendasi OWASP
/// 600.000). PIN wajah hanya 6 digit, jadi KDF kuat + lockout
/// percobaan (services::security) adalah dua lapis pertahanannya;
/// hash lama `s256$` (SHA-256 teriterasi 5.000x) tetap diverifikasi
/// agar akun existing tidak terkunci, lalu di-upgrade saat login/
/// PIN benar berikutnya (lihat `needs_rehash`).
pub const PBKDF2_ITERATIONS: u32 = 600_000;

pub fn hash_password(password: &str) -> String {
    let mut salt = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut salt);
    let mut derived = [0u8; 32];
    ring::pbkdf2::derive(
        ring::pbkdf2::PBKDF2_HMAC_SHA256,
        NonZeroU32::new(PBKDF2_ITERATIONS).expect("iterasi bukan nol"),
        &salt,
        password.as_bytes(),
        &mut derived,
    );
    format!(
        "pbkdf2-sha256${PBKDF2_ITERATIONS}${}${}",
        hex(&salt),
        hex(&derived)
    )
}

/// Hash tersimpan perlu di-upgrade ke KDF saat ini?
pub fn needs_rehash(stored: &str) -> bool {
    match stored.split('$').collect::<Vec<_>>().as_slice() {
        ["pbkdf2-sha256", iterations, _, _] => iterations
            .parse::<u32>()
            .is_ok_and(|value| value < PBKDF2_ITERATIONS),
        _ => true,
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(value: &str) -> Option<Vec<u8>> {
    if value.len() % 2 != 0 || !value.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    (0..value.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&value[i..i + 2], 16).ok())
        .collect()
}

/// Perbandingan konstan-waktu untuk string/byte sama panjang.
pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b.iter())
            .fold(0u8, |acc, (x, y)| acc | (x ^ y))
            == 0
}

fn stretch_legacy(salt_hex: &str, password: &str) -> String {
    let mut digest = sha256_hex(&format!("{salt_hex}:{password}"));
    for _ in 0..5000 {
        digest = sha256_hex(&digest);
    }
    digest
}

pub fn verify_password(password: &str, stored: &str) -> bool {
    if let Some(rest) = stored.strip_prefix("pbkdf2-sha256$") {
        let parts: Vec<&str> = rest.split('$').collect();
        let [iterations, salt_hex, expected_hex] = parts.as_slice() else {
            return false;
        };
        let Some(iterations) = iterations
            .parse::<u32>()
            .ok()
            .and_then(NonZeroU32::new)
            .filter(|value| value.get() <= 2_000_000)
        else {
            return false;
        };
        let (Some(salt), Some(expected)) = (unhex(salt_hex), unhex(expected_hex)) else {
            return false;
        };
        if salt.len() < 8 || expected.len() != 32 {
            return false;
        }
        let mut derived = [0u8; 32];
        ring::pbkdf2::derive(
            ring::pbkdf2::PBKDF2_HMAC_SHA256,
            iterations,
            &salt,
            password.as_bytes(),
            &mut derived,
        );
        return constant_time_eq(&derived, &expected);
    }
    // Format lama sebelum v0.2.1; hanya untuk verifikasi + upgrade.
    let Some(rest) = stored.strip_prefix("s256$") else {
        return false;
    };
    let Some((salt, expected)) = rest.split_once('$') else {
        return false;
    };
    constant_time_eq(
        stretch_legacy(salt, password).as_bytes(),
        expected.as_bytes(),
    )
}

pub fn random_token() -> String {
    let mut bytes = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut bytes);
    hex(&bytes)
}

/// HMAC-SHA256 hex (tanda tangan token internal).
pub fn hmac_sha256_hex(key: &[u8], message: &[u8]) -> String {
    let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, key);
    hex(ring::hmac::sign(&key, message).as_ref())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pbkdf2_bolak_balik_dan_salah_ditolak() {
        // Hash produksi 600k iterasi; satu hash + dua verifikasi di
        // tes ini memang disengaja untuk membuktikan formatnya.
        let stored = hash_password("123456");
        assert!(stored.starts_with("pbkdf2-sha256$600000$"));
        assert!(!needs_rehash(&stored));
        assert!(verify_password("123456", &stored));
        assert!(!verify_password("654321", &stored));
        assert!(!verify_password("123456", "pbkdf2-sha256$abc$zz$zz"));
        assert!(!verify_password("123456", "format-aneh"));
    }

    #[test]
    fn hash_lama_tetap_terverifikasi_dan_perlu_rehash() {
        let salt = "0123456789abcdef0123456789abcdef";
        let stored = format!("s256${salt}${}", stretch_legacy(salt, "rahasia-uji"));
        assert!(verify_password("rahasia-uji", &stored));
        assert!(!verify_password("salah", &stored));
        assert!(needs_rehash(&stored));
    }
}
