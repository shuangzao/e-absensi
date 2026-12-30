use laravel::model::model;
use laravel::time::Timestamp;
#[model]
pub struct Office {
    pub id: i64,
    pub name: String,
    #[default]
    pub address: String,
    pub latitude: f64,
    pub longitude: f64,
    #[default]
    pub radius_m: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
