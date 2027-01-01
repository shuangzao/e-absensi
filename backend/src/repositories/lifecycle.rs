//! Repository lifecycle karyawan (identitas, status
//! kepegawaian, keluarga, pendidikan, riwayat peristiwa).
//! Diekstrak dari branch payroll v0.2.3 TANPA perhitungan
//! PPh 21/BPJS/THR (dicatat saja atas perintah Dadan).
//! Semua akses lewat query builder bawaan Laravel-Rust.

use laravel::db::{self, col, values};
use serde_json::{Value, json};

use super::now_string;

macro_rules! row {
    ($name:ident { $($field:ident: $ty:ty),* $(,)? }) => {
        #[derive(db::FromRow)]
        struct $name { $($field: $ty),* }
        impl $name {
            fn into_json(self) -> Value {
                json!({ $(stringify!($field): self.$field),* })
            }
        }
    };
}

// ---------- Karyawan: field identitas + lifecycle ----------

row!(EmployeeLifecycleRow {
    id: i64,
    name: String,
    employee_number: Option<String>,
    position: String,
    division: String,
    role: String,
    base_salary: i64,
    nik: Option<String>,
    birth_place: Option<String>,
    birth_date: Option<String>,
    gender: Option<String>,
    marital_status: Option<String>,
    religion: Option<String>,
    join_date: Option<String>,
    employment_type: String,
    contract_start: Option<String>,
    contract_end: Option<String>,
    probation_end: Option<String>,
    resign_date: Option<String>,
    employment_status: String,
});

const EMPLOYEE_COLUMNS: [&str; 20] = [
    "id",
    "name",
    "employee_number",
    "position",
    "division",
    "role",
    "base_salary",
    "nik",
    "birth_place",
    "birth_date",
    "gender",
    "marital_status",
    "religion",
    "join_date",
    "employment_type",
    "contract_start",
    "contract_end",
    "probation_end",
    "resign_date",
    "employment_status",
];

pub async fn employee_lifecycle(id: i64) -> Value {
    db::table("users")
        .select(EMPLOYEE_COLUMNS)
        .filter(col("id").eq(id))
        .first::<EmployeeLifecycleRow>()
        .await
        .ok()
        .flatten()
        .map(EmployeeLifecycleRow::into_json)
        .unwrap_or_else(|| json!(null))
}

#[derive(Default)]
pub struct LifecycleUpdate {
    pub nik: Option<String>,
    pub birth_place: Option<String>,
    pub birth_date: Option<String>,
    pub gender: Option<String>,
    pub marital_status: Option<String>,
    pub religion: Option<String>,
    pub join_date: Option<String>,
    pub employment_type: Option<String>,
    pub contract_start: Option<String>,
    pub contract_end: Option<String>,
    pub probation_end: Option<String>,
    pub resign_date: Option<String>,
    pub employment_status: Option<String>,
}

/// Perbarui hanya field yang dikirim (None = tidak diubah).
/// String kosong dari handler sudah dinormalkan menjadi None
/// untuk field opsional yang boleh dikosongkan lewat sentinel
/// `Some("")` -> disimpan NULL di sini untuk kolom nullable.
pub async fn update_employee_lifecycle(id: i64, u: &LifecycleUpdate) -> u64 {
    let current = employee_lifecycle(id).await;
    if current.is_null() {
        return 0;
    }
    let text = |new: &Option<String>, key: &str| -> Option<String> {
        match new {
            Some(v) if v.is_empty() => None,
            Some(v) => Some(v.clone()),
            None => current[key].as_str().map(str::to_string),
        }
    };
    let req_text = |new: &Option<String>, key: &str| -> String {
        new.clone()
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| current[key].as_str().unwrap_or_default().to_string())
    };
    db::table("users")
        .filter(col("id").eq(id))
        .update(values! {
            nik: text(&u.nik, "nik"),
            birth_place: text(&u.birth_place, "birth_place"),
            birth_date: text(&u.birth_date, "birth_date"),
            gender: text(&u.gender, "gender"),
            marital_status: text(&u.marital_status, "marital_status"),
            religion: text(&u.religion, "religion"),
            join_date: text(&u.join_date, "join_date"),
            employment_type: req_text(&u.employment_type, "employment_type"),
            contract_start: text(&u.contract_start, "contract_start"),
            contract_end: text(&u.contract_end, "contract_end"),
            probation_end: text(&u.probation_end, "probation_end"),
            resign_date: text(&u.resign_date, "resign_date"),
            employment_status: req_text(&u.employment_status, "employment_status"),
            updated_at: now_string(),
        })
        .await
        .unwrap_or(0)
}

