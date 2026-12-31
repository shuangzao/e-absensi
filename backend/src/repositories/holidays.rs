//! Repository hari libur: presenter JSON + simpan/hapus admin +
//! cek libur untuk rekap/dashboard.

use laravel::db::{self, col, values};
use serde_json::{Value, json};

use super::now_string;
use crate::models::Holiday;
use crate::services::{clock, files};

#[derive(db::FromRow)]
struct HolidayRow {
    id: i64,
    date: String,
    name: String,
    description: String,
    created_by: Option<i64>,
    created_at: Option<String>,
    updated_at: Option<String>,
    letter_name: Option<String>,
    letter_url: Option<String>,
    letter_path: Option<String>,
}

impl HolidayRow {
    fn into_json(self) -> Value {
        let letter_url = match files::url_of("letters", self.letter_path.as_deref()) {
            Some(url) => Some(url),
            None => self.letter_url,
        };
        json!({
            "id": self.id, "date": self.date,
            "name": self.name, "description": self.description,
            "created_by": self.created_by,
            "created_at": self.created_at,
            "updated_at": self.updated_at,
            "letter_name": self.letter_name,
            "letter_url": letter_url,
        })
    }
}

fn holiday_query() -> db::Builder {
    db::table("holidays").select([
        "id", "date", "name", "description", "created_by",
        "created_at", "updated_at", "letter_name", "letter_url",
        "letter_path",
    ])
}

pub async fn holiday_json(id: i64) -> Value {
    holiday_query()
        .filter(col("id").eq(id))
        .first::<HolidayRow>()
        .await
        .ok()
        .flatten()
        .map(HolidayRow::into_json)
        .unwrap_or_else(|| json!(null))
}

pub async fn holidays_in_month(month: &str) -> Vec<Value> {
    let (start, end) = clock::month_range(month);
    holiday_query()
        .filter(col("date").ge(start) & col("date").lt(end))
        .order_by(col("date").asc())
        .get::<HolidayRow>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(HolidayRow::into_json)
        .collect()
}

pub async fn all_holidays() -> Vec<Value> {
    holiday_query()
        .order_by(col("date").asc())
        .get::<HolidayRow>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(HolidayRow::into_json)
        .collect()
}

/// (tanggal, nama) hari libur satu bulan untuk rekap.
pub async fn holiday_dates(month: &str) -> Vec<(String, String)> {
    let (start, end) = clock::month_range(month);
    #[derive(db::FromRow)]
    struct Row {
        date: String,
        name: String,
    }
    db::table("holidays")
        .select(["date", "name"])
        .filter(col("date").ge(start) & col("date").lt(end))
        .order_by(col("date").asc())
        .get::<Row>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|r| (r.date, r.name))
        .collect()
}

/// Nama hari libur pada tanggal, bila libur.
pub async fn is_holiday(date: &str) -> Option<String> {
    Holiday::query()
        .filter(Holiday::date.eq(date))
        .value(Holiday::name)
        .await
        .ok()
        .flatten()
}

pub struct HolidayInput<'a> {
    pub date: &'a str,
    pub name: &'a str,
    pub description: &'a str,
    pub letter_name: Option<String>,
    pub letter_url: Option<String>,
    pub letter_path: Option<String>,
    pub created_by: i64,
}

pub enum SaveHolidayResult {
    Saved(i64),
    NotFound,
    Conflict,
}

pub async fn save_holiday(id: Option<i64>, item: &HolidayInput<'_>) -> SaveHolidayResult {
    let now = now_string();
    match id {
        Some(id) => {
            match db::table("holidays")
                .filter(col("id").eq(id))
                .update(values! {
                    date: item.date,
                    name: item.name,
                    description: item.description,
                    letter_name: item.letter_name.clone(),
                    letter_url: item.letter_url.clone(),
                    letter_path: item.letter_path.clone(),
                    updated_at: now,
                })
                .await
            {
                Ok(0) => SaveHolidayResult::NotFound,
                Ok(_) => SaveHolidayResult::Saved(id),
                Err(_) => SaveHolidayResult::Conflict,
            }
        }
        None => {
            match db::table("holidays")
                .insert_get_id(
                    values! {
                        date: item.date,
                        name: item.name,
                        description: item.description,
                        letter_name: item.letter_name.clone(),
                        letter_url: item.letter_url.clone(),
                        letter_path: item.letter_path.clone(),
                        created_by: item.created_by,
                        created_at: now.clone(),
                        updated_at: now,
                    },
                    "id",
                )
                .await
            {
                Ok(id) => SaveHolidayResult::Saved(id),
                Err(_) => SaveHolidayResult::Conflict,
            }
        }
    }
}

pub async fn holiday_letter_path(id: i64) -> Option<String> {
    Holiday::query()
        .filter(Holiday::id.eq(id))
        .value(Holiday::letter_path)
        .await
        .ok()
        .flatten()
        .flatten()
}

/// Hapus hari libur: Ok(jumlah terhapus) / Err(()) gagal.
pub async fn delete_holiday(id: i64) -> Result<u64, ()> {
    Holiday::query()
        .filter(Holiday::id.eq(id))
        .delete()
        .await
        .map_err(|_| ())
}
