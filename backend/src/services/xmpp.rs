//! Token chat ejabberd (XMPP over WebSocket).
//!
//! Backend hanya menerbitkan JWT HS256 berumur pendek yang
//! diverifikasi ejabberd (auth JWT, `jwt_jid_field: "jid"`,
//! `sub` juga JID penuh); server ejabberd-nya sendiri dideploy
//! terpisah. Secret dari env `XMPP_JWT_SECRET` atau berkas JWK
//! `XMPP_JWT_KEY_PATH`, fallback `APP_KEY`;
//! tanpa keduanya endpoint membalas 503 — secret tidak pernah
//! dikarang di kode. Domain dari env `XMPP_DOMAIN`.

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use serde_json::{json, Value};

use crate::services::clock;

pub fn domain() -> String {
    // Env kanonik XMPP_DOMAIN; alias lama XMPP_HOST tetap dibaca.
    std::env::var("XMPP_DOMAIN")
        .or_else(|_| std::env::var("XMPP_HOST"))
        .ok()
        .map(|v| v.trim().trim_matches('/').to_lowercase())
        .filter(|v| !v.is_empty() && v.contains('.') && !v.contains(char::is_whitespace))
        .unwrap_or_else(|| "chat.e-absensi.local".to_string())
}

pub fn websocket_url() -> String {
    std::env::var("XMPP_WEBSOCKET_URL")
        .or_else(|_| std::env::var("XMPP_WS_URL"))
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| v.starts_with("ws://") || v.starts_with("wss://"))
        .unwrap_or_else(|| format!("wss://{}/ws", domain()))
}

pub fn jid_for(user_id: i64) -> String {
    format!("user-{user_id}@{}", domain())
}

pub fn muc_domain() -> String {
    std::env::var("XMPP_MUC_DOMAIN")
        .ok()
        .map(|v| v.trim().trim_matches('/').to_lowercase())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| format!("conference.{}", domain()))
}

/// Secret HMAC sebagai byte: env XMPP_JWT_SECRET, atau berkas
/// JWK oct di XMPP_JWT_KEY_PATH/XMPP_JWT_JWK_PATH (format yang
/// sama dengan yang dibaca ejabberd jwt_key), atau APP_KEY.
fn secret_bytes() -> Option<Vec<u8>> {
    for key in ["XMPP_JWT_KEY_PATH", "XMPP_JWT_JWK_PATH"] {
        if let Ok(path) = std::env::var(key) {
            if let Ok(text) = std::fs::read_to_string(path.trim()) {
                if let Ok(jwk) = serde_json::from_str::<Value>(&text) {
                    if jwk["kty"].as_str() == Some("oct") {
                        if let Some(k) = jwk["k"].as_str() {
                            if let Ok(bytes) = URL_SAFE_NO_PAD.decode(k) {
                                if bytes.len() >= 16 {
                                    return Some(bytes);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    secret().map(String::into_bytes)
}

fn secret() -> Option<String> {
    for key in ["XMPP_JWT_SECRET", "APP_KEY"] {
        if let Ok(value) = std::env::var(key) {
            let value = value.trim().to_string();
            // APP_KEY Laravel sering berbentuk base64:...; pakai apa
            // adanya sebagai bahan HMAC agar ejabberd cukup menyalin
            // nilai yang sama persis.
            if value.len() >= 16 {
                return Some(value);
            }
        }
    }
    None
}

pub fn configured() -> bool {
    secret_bytes().is_some()
}

/// JWT HS256 untuk satu pengguna. Klaim `jid` + `username` sama-sama
/// diisi karena konfigurasi ejabberd bisa memakai salah satunya.
pub fn issue_token(user_id: i64, name: &str, role: &str) -> Option<(String, i64)> {
    let secret = secret_bytes()?;
    let now = clock::now_unix();
    let exp = now + 3600;
    let header = json!({"alg": "HS256", "typ": "JWT"});
    let claims = json!({
        "iss": "e-absensi",
        "aud": domain(),
        "sub": jid_for(user_id),
        "jid": jid_for(user_id),
        "username": format!("user-{user_id}"),
        "name": name,
        "role": role,
        "iat": now,
        "nbf": now,
        "exp": exp,
    });
    Some((sign_hs256(&header, &claims, &secret), exp))
}

fn sign_hs256(header: &Value, claims: &Value, secret: &[u8]) -> String {
    let signing_input = format!(
        "{}.{}",
        URL_SAFE_NO_PAD.encode(header.to_string()),
        URL_SAFE_NO_PAD.encode(claims.to_string())
    );
    let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, secret);
    let tag = ring::hmac::sign(&key, signing_input.as_bytes());
    format!("{signing_input}.{}", URL_SAFE_NO_PAD.encode(tag.as_ref()))
}

/// Verifikasi HS256 (dipakai tes + bisa dipakai endpoint internal).
pub fn verify_hs256(token: &str, secret: &str) -> Option<Value> {
    let mut parts = token.split('.');
    let (header_b64, claims_b64, signature_b64) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() {
        return None;
    }
    let header: Value = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(header_b64).ok()?).ok()?;
    if header["alg"].as_str() != Some("HS256") {
        return None;
    }
    let signing_input = format!("{header_b64}.{claims_b64}");
    let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, secret.as_bytes());
    let signature = URL_SAFE_NO_PAD.decode(signature_b64).ok()?;
    ring::hmac::verify(&key, signing_input.as_bytes(), &signature).ok()?;
    let claims: Value = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(claims_b64).ok()?).ok()?;
    if claims["exp"]
        .as_i64()
        .is_some_and(|exp| exp <= clock::now_unix())
    {
        return None;
    }
    Some(claims)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jwt_hs256_bolak_balik_dan_tamper_ditolak() {
        let header = json!({"alg": "HS256", "typ": "JWT"});
        let claims = json!({"jid": "user-7@chat.example.id", "exp": clock::now_unix() + 600});
        let token = sign_hs256(&header, &claims, b"secret-test-1234567890");
        let verified = verify_hs256(&token, "secret-test-1234567890").expect("token sah");
        assert_eq!(verified["jid"], "user-7@chat.example.id");
        assert!(verify_hs256(&token, "secret-lain-1234567890").is_none());
        let tampered = format!("{}x", &token[..token.len() - 1]);
        assert!(verify_hs256(&tampered, "secret-test-1234567890").is_none());
    }

    #[test]
    fn jid_dari_id_pengguna() {
        // Domain bawaan dipakai bila env tidak diisi di lingkungan tes.
        assert!(jid_for(42).starts_with("user-42@"));
    }
}
