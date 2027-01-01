//! Push notification Firebase Cloud Messaging (FCM HTTP v1).
//!
//! Konfigurasi murni dari env server (tidak pernah dari klien):
//! - `FIREBASE_SERVICE_ACCOUNT_JSON`: isi JSON service account
//!   (atau base64 dari JSON itu), atau
//! - `FIREBASE_SERVICE_ACCOUNT_PATH`: path berkas JSON service account.
//! - `FIREBASE_PROJECT_ID`: opsional, menimpa `project_id` di JSON.
//!
//! Tanpa konfigurasi yang sah, modul ini diam total: notifikasi dalam
//! aplikasi tetap dibuat, push tidak dikirim, dan tidak ada thread
//! yang dijalankan. Pengiriman berjalan sebagai task Laravel-Rust
//! (`laravel::task::spawn`, konteks aplikasi ikut terbawa sehingga
//! query ORM token bekerja) dengan antrean terbatas, jadi request
//! HTTP tidak pernah menunggu Google. Token yang dijawab FCM
//! `UNREGISTERED` dihapus dari tabel lewat repository.
//!
//! Log hanya memuat status/kode error dan user_id — tidak pernah
//! token perangkat, access token, JWT, atau private key.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use serde_json::{Value, json};

use crate::repositories::push_tokens;

const FCM_SCOPE: &str = "https://www.googleapis.com/auth/firebase.messaging";
const DEFAULT_TOKEN_URI: &str = "https://oauth2.googleapis.com/token";
/// Batas antrean push; penuh = job dibuang + dicatat, request tetap jalan.
const QUEUE_CAPACITY: usize = 256;
/// Token per pengguna yang dikirimi (terbaru dulu); sisanya basi.
const MAX_TOKENS_PER_USER: u64 = 10;
/// Pengiriman FCM bersamaan maksimum.
const MAX_CONCURRENT_JOBS: usize = 4;

struct Config {
    project_id: String,
    client_email: String,
    private_key_id: Option<String>,
    token_uri: String,
    key_pair: ring::signature::RsaKeyPair,
}

/// Isi service account hasil parse JSON (sebelum validasi kunci).
struct ServiceAccount {
    project_id: Option<String>,
    client_email: String,
    private_key_pem: String,
    private_key_id: Option<String>,
    token_uri: String,
}

static CONFIG: OnceLock<Option<Config>> = OnceLock::new();
static CONFIG_WARNED: AtomicBool = AtomicBool::new(false);

fn config() -> Option<&'static Config> {
    CONFIG
        .get_or_init(|| match load_config() {
            Ok(cfg) => Some(cfg),
            Err(reason) => {
                // Hanya dicatat bila env memang diisi tetapi rusak;
                // belum dikonfigurasi sama sekali = diam (keadaan sah).
                if reason != "not_configured"
                    && !CONFIG_WARNED.swap(true, Ordering::Relaxed)
                {
                    eprintln!("[push] konfigurasi Firebase tidak sah: {reason}");
                }
                None
            }
        })
        .as_ref()
}

/// `true` bila service account + project id sah dan siap mengirim.
/// Aman diekspos di health: tidak membocorkan nilai rahasia apa pun.
pub fn configured() -> bool {
    config().is_some()
}

