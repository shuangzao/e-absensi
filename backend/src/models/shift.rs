use laravel::model::model;
use laravel::time::Timestamp;
#[model]
pub struct Shift {
    pub id: i64,
    pub name: String,
    pub start_time: String,
    pub end_time: String,
    #[default]
    pub late_tolerance_minutes: i64,
    #[default]
    pub break_start_time: String,
    #[default]
    pub break_end_time: String,
    #[default]
    pub break_duration_minutes: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
