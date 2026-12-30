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

/// Salted iterated SHA-256 (bcrypt terlalu lambat di VPS ini, pola ngabuburit).
pub fn hash_password(password: &str) -> String {
    let mut salt = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut salt);
    let salt_hex: String = salt.iter().map(|b| format!("{b:02x}")).collect();
    format!("s256${salt_hex}${}", stretch(&salt_hex, password))
}

fn stretch(salt_hex: &str, password: &str) -> String {
    let mut digest = sha256_hex(&format!("{salt_hex}:{password}"));
    for _ in 0..5000 {
        digest = sha256_hex(&digest);
    }
    digest
}

pub fn verify_password(password: &str, stored: &str) -> bool {
    let Some(rest) = stored.strip_prefix("s256$") else {
        return false;
    };
    let Some((salt, expected)) = rest.split_once('$') else {
        return false;
    };
    // Perbandingan konstan-waktu sederhana.
    let got = stretch(salt, password);
    got.len() == expected.len()
        && got.bytes().zip(expected.bytes()).fold(0u8, |acc, (a, b)| acc | (a ^ b)) == 0
}

pub fn random_token() -> String {
    let mut bytes = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut bytes);
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