fn load_config() -> Result<Config, String> {
    let json_env = std::env::var("FIREBASE_SERVICE_ACCOUNT_JSON")
        .unwrap_or_default();
    let path_env = std::env::var("FIREBASE_SERVICE_ACCOUNT_PATH")
        .unwrap_or_default();
    let raw = if !json_env.trim().is_empty() {
        decode_service_account_json(json_env.trim())?
    } else if !path_env.trim().is_empty() {
        std::fs::read_to_string(path_env.trim())
            .map_err(|_| "berkas service account tidak bisa dibaca".to_string())?
    } else {
        return Err("not_configured".to_string());
    };
    let account = parse_service_account(&raw)?;
    let project_id = std::env::var("FIREBASE_PROJECT_ID")
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .or(account.project_id.clone())
        .ok_or_else(|| "project_id kosong (isi FIREBASE_PROJECT_ID)".to_string())?;
    let der = pem_to_der(&account.private_key_pem)
        .ok_or_else(|| "private_key bukan PEM yang sah".to_string())?;
    // Service account Google = PKCS#8 ("BEGIN PRIVATE KEY");
    // PKCS#1 mentah ("BEGIN RSA PRIVATE KEY") diterima sebagai cadangan.
    let key_pair = ring::signature::RsaKeyPair::from_pkcs8(&der)
        .or_else(|_| ring::signature::RsaKeyPair::from_der(&der))
        .map_err(|_| "private_key bukan kunci RSA yang sah".to_string())?;
    Ok(Config {
        project_id,
        client_email: account.client_email,
        private_key_id: account.private_key_id,
        token_uri: account.token_uri,
        key_pair,
    })
}

/// Terima JSON mentah maupun base64-nya (panel deploy sering
/// mengacak newline di dalam env).
fn decode_service_account_json(value: &str) -> Result<String, String> {
    if value.starts_with('{') {
        return Ok(value.to_string());
    }
    let bytes = STANDARD
        .decode(value)
        .map_err(|_| "FIREBASE_SERVICE_ACCOUNT_JSON bukan JSON/base64".to_string())?;
    String::from_utf8(bytes)
        .map_err(|_| "FIREBASE_SERVICE_ACCOUNT_JSON bukan UTF-8".to_string())
}

fn parse_service_account(raw: &str) -> Result<ServiceAccount, String> {
    let v: Value = serde_json::from_str(raw)
        .map_err(|_| "service account bukan JSON yang sah".to_string())?;
    let field = |name: &str| {
        v[name]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    };
    Ok(ServiceAccount {
        project_id: field("project_id"),
        client_email: field("client_email")
            .ok_or_else(|| "client_email kosong di service account".to_string())?,
        private_key_pem: field("private_key")
            .ok_or_else(|| "private_key kosong di service account".to_string())?,
        private_key_id: field("private_key_id"),
        token_uri: field("token_uri")
            .unwrap_or_else(|| DEFAULT_TOKEN_URI.to_string()),
    })
}

/// PEM (`-----BEGIN PRIVATE KEY-----`) -> DER PKCS#8 untuk ring.
fn pem_to_der(pem: &str) -> Option<Vec<u8>> {
    let body: String = pem
        .lines()
        .map(str::trim)
        .filter(|line| !line.starts_with("-----"))
        .collect();
    if body.is_empty() {
        return None;
    }
    STANDARD.decode(body).ok()
}

// ---------- Validasi token perangkat (dipakai handler) ----------

/// Token FCM: panjang wajar, tanpa spasi/kontrol. Bukan validasi
/// kriptografis — FCM sendiri yang menolak token palsu, lalu token
/// itu dibersihkan lewat jalur UNREGISTERED.
pub fn valid_token(token: &str) -> bool {
    let token = token.trim();
    (20..=4096).contains(&token.len())
        && token.chars().all(|ch| !ch.is_whitespace() && !ch.is_control())
}

/// Platform yang dikenal; `None` = tolak. Kosong dianggap android
/// (klien utama), huruf besar/kecil dinormalkan.
pub fn normalize_platform(platform: Option<&str>) -> Option<String> {
    match platform.map(str::trim).filter(|p| !p.is_empty()) {
        None => Some("android".to_string()),
        Some(p) => match p.to_ascii_lowercase().as_str() {
            "android" | "ios" | "web" => Some(p.to_ascii_lowercase()),
            _ => None,
        },
    }
}

// ---------- Dispatch async (task bawaan + antrean terbatas) ----------

struct Job {
    user_ids: Vec<i64>,
    title: String,
    body: String,
    kind: String,
    target_type: Option<String>,
    target_id: Option<i64>,
}

