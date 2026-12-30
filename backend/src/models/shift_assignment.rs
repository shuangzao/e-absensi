use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;
use crate::models::{Shift, User};
/// Shift efektif satu pengguna pada satu tanggal (hasil tukar shift).
#[model]
pub struct ShiftAssignment {
    pub id: i64,
    pub user_id: i64,
    pub date: String,
    pub shift_id: i64,
    #[default]
    pub source: String,
    pub swap_id: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to]
    pub shift: BelongsTo<Shift>,
}
