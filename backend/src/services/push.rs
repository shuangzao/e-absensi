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
//! yang dijalankan. Pengiriman berjalan di thread pekerja khusus
//! lewat antrean terbatas, jadi request HTTP tidak pernah menunggu
//! Google. Token yang dijawab FCM `UNREGISTERED` dihapus dari tabel.
//!
//! Log hanya memuat status/kode error dan user_id — tidak pernah
//! token perangkat, access token, JWT, atau private key.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{SyncSender, TrySendError};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use rusqlite::Connection;
use serde_json::{Value, json};

use crate::repositories::{Delete, Insert, Select, col, now, query};

const FCM_SCOPE: &str = "https://www.googleapis.com/auth/firebase.messaging";
const DEFAULT_TOKEN_URI: &str = "https://oauth2.googleapis.com/token";
/// Batas antrean push; penuh = job dibuang + dicatat, request tetap jalan.
const QUEUE_CAPACITY: usize = 256;
/// Token per pengguna yang dikirimi (terbaru dulu); sisanya basi.
const MAX_TOKENS_PER_USER: i64 = 10;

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

/// Upsert token: token unik global. Token yang sama didaftarkan akun
/// lain (HP berganti pemilik) berpindah kepemilikan. Bila device_id
/// diketahui, token lama perangkat+akun yang sama dibuang (rotasi
/// token FCM tidak menumpuk baris basi).
pub fn upsert_token(
    c: &Connection,
    user_id: i64,
    token: &str,
    platform: &str,
    device_id: Option<&str>,
) -> rusqlite::Result<()> {
    Insert::into("push_tokens")
        .value("user_id", user_id)
        .value("token", token)
        .value("platform", platform)
        .value("device_id", device_id)
        .expr("created_at", now())
        .expr("updated_at", now())
        .on_conflict(
            "ON CONFLICT(token) DO UPDATE SET \
             user_id=excluded.user_id, \
             platform=excluded.platform, \
             device_id=COALESCE(excluded.device_id,push_tokens.device_id), \
             updated_at=datetime('now')",
        )
        .execute(c)?;
    if let Some(device) = device_id {
        // Kompleks: builder Delete tidak punya operator <> berparameter.
        let _ = query::complex_execute(
            c,
            "DELETE FROM push_tokens
             WHERE user_id=?1 AND device_id=?2 AND token<>?3",
            &[&user_id, &device, &token],
        );
    }
    Ok(())
}

/// Lepas token milik pengguna ini (logout/ganti akun). Idempoten:
/// mengembalikan jumlah baris terhapus, 0 bukan error.
pub fn remove_token(
    c: &Connection,
    user_id: i64,
    token: Option<&str>,
    device_id: Option<&str>,
) -> usize {
    match (token, device_id) {
        (Some(token), _) => Delete::from("push_tokens")
            .where_eq("user_id", user_id)
            .where_eq("token", token)
            .execute(c)
            .unwrap_or(0),
        (None, Some(device)) => Delete::from("push_tokens")
            .where_eq("user_id", user_id)
            .where_eq("device_id", device)
            .execute(c)
            .unwrap_or(0),
        (None, None) => 0,
    }
}

// ---------- Dispatch async (antrean + thread pekerja) ----------

struct Job {
    user_ids: Vec<i64>,
    title: String,
    body: String,
    kind: String,
}

static QUEUE: OnceLock<Option<SyncSender<Job>>> = OnceLock::new();

/// Antrekan push untuk penerima notifikasi yang baru dibuat.
/// Tidak pernah memblokir pemanggil: belum dikonfigurasi = langsung
/// kembali; antrean penuh = job dibuang dan dicatat.
pub fn dispatch(user_ids: Vec<i64>, title: &str, body: &str, kind: &str) {
    if user_ids.is_empty() || !configured() {
        return;
    }
    let sender = QUEUE.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::sync_channel::<Job>(QUEUE_CAPACITY);
        let spawned = std::thread::Builder::new()
            .name("fcm-push".to_string())
            .spawn(move || worker(rx));
        match spawned {
            Ok(_) => Some(tx),
            Err(_) => {
                eprintln!("[push] thread pekerja FCM gagal dijalankan");
                None
            }
        }
    });
    let Some(sender) = sender else { return };
    let job = Job {
        user_ids,
        title: title.to_string(),
        body: body.to_string(),
        kind: kind.to_string(),
    };
    match sender.try_send(job) {
        Ok(()) => {}
        Err(TrySendError::Full(_)) => {
            eprintln!("[push] antrean penuh, push dibuang");
        }
        Err(TrySendError::Disconnected(_)) => {
            eprintln!("[push] thread pekerja FCM berhenti, push dibuang");
        }
    }
}