/// Jumlah job yang sedang antre/berjalan; penuh = job dibuang.
static PENDING: AtomicUsize = AtomicUsize::new(0);

/// Audit v0.2.8: penurunan counter lewat Drop agar panic di
/// process() tidak membocorkan slot antrean selamanya
/// (antrean terasa penuh permanen sampai restart).
struct PendingGuard;
impl Drop for PendingGuard {
    fn drop(&mut self) {
        PENDING.fetch_sub(1, Ordering::Relaxed);
    }
}
static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
static SEMAPHORE: OnceLock<tokio::sync::Semaphore> = OnceLock::new();

/// Antrekan push untuk penerima notifikasi yang baru dibuat.
/// Tidak pernah memblokir pemanggil: belum dikonfigurasi = langsung
/// kembali; antrean penuh = job dibuang dan dicatat. Task bawaan
/// Laravel-Rust membawa konteks aplikasi, jadi query ORM token di
/// dalamnya bekerja (thread/runtime terpisah akan kehilangan
/// konteks itu).
pub fn dispatch(user_ids: Vec<i64>, title: &str, body: &str, kind: &str) {
    dispatch_target(user_ids, title, body, kind, None, None);
}

/// Push dengan target deep link di data payload FCM.
pub fn dispatch_target(
    user_ids: Vec<i64>,
    title: &str,
    body: &str,
    kind: &str,
    target_type: Option<String>,
    target_id: Option<i64>,
) {
    if user_ids.is_empty() || !configured() {
        return;
    }
    if PENDING.fetch_add(1, Ordering::Relaxed) >= QUEUE_CAPACITY {
        PENDING.fetch_sub(1, Ordering::Relaxed);
        eprintln!("[push] antrean penuh, push dibuang");
        return;
    }
    let job = Job {
        user_ids,
        title: title.to_string(),
        body: body.to_string(),
        kind: kind.to_string(),
        target_type,
        target_id,
    };
    laravel::task::spawn(async move {
        let _pending = PendingGuard;
        let semaphore = SEMAPHORE
            .get_or_init(|| tokio::sync::Semaphore::new(MAX_CONCURRENT_JOBS));
        let _permit = semaphore.acquire().await;
        // Klien bersama + timeout keras: DNS/IPv6 yang menggantung
        // di VPS tidak boleh membekukan pengiriman berikutnya.
        let client = CLIENT.get_or_init(|| {
            reqwest::Client::builder()
                .connect_timeout(Duration::from_secs(3))
                .timeout(Duration::from_secs(8))
                .build()
                .unwrap_or_default()
        });
        process(client, job).await;
    });
}

async fn process(client: &reqwest::Client, job: Job) {
    let Some(cfg) = config() else { return };
    // Kumpulkan token semua penerima dulu lewat repository
    // (query builder bawaan); tidak ada token = tidak ada
    // panggilan Google.
    let mut targets: Vec<(i64, i64, String)> = Vec::new(); // (user_id, row_id, token)
    for user_id in &job.user_ids {
        let rows = push_tokens::tokens_for_user(*user_id, MAX_TOKENS_PER_USER).await;
        targets.extend(
            rows.into_iter()
                .map(|(row_id, token)| (*user_id, row_id, token)),
        );
    }
    if targets.is_empty() {
        return;
    }
    let Some(access_token) = access_token(client, cfg).await else {
        return; // sebab sudah dicatat di access_token()
    };
    let mut tasks = tokio::task::JoinSet::new();
    for (user_id, row_id, token) in targets {
        let client = client.clone();
        let access_token = access_token.clone();
        let (title, body, kind) = (job.title.clone(), job.body.clone(), job.kind.clone());
        let (target_type, target_id) = (job.target_type.clone(), job.target_id);
        tasks.spawn(async move {
            let outcome =
                send_one(&client, cfg, &access_token, &token, &title, &body, &kind, target_type.as_deref(), target_id).await;
            (user_id, row_id, outcome)
        });
    }
    let mut stale: Vec<i64> = Vec::new();
    while let Some(joined) = tasks.join_next().await {
        if let Ok((user_id, row_id, outcome)) = joined {
            match outcome {
                SendOutcome::Delivered => {}
                SendOutcome::Unregistered => stale.push(row_id),
                SendOutcome::Unauthorized => {
                    // Access token ditolak: buang cache agar job
                    // berikutnya mengambil yang baru.
                    clear_access_token_cache();
                    eprintln!("[push] FCM menolak access token (user {user_id})");
                }
                SendOutcome::Failed(detail) => {
                    eprintln!("[push] kirim gagal user {user_id}: {detail}");
                }
            }
        }
    }
    if !stale.is_empty() {
        push_tokens::delete_tokens(&stale).await;
        eprintln!("[push] {} token UNREGISTERED dihapus", stale.len());
    }
}

