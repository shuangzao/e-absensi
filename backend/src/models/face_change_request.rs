use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;
use crate::models::User;
/// Pengajuan ganti wajah: template baru menunggu approval admin,
/// template lama tetap aktif sampai disetujui.
#[model]
pub struct FaceChangeRequest {
    pub id: i64,
    pub user_id: i64,
    pub new_template: String,
    pub new_template_hash: String,
    pub selfie_hash: Option<String>,
    #[default]
    pub dimension: i64,
    #[default]
    pub mode: String,
    #[default]
    pub template_version: i64,
    #[default]
    pub status: String,
    pub reviewed_by: Option<i64>,
    pub reviewed_at: Option<Timestamp>,
    pub review_note: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    #[belongs_to]
    pub user: BelongsTo<User>,
}
