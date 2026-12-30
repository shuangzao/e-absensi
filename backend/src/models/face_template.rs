use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;
use crate::models::User;

/// Template wajah terdaftar (landmark ternormalisasi atau embedding).
/// Foto mentah pendaftaran tidak disimpan; hanya hash selfie-nya.
#[model]
pub struct FaceTemplate {
    pub id: i64,
    pub user_id: i64,
    pub template: String,
    pub template_hash: String,
    pub selfie_hash: Option<String>,
    #[default]
    pub dimension: i64,
    #[default]
    pub mode: String,
    #[default]
    pub template_version: i64,
    pub pin_hash: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    #[belongs_to]
    pub user: BelongsTo<User>,
}
