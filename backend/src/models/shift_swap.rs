use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;
use crate::models::User;
/// Tukar shift satu tanggal: rekan menerima dulu, lalu atasan/admin
/// menyetujui; hasil akhirnya shift_assignments untuk dua pihak.
#[model]
pub struct ShiftSwap {
    pub id: i64,
    pub requester_id: i64,
    pub target_user_id: i64,
    pub date: String,
    pub requester_shift_id: Option<i64>,
    pub target_shift_id: Option<i64>,
    #[default]
    pub reason: String,
    #[default]
    pub status: String,
    pub target_responded_at: Option<Timestamp>,
    pub reviewed_by: Option<i64>,
    pub reviewed_at: Option<Timestamp>,
    pub review_note: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    #[belongs_to]
    pub requester: BelongsTo<User>,
    #[belongs_to]
    pub target_user: BelongsTo<User>,
}