enum SendOutcome {
    Delivered,
    Unregistered,
    Unauthorized,
    Failed(String),
}

fn fcm_payload(
    token: &str,
    title: &str,
    body: &str,
    kind: &str,
    target_type: Option<&str>,
    target_id: Option<i64>,
) -> Value {
    let mut data = json!({ "type": kind });
    if let Some(t) = target_type {
        data["target_type"] = json!(t);
    }
    if let Some(id) = target_id {
        data["target_id"] = json!(id.to_string());
    }
    json!({
        "message": {
            "token": token,
            "notification": { "title": title, "body": body },
            "data": data,
            "android": { "priority": "HIGH" }
        }
    })
}

/// Klasifikasi error FCM dari body JSON-nya. Hanya kode status yang
/// dibaca; body mentah tidak pernah dicatat (bisa memuat token).
fn is_unregistered(status: u16, body: &Value) -> bool {
    if status != 400 && status != 404 {
        return false;
    }
    let error = &body["error"];
    if error["status"].as_str() == Some("UNREGISTERED") {
        return true;
    }
    error["details"]
        .as_array()
        .map(|details| {
            details.iter().any(|d| {
                d["errorCode"].as_str() == Some("UNREGISTERED")
            })
        })
        .unwrap_or(false)
}

fn error_code(body: &Value) -> String {
    body["error"]["status"]
        .as_str()
        .unwrap_or("UNKNOWN")
        .to_string()
}

async fn send_one(
    client: &reqwest::Client,
    cfg: &Config,
    access_token: &str,
    token: &str,
    title: &str,
    body: &str,
    kind: &str,
    target_type: Option<&str>,
    target_id: Option<i64>,
) -> SendOutcome {
    let url = format!(
        "https://fcm.googleapis.com/v1/projects/{}/messages:send",
        cfg.project_id
    );
    let response = client
        .post(url)
        .bearer_auth(access_token)
        .timeout(Duration::from_secs(5))
        .json(&fcm_payload(token, title, body, kind, target_type, target_id))
        .send()
        .await;
    let response = match response {
        Ok(r) => r,
        Err(e) => {
            return SendOutcome::Failed(if e.is_timeout() {
                "timeout ke FCM".to_string()
            } else {
                "jaringan ke FCM gagal".to_string()
            });
        }
    };
    let status = response.status().as_u16();
    if (200..300).contains(&status) {
        return SendOutcome::Delivered;
    }
    if status == 401 || status == 403 {
        return SendOutcome::Unauthorized;
    }
    let body: Value = response.json().await.unwrap_or_else(|_| json!({}));
    if is_unregistered(status, &body) {
        SendOutcome::Unregistered
    } else {
        SendOutcome::Failed(format!("FCM {status} {}", error_code(&body)))
    }
}

// ---------- OAuth2 service account (JWT RS256) ----------

static ACCESS_TOKEN: Mutex<Option<(String, Instant)>> = Mutex::new(None);