// ---------- Keluarga / pendidikan / riwayat ----------

row!(FamilyRow {
    id: i64, user_id: i64, name: String, relation: String,
    birth_date: Option<String>, occupation: Option<String>,
    is_dependent: bool,
});
row!(EducationRow {
    id: i64, user_id: i64, level: String, institution: String,
    major: Option<String>, graduation_year: Option<i64>,
});
row!(EventRow {
    id: i64, user_id: i64, event_type: String, effective_date: String,
    from_value: Option<String>, to_value: Option<String>,
    note: Option<String>, created_by: Option<i64>,
    created_by_name: Option<String>, created_by_position: Option<String>,
    created_by_employee_number: Option<String>,
    created_at: Option<String>,
});

pub async fn family_list(user_id: i64) -> Vec<Value> {
    db::table("employee_family")
        .select([
            "id",
            "user_id",
            "name",
            "relation",
            "birth_date",
            "occupation",
            "is_dependent",
        ])
        .filter(col("user_id").eq(user_id))
        .order_by(col("id").asc())
        .get::<FamilyRow>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(FamilyRow::into_json)
        .collect()
}

pub async fn family_insert(
    user_id: i64,
    name: &str,
    relation: &str,
    birth_date: Option<&str>,
    occupation: Option<&str>,
    is_dependent: bool,
) -> Option<i64> {
    let now = now_string();
    db::table("employee_family")
        .insert(values! {
            user_id: user_id, name: name, relation: relation,
            birth_date: birth_date, occupation: occupation,
            is_dependent: is_dependent,
            created_at: now.clone(), updated_at: now,
        })
        .await
        .ok()
        .map(|id| id as i64)
}

pub async fn family_delete(user_id: i64, id: i64) -> u64 {
    db::table("employee_family")
        .filter(col("id").eq(id) & col("user_id").eq(user_id))
        .delete()
        .await
        .unwrap_or(0)
}

pub async fn education_list(user_id: i64) -> Vec<Value> {
    db::table("employee_education")
        .select([
            "id",
            "user_id",
            "level",
            "institution",
            "major",
            "graduation_year",
        ])
        .filter(col("user_id").eq(user_id))
        .order_by(col("graduation_year").desc())
        .get::<EducationRow>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(EducationRow::into_json)
        .collect()
}

pub async fn education_insert(
    user_id: i64,
    level: &str,
    institution: &str,
    major: Option<&str>,
    graduation_year: Option<i64>,
) -> Option<i64> {
    let now = now_string();
    db::table("employee_education")
        .insert(values! {
            user_id: user_id, level: level, institution: institution,
            major: major, graduation_year: graduation_year,
            created_at: now.clone(), updated_at: now,
        })
        .await
        .ok()
        .map(|id| id as i64)
}

pub async fn education_delete(user_id: i64, id: i64) -> u64 {
    db::table("employee_education")
        .filter(col("id").eq(id) & col("user_id").eq(user_id))
        .delete()
        .await
        .unwrap_or(0)
}

pub async fn events_list(user_id: i64) -> Vec<Value> {
    db::table("employee_lifecycle_events as e")
        .select([
            "e.id as id",
            "e.user_id as user_id",
            "e.event_type as event_type",
            "e.effective_date as effective_date",
            "e.from_value as from_value",
            "e.to_value as to_value",
            "e.note as note",
            "e.created_by as created_by",
            "c.name as created_by_name",
            "c.position as created_by_position",
            "c.employee_number as created_by_employee_number",
            "e.created_at as created_at",
        ])
        .left_join("users as c", col("c.id").eq(col("e.created_by")))
        .filter(col("e.user_id").eq(user_id))
        .order_by(col("e.effective_date").desc())
        .order_by(col("e.id").desc())
        .limit(200)
        .get::<EventRow>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(EventRow::into_json)
        .collect()
}

pub async fn event_insert(
    user_id: i64,
    event_type: &str,
    effective_date: &str,
    from_value: Option<&str>,
    to_value: Option<&str>,
    note: Option<&str>,
    created_by: i64,
) -> Option<i64> {
    let now = now_string();
    db::table("employee_lifecycle_events")
        .insert(values! {
            user_id: user_id, event_type: event_type,
            effective_date: effective_date, from_value: from_value,
            to_value: to_value, note: note, created_by: created_by,
            created_at: now.clone(), updated_at: now,
        })
        .await
        .ok()
        .map(|id| id as i64)
}
