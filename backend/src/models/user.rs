use crate::models::{Attendance, FaceTemplate, LeaveRequest, Notification, Overtime, Token};
use laravel::model::{HasMany, model};
use laravel::time::Timestamp;
#[model]
pub struct User {
    pub id: i64,
    pub name: String,
    pub username: String,
    pub email: Option<String>,
    pub password_hash: String,
    pub google_sub: Option<String>,
    #[default]
    pub role: String,
    #[default]
    pub position: String,
    pub employee_number: Option<String>,
    pub avatar_path: Option<String>,
    #[default]
    pub phone: String,
    #[default]
    pub address: String,
    #[default]
    pub division: String,
    pub office_id: Option<i64>,
    pub shift_id: Option<i64>,
    pub supervisor_id: Option<i64>,
    pub division_id: Option<i64>,
    #[default]
    pub base_salary: i64,
    pub device_id: Option<String>,
    pub device_bound_at: Option<Timestamp>,
    #[default]
    pub device_flagged: bool,
    #[default]
    pub account_status: String,
    pub registration_reviewed_by: Option<i64>,
    pub registration_reviewed_at: Option<Timestamp>,
    pub registration_review_note: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    #[has_many]
    pub tokens: HasMany<Token>,
    #[has_many]
    pub attendances: HasMany<Attendance>,
    #[has_many]
    pub leave_requests: HasMany<LeaveRequest>,
    #[has_many]
    pub overtimes: HasMany<Overtime>,
    #[has_many]
    pub notifications: HasMany<Notification>,
    #[has_many]
    pub face_templates: HasMany<FaceTemplate>,
}