fn clear_access_token_cache() {
    if let Ok(mut cache) = ACCESS_TOKEN.lock() {
        *cache = None;
    }
}

/// Access token Google, di-cache sampai 60 detik sebelum kedaluwarsa.
async fn access_token(client: &reqwest::Client, cfg: &Config) -> Option<String> {
    if let Ok(cache) = ACCESS_TOKEN.lock() {
        if let Some((token, expires_at)) = &*cache {
            if *expires_at > Instant::now() + Duration::from_secs(60) {
                return Some(token.clone());
            }
        }
    }
    let assertion = match sign_jwt(cfg, crate::services::clock::now_unix()) {
        Ok(jwt) => jwt,
        Err(_) => {
            eprintln!("[push] tanda tangan JWT service account gagal");
            return None;
        }
    };
    // Body form dibangun manual: reqwest di proyek ini tanpa fitur
    // "form". JWT base64url + titik aman apa adanya; titik dua di
    // grant_type di-percent-encode.
    let form_body = format!(
        "grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Ajwt-bearer&assertion={assertion}"
    );
    let response = client
        .post(&cfg.token_uri)
        .timeout(Duration::from_secs(8))
        .header("content-type", "application/x-www-form-urlencoded")
        .body(form_body)
        .send()
        .await;
    let response = match response {
        Ok(r) if r.status().is_success() => r,
        Ok(r) => {
            eprintln!("[push] token OAuth Google ditolak: HTTP {}", r.status().as_u16());
            return None;
        }
        Err(_) => {
            eprintln!("[push] jaringan ke OAuth Google gagal/timeout");
            return None;
        }
    };
    let body: Value = match response.json().await {
        Ok(v) => v,
        Err(_) => {
            eprintln!("[push] respons OAuth Google tidak terbaca");
            return None;
        }
    };
    let token = body["access_token"].as_str()?.to_string();
    let expires_in = body["expires_in"].as_u64().unwrap_or(3600).max(120);
    if let Ok(mut cache) = ACCESS_TOKEN.lock() {
        *cache = Some((
            token.clone(),
            Instant::now() + Duration::from_secs(expires_in),
        ));
    }
    Some(token)
}

