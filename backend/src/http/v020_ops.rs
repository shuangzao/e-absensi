//! Handler v0.2.0 bagian operasi: session manager (daftar/rotasi/
//! revoke), jejak audit, antrean job + scheduler tick, backup
//! SQLite, dan status sistem. HTTPS tidak diklaim live di sini:
//! HSTS hanya dikirim bila proxy meneruskan X-Forwarded-Proto
//! https (lihat docs/V020-CHECKLIST.md untuk cara pasang TLS).

use laravel::prelude::*;
use serde_json::{json, Value};

use super::v020_common::*;
use crate::http::handlers::{body_json, err_code, query_param};
use crate::repositories::{users, v020 as repo};
use crate::services::{auth as authsvc, clock, ops_log, xmpp};

/// Hash token sesi efektif: Bearer, atau cookie admin terenkripsi
/// (didekripsi + prefix divalidasi). Logout/rotate/revoke-all
/// lewat cookie mencabut sesi cookie itu sendiri — bukan semua
/// sesi lewat prefix kosong, bukan pula tidak melakukan apa-apa.
fn current_token_hash(request: &Request) -> String {
    if let Some(token) = request
        .bearer_token()
        .map(str::trim)
        .filter(|v| !v.is_empty())
    {
        return authsvc::sha256_hex(token);
    }
    if let Some(raw) = request.cookie(ADMIN_COOKIE) {
        if let Some(token) = decrypt_cookie_value(request, ADMIN_COOKIE, raw.trim()) {
            return authsvc::sha256_hex(token.trim());
        }
    }
    String::new()
}

// ---------- Session manager ----------

