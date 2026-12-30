use laravel::model::model;
use laravel::time::Timestamp;
#[model]
pub struct AppSetting {
    #[key]
    pub key: String,
    pub value: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