/// JWT RS256 untuk ditukar access token: header + klaim scope
/// firebase.messaging, ditandatangani private key service account.
fn sign_jwt(cfg: &Config, now_unix: i64) -> Result<String, ()> {
    let mut header = json!({ "alg": "RS256", "typ": "JWT" });
    if let Some(kid) = &cfg.private_key_id {
        header["kid"] = json!(kid);
    }
    let claims = json!({
        "iss": cfg.client_email,
        "sub": cfg.client_email,
        "aud": cfg.token_uri,
        "scope": FCM_SCOPE,
        "iat": now_unix,
        "exp": now_unix + 3600,
    });
    let signing_input = format!(
        "{}.{}",
        URL_SAFE_NO_PAD.encode(header.to_string()),
        URL_SAFE_NO_PAD.encode(claims.to_string())
    );
    let rng = ring::rand::SystemRandom::new();
    let mut signature = vec![0u8; cfg.key_pair.public().modulus_len()];
    cfg.key_pair
        .sign(
            &ring::signature::RSA_PKCS1_SHA256,
            &rng,
            signing_input.as_bytes(),
            &mut signature,
        )
        .map_err(|_| ())?;
    Ok(format!(
        "{signing_input}.{}",
        URL_SAFE_NO_PAD.encode(signature)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_service_account_lengkap_dan_kurang() {
        let raw = r#"{
            "type": "service_account",
            "project_id": "e-absensi-test",
            "private_key_id": "abc123",
            "private_key": "-----BEGIN PRIVATE KEY-----\nAAAA\n-----END PRIVATE KEY-----\n",
            "client_email": "fcm@e-absensi-test.iam.gserviceaccount.com"
        }"#;
        let sa = parse_service_account(raw).expect("parse sah");
        assert_eq!(sa.project_id.as_deref(), Some("e-absensi-test"));
        assert_eq!(sa.token_uri, DEFAULT_TOKEN_URI);
        assert_eq!(sa.private_key_id.as_deref(), Some("abc123"));

        assert!(parse_service_account("{}").is_err());
        assert!(parse_service_account("bukan json").is_err());
        // Base64 dari JSON diterima, sampah ditolak.
        let encoded = STANDARD.encode(raw);
        assert!(decode_service_account_json(&encoded).is_ok());
        assert!(decode_service_account_json("!!!").is_err());
    }

    #[test]
    fn pem_ke_der_bolak_balik() {
        let der = [1u8, 2, 3, 4, 5, 250, 251, 252];
        let pem = format!(
            "-----BEGIN PRIVATE KEY-----\n{}\n-----END PRIVATE KEY-----\n",
            STANDARD.encode(der)
        );
        assert_eq!(pem_to_der(&pem).as_deref(), Some(&der[..]));
        assert!(pem_to_der("-----BEGIN PRIVATE KEY-----\n@@@\n-----END PRIVATE KEY-----").is_none());
        assert!(pem_to_der("").is_none());
    }

    #[test]
    fn payload_fcm_v1() {
        let p = fcm_payload("tok", "Judul", "Isi", "approval", Some("leave"), Some(7));
        assert_eq!(p["message"]["token"], "tok");
        assert_eq!(p["message"]["notification"]["title"], "Judul");
        assert_eq!(p["message"]["data"]["type"], "approval");
        assert_eq!(p["message"]["android"]["priority"], "HIGH");
    }

    #[test]
    fn klasifikasi_unregistered() {
        let by_status = json!({"error": {"code": 404, "status": "UNREGISTERED"}});
        assert!(is_unregistered(404, &by_status));
        let by_detail = json!({"error": {"code": 404, "status": "NOT_FOUND",
            "details": [{"@type": "type.googleapis.com/google.firebase.fcm.v1.FcmError",
                         "errorCode": "UNREGISTERED"}]}});
        assert!(is_unregistered(404, &by_detail));
        let quota = json!({"error": {"code": 429, "status": "RESOURCE_EXHAUSTED"}});
        assert!(!is_unregistered(429, &quota));
        assert!(!is_unregistered(500, &by_status));
    }

    #[test]
    fn validasi_token_dan_platform() {
        assert!(valid_token(&"a".repeat(152)));
        assert!(!valid_token("pendek"));
        assert!(!valid_token(&format!("{} {}", "a".repeat(30), "b".repeat(30))));
        assert_eq!(normalize_platform(None).as_deref(), Some("android"));
        assert_eq!(normalize_platform(Some("Android")).as_deref(), Some("android"));
        assert_eq!(normalize_platform(Some("ios")).as_deref(), Some("ios"));
        assert!(normalize_platform(Some("windows")).is_none());
    }

    #[test]
    fn upsert_rotasi_dan_pindah_pemilik() {
        // Database SQLite sementara + migrasi bawaan + repository
        // ORM, persis jalur aplikasi (tanpa akses database langsung).
        let dir = std::env::temp_dir().join(format!(
            "eabsensi-push-test-{}",
            std::process::id()
        ));
        let _ = std::fs::create_dir_all(&dir);
        let db_path = dir.join("push.sqlite");
        let _ = std::fs::remove_file(&db_path);
        let app = crate::configure()
            .for_testing(env!("CARGO_MANIFEST_DIR"))
            .with_env("EABSENSI_DB", db_path.to_string_lossy().to_string())
            .create();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("runtime tes");
        runtime.block_on(app.scope(async || {
            laravel::db::migrate().await.expect("migrasi tes");
            // Pengguna induk untuk FK push_tokens.user_id.
            let mut user_ids = Vec::new();
            for name in ["push-satu", "push-dua"] {
                let id = crate::repositories::users::insert_user(
                    &crate::repositories::users::NewUser {
                        name,
                        username: name,
                        email: None,
                        password_hash: "x",
                        google_sub: None,
                        role: "karyawan",
                        position: "Karyawan",
                        phone: "",
                        address: "",
                        division: "",
                        office_id: None,
                        shift_id: None,
                        base_salary: 1,
                        account_status: "approved",
                    },
                )
                .await
                .expect("pengguna tes");
                user_ids.push(id);
            }
            let (satu, dua) = (user_ids[0], user_ids[1]);
            let count = |user_id: i64| async move {
                push_tokens::tokens_for_user(user_id, 10).await.len()
            };
            push_tokens::upsert_token(satu, "token-lama-1234567890", "android", Some("device-1"))
                .await
                .expect("upsert awal");
            // Rotasi token di perangkat yang sama: baris lama dibuang.
            push_tokens::upsert_token(satu, "token-baru-1234567890", "android", Some("device-1"))
                .await
                .expect("upsert rotasi");
            assert_eq!(count(satu).await, 1);
            // Token sama didaftarkan akun lain: kepemilikan berpindah.
            push_tokens::upsert_token(dua, "token-baru-1234567890", "android", Some("device-1"))
                .await
                .expect("upsert pindah");
            assert_eq!(count(satu).await, 0);
            assert_eq!(count(dua).await, 1);
            // Unregister hanya menghapus milik sendiri, idempoten.
            assert_eq!(
                push_tokens::remove_token(satu, Some("token-baru-1234567890"), None).await,
                0
            );
            assert_eq!(
                push_tokens::remove_token(dua, Some("token-baru-1234567890"), None).await,
                1
            );
            assert_eq!(
                push_tokens::remove_token(dua, Some("token-baru-1234567890"), None).await,
                0
            );
        }));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn registrasi_pending_diputuskan_admin() {
        let dir = std::env::temp_dir().join(format!(
            "eabsensi-registration-test-{}",
            std::process::id()
        ));
        let _ = std::fs::create_dir_all(&dir);
        let db_path = dir.join("registration.sqlite");
        let _ = std::fs::remove_file(&db_path);
        let app = crate::configure()
            .for_testing(env!("CARGO_MANIFEST_DIR"))
            .with_env("EABSENSI_DB", db_path.to_string_lossy().to_string())
            .create();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("runtime tes");
        runtime.block_on(app.scope(async || {
            laravel::db::migrate().await.expect("migrasi tes");
            use crate::repositories::users;
            let mk = |name: &'static str, status: &'static str| async move {
                users::insert_user(&users::NewUser {
                    name,
                    username: name,
                    email: None,
                    password_hash: "x",
                    google_sub: None,
                    role: "karyawan",
                    position: "Karyawan",
                    phone: "",
                    address: "",
                    division: "",
                    office_id: None,
                    shift_id: None,
                    base_salary: 1,
                    account_status: status,
                })
                .await
                .expect("pengguna tes")
            };
            let admin = mk("reg-admin", "approved").await;
            let pending = mk("reg-pending", "pending").await;
            assert_eq!(users::account_status_of(pending).await, "pending");
            assert_eq!(users::pending_registrations_count().await, 1);
            // Token sesi pending tidak boleh lolos gerbang token.
            let token = users::issue_token(pending, None).await;
            assert!(users::user_by_token(&token).await.is_none());
            assert!(users::decide_registration(pending, true, admin, "").await);
            assert_eq!(users::account_status_of(pending).await, "approved");
            assert!(users::user_by_token(&token).await.is_some());
            assert!(users::user_json(pending).await["employee_number"]
                .as_str()
                .is_some_and(|v| v.starts_with("EMP-")));
            // Keputusan kedua ditolak (sudah tidak pending).
            assert!(!users::decide_registration(pending, false, admin, "").await);
        }));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
