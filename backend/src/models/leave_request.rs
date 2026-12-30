use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;
use crate::models::User;
#[model]
pub struct LeaveRequest {
    pub id: i64,
    pub user_id: i64,
    pub r#type: String,
    pub start_date: String,
    pub end_date: String,
    #[default]
    pub reason: String,
    #[default]
    pub status: String,
    pub attachment_name: Option<String>,
    pub attachment_path: Option<String>,
    pub attachment_mime: Option<String>,
    pub reviewed_by: Option<i64>,
    pub reviewed_at: Option<Timestamp>,
    pub review_note: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    #[belongs_to]
    pub user: BelongsTo<User>,
}
