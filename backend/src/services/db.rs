//! Boot database: migrasi bawaan Laravel-Rust + seed idempoten.
//!
//! Skema dimiliki `database/migrations` (dijalankan lewat
//! `laravel::db::migrate()` saat boot, sebelum serve), bukan DDL
//! raw di sini. Migrasi ter-guard has_table/has_column sehingga
//! database production lama (SQLite existing) tetap kompatibel:
//! nama tabel/kolom tidak berubah dan data tidak dihapus.
//! Seed kantor/shift lewat seeder bawaan (ORM upsert), tarif
//! lembur + admin env + nomor pegawai lewat repository.

use std::path::PathBuf;

use crate::repositories::{notifications, offices, settings, users};

pub fn selfie_dir() -> PathBuf {
    std::env::var("EABSENSI_SELFIE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("data/selfies"))
}

pub fn default_base_salary() -> i64 {
    std::env::var("DEFAULT_BASE_SALARY")
        .ok()
        .and_then(|v| v.trim().parse::<i64>().ok())
        .filter(|v| *v > 0)
        .unwrap_or(5_000_000)
}

/// Migrasi + seed saat boot (idempoten, aman tiap restart di atas
/// database yang sudah ada). Dipanggil dari hook `booted` di
/// app.rs hanya untuk serve, bukan perintah console.
pub async fn init() -> laravel::Result<()> {
    let _ = std::fs::create_dir_all(selfie_dir());
    for kind in ["avatars", "attachments", "letters"] {
        let _ = std::fs::create_dir_all(
            crate::services::files::upload_dir().join(kind),
        );
    }
    // Direktori berkas database harus ada sebelum pool membuka
    // SQLite (mode=rwc membuat berkas, bukan direktorinya).
    if std::env::var_os("DATABASE_URL").is_none() {
        let path = std::env::var("EABSENSI_DB")
            .unwrap_or_else(|_| "data/e-absensi.sqlite".to_string());
        if let Some(parent) = PathBuf::from(&path).parent() {
            if !parent.as_os_str().is_empty() {
                let _ = std::fs::create_dir_all(parent);
            }
        }
    }
    laravel::db::migrate().await?;
    // Seed kantor + shift bawaan (seeder bawaan, ORM upsert).
    crate::seeders::database().await?;
    settings::seed_defaults().await;
    // Definisi workflow bertingkat bawaan (sekali, saat kosong).
    crate::application::workflow::seed_defaults().await;
    notifications::normalize_legacy_types().await;
    seed_admin().await;
    // Pengguna lama yang belum punya nomor pegawai diisi sekarang
    // (urut id, tahun dari created_at) agar formatnya seragam.
    users::backfill_employee_numbers().await;
    Ok(())
}

/// Admin awal hanya dari env ADMIN_USERNAME/ADMIN_PASSWORD (tidak
/// ada kata sandi bawaan yang tertanam di kode/binary). Upsert:
/// mengganti ADMIN_PASSWORD di env lalu restart = rotasi kata
/// sandi admin. Username env yang berganti membuat admin baru;
/// admin lama tidak dihapus otomatis (hapus manual bila perlu).
async fn seed_admin() {
    let username = std::env::var("ADMIN_USERNAME").unwrap_or_default();
    let password = std::env::var("ADMIN_PASSWORD").unwrap_or_default();
    if username.trim().len() < 3 || password.len() < 8 {
        return;
    }
    let hash = crate::services::auth::hash_password(&password);
    users::upsert_admin(
        username.trim(),
        &hash,
        offices::first_office_id().await,
        offices::first_shift_id().await,
        default_base_salary(),
    )
    .await;
}

/// Buat notifikasi dalam aplikasi + antrekan push FCM
/// (non-blocking; belum dikonfigurasi = langsung kembali).
pub async fn notify(user_id: i64, title: &str, body: &str, kind: &str) {
    notify_target(user_id, title, body, kind, None, None).await;
}

/// Notifikasi dengan target deep link: payload push dan daftar
/// in-app sama-sama membawa target_type+target_id.
pub async fn notify_target(
    user_id: i64,
    title: &str,
    body: &str,
    kind: &str,
    target_type: Option<&str>,
    target_id: Option<i64>,
) {
    if notifications::insert_notification_target(
        user_id, title, body, kind, target_type, target_id,
    )
    .await
    {
        crate::services::push::dispatch_target(
            vec![user_id],
            title,
            body,
            notifications::notification_type(kind),
            target_type.map(str::to_string),
            target_id,
        );
    }
}
