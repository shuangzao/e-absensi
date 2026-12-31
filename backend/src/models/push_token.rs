use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;
use crate::models::User;
#[model]
pub struct PushToken {
    pub id: i64,
    pub user_id: i64,
    pub token: String,
    #[default]
    pub platform: String,
    pub device_id: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    #[belongs_to]
    pub user: BelongsTo<User>,
}