fn worker(rx: std::sync::mpsc::Receiver<Job>) {
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(_) => {
            eprintln!("[push] runtime FCM gagal dibuat");
            return;
        }
    };
    // Klien bersama + timeout keras: DNS/IPv6 yang menggantung di
    // VPS tidak boleh membekukan pengiriman berikutnya.
    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(3))
        .timeout(Duration::from_secs(8))
        .build()
        .unwrap_or_default();
    while let Ok(job) = rx.recv() {
        runtime.block_on(process(&client, job));
    }
}

async fn process(client: &reqwest::Client, job: Job) {
    let Some(cfg) = config() else { return };
    // Kumpulkan token semua penerima dulu (satu query per pengguna,
    // indeks user_id); tidak ada token = tidak ada panggilan Google.
    let mut targets: Vec<(i64, i64, String)> = Vec::new(); // (user_id, row_id, token)
    {
        let c = crate::services::db::conn();
        for user_id in &job.user_ids {
            let rows = Select::table("push_tokens")
                .columns(vec![col("id"), col("token")])
                .where_eq("user_id", *user_id)
                .order_by("updated_at DESC, id DESC")
                .limit(MAX_TOKENS_PER_USER)
                .get(&c, |r| {
                    Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
                });
            targets.extend(
                rows.into_iter()
                    .map(|(row_id, token)| (*user_id, row_id, token)),
            );
        }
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
        tasks.spawn(async move {
            let outcome =
                send_one(&client, cfg, &access_token, &token, &title, &body, &kind).await;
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
        let c = crate::services::db::conn();
        for row_id in &stale {
            let _ = Delete::from("push_tokens")
                .where_eq("id", *row_id)
                .execute(&c);
        }
        eprintln!("[push] {} token UNREGISTERED dihapus", stale.len());
    }
}

enum SendOutcome {
    Delivered,
    Unregistered,
    Unauthorized,
    Failed(String),
}

fn fcm_payload(token: &str, title: &str, body: &str, kind: &str) -> Value {
    json!({
        "message": {
            "token": token,
            "notification": { "title": title, "body": body },
            "data": { "type": kind },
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
) -> SendOutcome {
    let url = format!(
        "https://fcm.googleapis.com/v1/projects/{}/messages:send",
        cfg.project_id
    );
    let response = client
        .post(url)
        .bearer_auth(access_token)
        .timeout(Duration::from_secs(5))
        .json(&fcm_payload(token, title, body, kind))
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
        let p = fcm_payload("tok", "Judul", "Isi", "approval");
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
        let c = Connection::open_in_memory().expect("db memori");
        // Kompleks: DDL skema tes, bukan query data.
        query::complex_execute(
            &c,
            "CREATE TABLE push_tokens(
               id INTEGER PRIMARY KEY AUTOINCREMENT,
               user_id INTEGER NOT NULL,
               token TEXT NOT NULL UNIQUE,
               platform TEXT NOT NULL DEFAULT 'android',
               device_id TEXT,
               created_at TEXT, updated_at TEXT)",
            &[],
        )
        .expect("skema tes");
        let count = |c: &Connection| -> i64 {
            Select::table("push_tokens").count(c)
        };
        upsert_token(&c, 1, "token-lama-1234567890", "android", Some("device-1"))
            .expect("upsert awal");
        // Rotasi token di perangkat yang sama: baris lama dibuang.
        upsert_token(&c, 1, "token-baru-1234567890", "android", Some("device-1"))
            .expect("upsert rotasi");
        assert_eq!(count(&c), 1);
        // Token sama didaftarkan akun lain: kepemilikan berpindah.
        upsert_token(&c, 2, "token-baru-1234567890", "android", Some("device-1"))
            .expect("upsert pindah");
        assert_eq!(count(&c), 1);
        let owner: i64 = Select::table("push_tokens")
            .columns(vec![col("user_id")])
            .first(&c, |r| r.get(0))
            .expect("pemilik");
        assert_eq!(owner, 2);
        // Unregister hanya menghapus milik sendiri, idempoten.
        assert_eq!(remove_token(&c, 1, Some("token-baru-1234567890"), None), 0);
        assert_eq!(remove_token(&c, 2, Some("token-baru-1234567890"), None), 1);
        assert_eq!(remove_token(&c, 2, Some("token-baru-1234567890"), None), 0);
    }
}
