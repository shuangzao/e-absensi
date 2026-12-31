use crate::models::{Office, User};
use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;
#[model]
pub struct Attendance {
    pub id: i64,
    pub user_id: i64,
    pub office_id: i64,
    pub shift_id: Option<i64>,
    pub date: String,
    pub check_in_at: Option<Timestamp>,
    pub check_out_at: Option<Timestamp>,
    pub check_in_lat: Option<f64>,
    pub check_in_lng: Option<f64>,
    pub check_in_distance_m: Option<f64>,
    pub check_out_lat: Option<f64>,
    pub check_out_lng: Option<f64>,
    pub check_out_distance_m: Option<f64>,
    #[default]
    pub status: String,
    #[default]
    pub late_minutes: i64,
    #[default]
    pub work_minutes: i64,
    pub selfie_in_path: Option<String>,
    pub selfie_in_hash: Option<String>,
    pub selfie_out_path: Option<String>,
    pub selfie_out_hash: Option<String>,
    pub break_start_at: Option<Timestamp>,
    pub break_end_at: Option<Timestamp>,
    #[default]
    pub break_minutes: i64,
    #[default]
    pub approval_status: String,
    pub reviewed_by: Option<i64>,
    pub reviewed_at: Option<Timestamp>,
    pub review_note: Option<String>,
    pub device_id: Option<String>,
    pub face_score: Option<f64>,
    #[default]
    pub face_verified: bool,
    pub face_template_hash_in: Option<String>,
    pub face_template_hash_out: Option<String>,
    pub note: Option<String>,
    pub outside_reason: Option<String>,
    pub outside_kind: Option<String>,
    #[default]
    pub outside_minutes: i64,
    #[default]
    pub work_mode: String,
    pub wfh_request_id: Option<i64>,
    #[default]
    pub is_outside_hours: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to]
    pub office: BelongsTo<Office>,
}
