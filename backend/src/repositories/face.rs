//! Repository wajah: template terdaftar + PIN, pengajuan ganti
//! wajah pending, dan reset admin.

use laravel::db::{self, col, values};

use super::now_string;
use crate::models::{FaceChangeRequest, FaceTemplate};

/// Status pendaftaran wajah pengguna, bila terdaftar:
/// (dimension, mode, template_version, created_at, updated_at,
/// pin_set).
pub async fn face_status_row(
    user_id: i64,
) -> Option<(i64, String, i64, Option<String>, Option<String>, bool, bool)> {
    #[derive(db::FromRow)]
    struct Row {
        dimension: i64,
        mode: String,
        template_version: i64,
        created_at: Option<String>,
        updated_at: Option<String>,
        pin_hash: Option<String>,
        formal_verified: i64,
    }
    db::table("face_templates")
        .select([
            "dimension",
            "mode",
            "template_version",
            "created_at",
            "updated_at",
            "pin_hash",
            "formal_verified",
        ])
        .filter(col("user_id").eq(user_id))
        .first::<Row>()
        .await
        .ok()
        .flatten()
        .map(|r| {
            (
                r.dimension,
                r.mode,
                r.template_version,
                r.created_at,
                r.updated_at,
                r.pin_hash.is_some(),
                r.formal_verified == 1,
            )
        })
}

/// Hash PIN pengguna terdaftar: None = belum enroll,
/// Some(None) = terdaftar sebelum PIN ada.
pub async fn existing_pin_hash(user_id: i64) -> Option<Option<String>> {
    FaceTemplate::query()
        .filter(FaceTemplate::user_id.eq(user_id))
        .value(FaceTemplate::pin_hash)
        .await
        .ok()
        .flatten()
}

/// (template_json, mode) wajah terdaftar untuk verifikasi.
pub async fn enrolled_template(user_id: i64) -> Option<(String, String)> {
    #[derive(db::FromRow)]
    struct Row {
        template: String,
        mode: String,
    }
    db::table("face_templates")
        .select(["template", "mode"])
        .filter(col("user_id").eq(user_id))
        .first::<Row>()
        .await
        .ok()
        .flatten()
        .map(|r| (r.template, r.mode))
}

pub struct NewFaceTemplate<'a> {
    pub user_id: i64,
    pub template: &'a str,
    pub template_hash: &'a str,
    pub selfie_hash: Option<&'a str>,
    pub dimension: i64,
    pub mode: &'a str,
    pub template_version: i64,
    pub pin_hash: &'a str,
    pub formal_checks: Option<&'a str>,
}

pub async fn insert_face_template(item: &NewFaceTemplate<'_>) -> bool {
    let now = now_string();
    db::table("face_templates")
        .insert(values! {
            user_id: item.user_id,
            template: item.template,
            template_hash: item.template_hash,
            selfie_hash: item.selfie_hash,
            dimension: item.dimension,
            mode: item.mode,
            template_version: item.template_version,
            pin_hash: item.pin_hash,
            formal_checks: item.formal_checks,
            formal_verified: if item.formal_checks.is_some() { 1i64 } else { 0 },
            created_at: now.clone(),
            updated_at: now,
        })
        .await
        .is_ok()
}

/// Akun lama sebelum PIN ada: PIN pertama yang dikirim menjadi
/// PIN-nya.
pub async fn set_pin_hash(user_id: i64, pin_hash: &str) {
    let _ = db::table("face_templates")
        .filter(col("user_id").eq(user_id))
        .update(values! {
            pin_hash: pin_hash,
            updated_at: now_string(),
        })
        .await;
}

/// Pengajuan ganti wajah pending terbaru pengguna, bila ada.
pub async fn pending_face_change_id(user_id: i64) -> Option<i64> {
    FaceChangeRequest::query()
        .filter(FaceChangeRequest::user_id.eq(user_id) & FaceChangeRequest::status.eq("pending"))
        .order_by(FaceChangeRequest::id.desc())
        .value(FaceChangeRequest::id)
        .await
        .ok()
        .flatten()
}

pub struct FaceChangeInput<'a> {
    pub user_id: i64,
    pub new_template: &'a str,
    pub new_template_hash: &'a str,
    pub selfie_hash: Option<&'a str>,
    pub dimension: i64,
    pub mode: &'a str,
    pub template_version: i64,
    pub formal_checks: Option<&'a str>,
}

/// Simpan pengajuan ganti wajah: satu pending per pengguna,
/// pengajuan terbaru menggantikan yang lama. Mengembalikan id.
pub async fn save_face_change(item: &FaceChangeInput<'_>) -> Option<i64> {
    let now = now_string();
    if let Some(id) = pending_face_change_id(item.user_id).await {
        return db::table("face_change_requests")
            .filter(col("id").eq(id))
            .update(values! {
                new_template: item.new_template,
                new_template_hash: item.new_template_hash,
                selfie_hash: item.selfie_hash,
                dimension: item.dimension,
                mode: item.mode,
                template_version: item.template_version,
                formal_checks: item.formal_checks,
                updated_at: now,
            })
            .await
            .ok()
            .map(|_| id);
    }
    db::table("face_change_requests")
        .insert_get_id(
            values! {
                user_id: item.user_id,
                new_template: item.new_template,
                new_template_hash: item.new_template_hash,
                selfie_hash: item.selfie_hash,
                dimension: item.dimension,
                mode: item.mode,
                template_version: item.template_version,
                formal_checks: item.formal_checks,
                status: "pending",
                created_at: now.clone(),
                updated_at: now,
            },
            "id",
        )
        .await
        .ok()
}

/// Terapkan ganti wajah yang disetujui: template diganti,
/// pin_hash tidak disentuh.
pub async fn apply_face_change(id: i64) {
    #[derive(db::FromRow)]
    struct Row {
        user_id: i64,
        new_template: String,
        new_template_hash: String,
        selfie_hash: Option<String>,
        dimension: i64,
        mode: String,
        template_version: i64,
        formal_checks: Option<String>,
    }
    let row = db::table("face_change_requests")
        .select([
            "user_id",
            "new_template",
            "new_template_hash",
            "selfie_hash",
            "dimension",
            "mode",
            "template_version",
            "formal_checks",
        ])
        .filter(col("id").eq(id))
        .first::<Row>()
        .await
        .ok()
        .flatten();
    if let Some(row) = row {
        let _ = db::table("face_templates")
            .filter(col("user_id").eq(row.user_id))
            .update(values! {
                template: row.new_template,
                template_hash: row.new_template_hash,
                selfie_hash: row.selfie_hash,
                dimension: row.dimension,
                mode: row.mode,
                template_version: row.template_version,
                formal_verified: if row.formal_checks.is_some() { 1i64 } else { 0 },
                formal_checks: row.formal_checks,
                updated_at: now_string(),
            })
            .await;
    }
}

/// Reset wajah admin: hapus template + PIN + pengajuan pending.
pub async fn reset_face_data(user_id: i64) {
    let _ = FaceTemplate::query()
        .filter(FaceTemplate::user_id.eq(user_id))
        .delete()
        .await;
    let _ = FaceChangeRequest::query()
        .filter(FaceChangeRequest::user_id.eq(user_id) & FaceChangeRequest::status.eq("pending"))
        .delete()
        .await;
}
