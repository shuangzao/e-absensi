use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;
use crate::models::User;
/// Jejak sinkronisasi offline: client_event_id unik per pengguna
/// membuat pengiriman ulang idempoten (hasil lama dikembalikan).
#[model]
pub struct AttendanceSyncEvent {
    pub id: i64,
    pub user_id: i64,
    pub client_event_id: String,
    pub kind: String,
    pub recorded_at: String,
    pub status: String,
    #[default]
    pub result: String,
    pub attendance_id: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    #[belongs_to]
    pub user: BelongsTo<User>,
}
