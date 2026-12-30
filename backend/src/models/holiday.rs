use laravel::model::model;
use laravel::time::Timestamp;
#[model]
pub struct Holiday {
    pub id: i64,
    pub date: String,
    pub name: String,
    #[default]
    pub description: String,
    pub letter_name: Option<String>,
    pub letter_url: Option<String>,
    pub letter_path: Option<String>,
    pub created_by: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
