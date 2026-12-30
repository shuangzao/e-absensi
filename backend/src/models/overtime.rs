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
    pub attachment_name: Option<String>,
    pub attachment_path: Option<String>,
    pub attachment_mime: Option<String>,
    #[default]
    pub source: String,
    pub attendance_id: Option<i64>,
    #[default]
    pub minutes: i64,
    pub evidence_selfie_path: Option<String>,
    pub evidence_selfie_hash: Option<String>,
    pub evidence_lat: Option<f64>,
    pub evidence_lng: Option<f64>,
    #[default]
    pub base_salary_snapshot: i64,
    #[default]
    pub rate_divisor: f64,
    #[default]
    pub first_multiplier: f64,
    #[default]
    pub next_multiplier: f64,
    #[default]
    pub hourly_rate: f64,
    #[default]
    pub first_hours: f64,
    #[default]
    pub next_hours: f64,
    #[default]
    pub first_amount: i64,
    #[default]
    pub next_amount: i64,
    pub reviewed_by: Option<i64>,
    pub reviewed_at: Option<Timestamp>,
    pub review_note: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    #[belongs_to]
    pub user: BelongsTo<User>,
}
