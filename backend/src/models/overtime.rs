use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;
use crate::models::User;
#[model]
pub struct Overtime {
    pub id: i64,
    pub user_id: i64,
    pub date: String,
    pub start_time: String,
    pub end_time: String,
    #[default]
    pub hours: f64,
    #[default]
    pub reason: String,
    #[default]
    pub status: String,
    #[default]
    pub amount: i64,
    pub reviewed_by: Option<i64>,
    pub reviewed_at: Option<Timestamp>,
    pub review_note: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    #[belongs_to]
    pub user: BelongsTo<User>,
}
