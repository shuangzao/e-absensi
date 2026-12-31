use crate::models::User;
use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;
#[model]
pub struct Token {
    #[key]
    pub token_hash: String,
    pub user_id: i64,
    pub device_id: Option<String>,
    pub expires_at: Option<Timestamp>,
    pub last_seen_at: Option<Timestamp>,
    pub revoked_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    #[belongs_to]
    pub user: BelongsTo<User>,
}