pub async fn sessions_list(request: Request) -> Response {
    let user = match require_auth(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    secure_resp(
        &request,
        200,
        json!({
            "sessions": repo::sessions_for_user(uid(&user), &current_token_hash(&request)).await,
        }),
    )
}

/// POST /api/sessions/rotate — token baru, token lama dicabut.
/// Klien wajib mengganti token tersimpan dengan yang baru.
pub async fn sessions_rotate(request: Request) -> Response {
    let user = match require_auth(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let body = body_json(&request);
    let device = body["device_id"]
        .as_str()
        .map(str::trim)
        .filter(|v| !v.is_empty());
    let new_token = users::issue_token(uid(&user), device).await;
    let old_hash = current_token_hash(&request);
    repo::revoke_session_by_prefix(uid(&user), &old_hash).await;
    audit(
        &user,
        "session.rotate",
        "session",
        Some(uid(&user)),
        "",
        "",
        json!({}),
    )
    .await;
    secure_resp(
        &request,
        200,
        json!({
            "message": "Token sesi dirotasi. Token lama sudah dicabut.",
            "token": new_token,
            "expires_in_days": 30,
        }),
    )
}

/// POST /api/sessions/revoke-all {keep_current?: bool}
/// Bawaan keep_current=true agar tidak mengunci diri sendiri;
/// false = semua sesi termasuk yang ini dicabut.
pub async fn sessions_revoke_all(request: Request) -> Response {
    let user = match require_auth(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let body = body_json(&request);
    let keep_current = body["keep_current"].as_bool().unwrap_or(true);
    let current_hash = current_token_hash(&request);
    let revoked =
        repo::revoke_all_sessions(uid(&user), keep_current.then_some(current_hash.as_str())).await;
    audit(
        &user,
        "session.revoke_all",
        "session",
        Some(uid(&user)),
        "",
        "",
        json!({
            "revoked": revoked, "keep_current": keep_current,
        }),
    )
    .await;
    secure_resp(
        &request,
        200,
        json!({
            "message": format!("{revoked} sesi dicabut."),
            "revoked": revoked,
            "keep_current": keep_current,
        }),
    )
}

/// POST /api/sessions/{session_id}/revoke
pub async fn sessions_revoke(request: Request) -> Response {
    let user = match require_auth(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let Some(session_id) = request
        .path()
        .split('/')
        .filter(|part| !part.is_empty())
        .nth(2)
        .map(str::to_string)
    else {
        return not_found("Sesi tidak ditemukan.");
    };
    if session_id.len() < 16 || !session_id.chars().all(|ch| ch.is_ascii_hexdigit()) {
        return validation("session_id tidak valid.");
    }
    if repo::revoke_session_by_prefix(uid(&user), &session_id).await == 0 {
        return not_found("Sesi tidak ditemukan atau sudah dicabut.");
    }
    audit(
        &user,
        "session.revoke",
        "session",
        Some(uid(&user)),
        "",
        "",
        json!({
            "session_id": session_id,
        }),
    )
    .await;
    secure_resp(&request, 200, json!({"message": "Sesi dicabut."}))
}

/// POST /api/auth/logout — cabut token yang sedang dipakai.
pub async fn logout(request: Request) -> Response {
    let user = match require_auth(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    repo::revoke_session_by_prefix(uid(&user), &current_token_hash(&request)).await;
    secure_resp(
        &request,
        200,
        json!({"message": "Sudah keluar. Token sesi dicabut."}),
    )
}

// ---------- Audit ----------

/// GET /api/admin/audit-logs?entity_type=&entity_id=&limit=
pub async fn audit_logs_list(request: Request) -> Response {
    if let Err(r) = require_admin_like(&request).await {
        return r;
    }
    let entity_type = query_param(&request, "entity_type");
    let entity_id = query_param(&request, "entity_id").and_then(|v| v.parse::<i64>().ok());
    let items = match (entity_type, entity_id) {
        (Some(entity_type), Some(entity_id)) => repo::audit_for(&entity_type, entity_id).await,
        _ => {
            let limit = query_param(&request, "limit")
                .and_then(|v| v.parse::<u64>().ok())
                .unwrap_or(100)
                .clamp(1, 500);
            repo::audit_list(limit).await
        }
    };
    secure_resp(&request, 200, json!({"audit_logs": items}))
}

// ---------- Queue & scheduler ----------

const JOB_TYPES: [&str; 5] = [
    "cleanup_expired_tokens",
    "close_expired_surveys",
    "overdue_report",
    "backup_database",
    "log_event",
];

pub async fn jobs_list(request: Request) -> Response {
    if let Err(r) = require_owner(&request).await {
        return r;
    }
    secure_resp(
        &request,
        200,
        json!({
            "counts": repo::job_counts().await,
            "jobs": repo::jobs_list(100).await,
            "known_types": JOB_TYPES,
        }),
    )
}

/// POST /api/admin/jobs {type, payload?, delay_seconds?} (owner)
pub async fn jobs_enqueue(request: Request) -> Response {
    let user = match require_owner(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let body = body_json(&request);
    let kind = str_field(&body, "type");
    if !JOB_TYPES.contains(&kind) {
        return validation(&format!(
            "Tipe job harus salah satu dari: {}.",
            JOB_TYPES.join(", ")
        ));
    }
    if body["payload"].to_string().len() > 65_536 {
        return validation("Payload job terlalu besar.");
    }
    let delay = body["delay_seconds"]
        .as_i64()
        .unwrap_or(0)
        .clamp(0, 7 * 24 * 3600);
    match repo::enqueue_job(kind, body["payload"].clone(), delay).await {
        Some(id) => {
            audit(
                &user,
                "job.enqueue",
                "job",
                Some(id),
                "",
                "",
                json!({"type": kind}),
            )
            .await;
            secure_resp(
                &request,
                201,
                json!({
                    "message": "Job masuk antrean.",
                    "job_id": id,
                    "type": kind,
                }),
            )
        }
        None => err_code(500, "server_error", "Job gagal dimasukkan ke antrean."),
    }
}

fn backup_dir() -> std::path::PathBuf {
    std::env::var("EABSENSI_BACKUP_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| std::path::PathBuf::from("data/backups"))
}

fn sqlite_path() -> Option<std::path::PathBuf> {
    if let Ok(url) = std::env::var("DATABASE_URL") {
        let url = url.trim();
        if !url.is_empty() {
            // Hanya sqlite: yang didukung backup berkas; database
            // lain harus memakai alat backup bawaannya sendiri.
            let path = url
                .strip_prefix("sqlite:")
                .or_else(|| url.strip_prefix("sqlite://"))?;
            let path = path.split('?').next().unwrap_or(path);
            if path.is_empty() || path == ":memory:" {
                return None;
            }
            return Some(std::path::PathBuf::from(path));
        }
    }
    Some(std::path::PathBuf::from(
        std::env::var("EABSENSI_DB").unwrap_or_else(|_| "data/e-absensi.sqlite".to_string()),
    ))
}

/// Backup SQLite KONSISTEN lewat `VACUUM INTO`: snapshot satu
/// transaksi oleh SQLite sendiri, bukan salin berkas + WAL/SHM
/// terpisah yang bisa robek di tengah transaksi berjalan.
/// Mengembalikan (nama berkas, ukuran, sha256).
async fn do_backup() -> Result<(String, u64, String), String> {
    let source = sqlite_path()
        .ok_or_else(|| "Database bukan SQLite berkas; backup berkas tidak didukung.".to_string())?;
    if !source.exists() {
        return Err(format!(
            "Berkas database {} tidak ditemukan.",
            source.display()
        ));
    }
    let dir = backup_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("Direktori backup gagal dibuat: {e}"))?;
    let stamp = clock::now_utc_string().replace(['-', ':', ' '], "");
    let filename = format!("e-absensi-{stamp}-{}.sqlite", &authsvc::random_token()[..8]);
    let target = dir.join(&filename);
    // Path target dibuat server (bukan masukan pengguna); kutip
    // tunggal digandakan sesuai aturan string SQLite.
    let target_sql = target.display().to_string().replace('\'', "''");
    laravel::db::default_connection()
        .map_err(|e| format!("Koneksi database gagal: {e}"))?
        .query(laravel::db::AssertSqlSafe(format!(
            "VACUUM INTO '{target_sql}'"
        )))
        .statement()
        .await
        .map_err(|e| format!("Backup VACUUM INTO gagal: {e}"))?;
    let bytes = std::fs::read(&target).map_err(|e| format!("Hasil backup tidak terbaca: {e}"))?;
    if bytes.is_empty() {
        return Err("Hasil backup kosong.".to_string());
    }
    Ok((
        filename,
        bytes.len() as u64,
        authsvc::sha256_hex_bytes(&bytes),
    ))
}

async fn run_job(job: &Value) -> Result<Value, String> {
    let kind = job["type"].as_str().unwrap_or_default();
    let (today, _, _) = clock::now_wib();
    match kind {
        "cleanup_expired_tokens" => Ok(json!({
            "deleted_tokens": repo::cleanup_expired_tokens().await,
        })),
        "close_expired_surveys" => Ok(json!({
            "closed_surveys": repo::close_expired_surveys(&today).await,
        })),
        "overdue_report" => Ok(json!({
            "overdue_tasks": repo::overdue_task_count(&today).await,
            "overdue_loans": repo::overdue_loan_count(&today).await,
        })),
        "backup_database" => {
            let (filename, size, sha256) = do_backup().await?;
            Ok(json!({"filename": filename, "size_bytes": size, "sha256": sha256}))
        }
        "log_event" => {
            ops_log::log_event("info", "job.log_event", job["payload"].clone());
            Ok(json!({"logged": true}))
        }
        other => Err(format!("Tipe job tidak dikenal: {other}")),
    }
}

/// POST /api/internal/scheduler/tick
/// Dipanggil cron/systemd timer di VPS (mis. tiap 5 menit) dengan
/// header X-Scheduler-Secret = env SCHEDULER_SECRET, atau token
/// owner. Memproses job jatuh tempo + pemeliharaan berkala.
pub async fn scheduler_tick(request: Request) -> Response {
    let secret_ok = std::env::var("SCHEDULER_SECRET")
        .ok()
        .filter(|v| v.trim().len() >= 16)
        .is_some_and(|secret| {
            request.header("x-scheduler-secret").is_some_and(|given| {
                authsvc::constant_time_eq(given.trim().as_bytes(), secret.trim().as_bytes())
            })
        });
    let actor = if secret_ok {
        json!({"id": null, "name": "Scheduler", "position": "System"})
    } else {
        match require_owner(&request).await {
            Ok(user) => user,
            Err(_) => {
                return err_code(
                    401,
                    "scheduler_unauthorized",
                    "Scheduler tick butuh X-Scheduler-Secret yang benar atau token owner.",
                );
            }
        }
    };
    let (today, _, _) = clock::now_wib();
    // Pemeliharaan berkala setiap tick (idempoten), termasuk
    // requeue job running macet dan bersih token unlock slip.
    let requeued_jobs = repo::requeue_stuck_jobs(15 * 60).await;
    let _ = crate::repositories::security::cleanup_payslip_unlock_tokens().await;
    let deleted_tokens = repo::cleanup_expired_tokens().await;
    let closed_surveys = repo::close_expired_surveys(&today).await;
    let overdue_tasks = repo::overdue_task_count(&today).await;
    let overdue_loans = repo::overdue_loan_count(&today).await;
    // Eskalasi langkah workflow yang melewati SLA.
    let workflow_escalated = crate::application::workflow::escalate_due().await;

    let claimed = repo::claim_due_jobs(20).await;
    let mut results = Vec::new();
    for job in &claimed {
        let id = job["id"].as_i64().unwrap_or_default();
        let attempts = job["attempts"].as_i64().unwrap_or(1);
        // Timeout per job: job menggantung tidak membekukan tick;
        // kegagalan diantrekan ulang dengan backoff oleh finish_job.
        let outcome = tokio::time::timeout(std::time::Duration::from_secs(120), run_job(job))
            .await
            .unwrap_or_else(|_| Err("Job melewati batas waktu 120 detik.".to_string()));
        match outcome {
            Ok(output) => {
                repo::finish_job(id, attempts, None).await;
                results.push(json!({
                    "job_id": id, "type": job["type"],
                    "status": "done", "output": output,
                }));
            }
            Err(message) => {
                repo::finish_job(id, attempts, Some(&message)).await;
                results.push(json!({
                    "job_id": id, "type": job["type"],
                    "status": if attempts < 5 { "requeued" } else { "failed" },
                    "error": message,
                }));
            }
        }
    }
    let body = json!({
        "message": "Scheduler tick selesai.",
        "maintenance": {
            "requeued_jobs": requeued_jobs,
            "deleted_tokens": deleted_tokens,
            "closed_surveys": closed_surveys,
            "overdue_tasks": overdue_tasks,
            "overdue_loans": overdue_loans,
            "workflow_escalated": workflow_escalated,
        },
        "processed_jobs": results.len(),
        "results": results,
        "queue": repo::job_counts().await,
    });
    audit(
        &actor,
        "scheduler.tick",
        "system",
        None,
        "",
        "",
        json!({
            "processed_jobs": body["processed_jobs"],
            "deleted_tokens": deleted_tokens,
            "closed_surveys": closed_surveys,
        }),
    )
    .await;
    secure_resp(&request, 200, body)
}

// ---------- Backup & status sistem ----------

/// POST /api/admin/backup (owner) — salin SQLite sekarang.
pub async fn backup_create(request: Request) -> Response {
    let user = match require_owner(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    match do_backup().await {
        Ok((filename, size, sha256)) => {
            audit(
                &user,
                "system.backup",
                "system",
                None,
                "",
                "",
                json!({
                    "filename": filename, "size_bytes": size, "sha256": sha256,
                }),
            )
            .await;
            secure_resp(
                &request,
                201,
                json!({
                    "message": "Backup database dibuat di server.",
                    "filename": filename,
                    "size_bytes": size,
                    "sha256": sha256,
                    "backup_dir": backup_dir().display().to_string(),
                }),
            )
        }
        Err(message) => err_code(501, "backup_unsupported", &message),
    }
}

pub async fn backups_list(request: Request) -> Response {
    if let Err(r) = require_owner(&request).await {
        return r;
    }
    let mut items = Vec::new();
    if let Ok(entries) = std::fs::read_dir(backup_dir()) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.ends_with(".sqlite") {
                let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
                items.push(json!({"filename": name, "size_bytes": size}));
            }
        }
    }
    items.sort_by(|a, b| b["filename"].as_str().cmp(&a["filename"].as_str()));
    secure_resp(
        &request,
        200,
        json!({
            "backup_dir": backup_dir().display().to_string(),
            "backups": items,
        }),
    )
}

/// GET /api/admin/system/status (owner/HR)
pub async fn system_status(request: Request) -> Response {
    if let Err(r) = require_admin_like(&request).await {
        return r;
    }
    let (today, _, _) = clock::now_wib();
    let forwarded_proto = request
        .header("x-forwarded-proto")
        .and_then(|v| v.split(',').next().map(|p| p.trim().to_string()));
    let db_path = sqlite_path();
    let db_size = db_path
        .as_ref()
        .and_then(|path| std::fs::metadata(path).ok())
        .map(|m| m.len());
    secure_resp(
        &request,
        200,
        json!({
            "service": "e-absensi",
            "version": crate::VERSION,
            "date_wib": today,
            "queue": repo::job_counts().await,
            "xmpp": {
                "configured": xmpp::configured(),
                "domain": xmpp::domain(),
                "websocket_url": xmpp::websocket_url(),
            },
            "https": forwarded_proto.as_deref() == Some("https"),
            "forwarded_proto": forwarded_proto,
            "database": {
                "sqlite_path": db_path.map(|p| p.display().to_string()),
                "size_bytes": db_size,
            },
            "backup_dir": backup_dir().display().to_string(),
            "log_file_configured": std::env::var("EABSENSI_LOG_FILE")
                .is_ok_and(|v| !v.trim().is_empty()),
            "scheduler_secret_configured": std::env::var("SCHEDULER_SECRET")
                .is_ok_and(|v| v.trim().len() >= 16),
            "overdue_tasks": repo::overdue_task_count(&today).await,
            "overdue_loans": repo::overdue_loan_count(&today).await,
        }),
    )
}
