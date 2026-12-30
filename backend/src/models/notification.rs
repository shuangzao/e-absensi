use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;
use crate::models::User;
#[model]
pub struct Notification {
    pub id: i64,
    pub user_id: i64,
    pub title: String,
    #[default]
    pub body: String,
    #[default]
    pub r#type: String,
    #[default]
    pub is_read: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    #[belongs_to]
    pub user: BelongsTo<User>,
}
