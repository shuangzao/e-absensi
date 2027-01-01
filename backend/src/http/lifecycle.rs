//! Handler lifecycle karyawan: onboarding/offboarding, status
//! kepegawaian, keluarga, pendidikan, riwayat peristiwa.
//! Diekstrak dari branch payroll v0.2.3 TANPA PPh 21/BPJS/THR
//! (dicatat saja atas perintah Dadan). Owner/HR untuk data
//! orang lain; karyawan hanya data dirinya (/api/me/*).

use laravel::prelude::*;
use serde_json::{Value, json};

use super::v020_common::*;
use crate::http::handlers::{body_json, err_code};
use crate::repositories::lifecycle as repo;
use crate::services::clock;

// ---------- Lifecycle ----------

const EVENT_TYPES: [&str; 13] = [
    "onboarding",
    "probation_passed",
    "promotion",
    "mutation",
    "demotion",
    "salary_change",
    "contract_renewal",
    "contract_end",
    "resignation",
    "retirement",
    "termination",
    "rehire",
    "warning",
];

async fn lifecycle_payload(user_id: i64) -> Value {
    json!({
        "employee": repo::employee_lifecycle(user_id).await,
        "family": repo::family_list(user_id).await,
        "education": repo::education_list(user_id).await,
        "events": repo::events_list(user_id).await,
    })
}

pub async fn lifecycle_admin_get(request: Request) -> Response {
    if let Err(r) = require_admin_like(&request).await {
        return r;
    }
    let Some(id) = path_id(&request, 3) else {
        return not_found("Karyawan tidak ditemukan.");
    };
    if repo::employee_lifecycle(id).await.is_null() {
        return not_found("Karyawan tidak ditemukan.");
    }
    secure_resp(&request, 200, lifecycle_payload(id).await)
}

pub async fn lifecycle_me_get(request: Request) -> Response {
    let user = match require_auth(&request).await {
        Ok(v) => v,
        Err(r) => return r,
    };
    secure_resp(&request, 200, lifecycle_payload(uid(&user)).await)
}

fn opt_text(body: &Value, key: &str, max: usize) -> Result<Option<String>, Response> {
    match body.get(key) {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(String::new())),
        Some(Value::String(s)) => {
            let s = s.trim().to_string();
            if s.chars().count() > max {
                Err(validation(&format!("Field {key} maksimal {max} karakter.")))
            } else {
                Ok(Some(s))
            }
        }
        Some(_) => Err(validation(&format!("Field {key} harus teks."))),
    }
}

fn opt_date(body: &Value, key: &str) -> Result<Option<String>, Response> {
    let value = opt_text(body, key, 10)?;
    if let Some(date) = &value {
        if !date.is_empty() && !clock::valid_date(date) {
            return Err(validation(&format!("Tanggal {key} tidak valid.")));
        }
    }
    Ok(value)
}

fn opt_enum(
    body: &Value,
    key: &str,
    allowed: &[&str],
    label: &str,
) -> Result<Option<String>, Response> {
    let value = opt_text(body, key, 32)?;
    if let Some(v) = &value {
        if !v.is_empty() && !allowed.contains(&v.as_str()) {
            return Err(validation(&format!("{label} tidak dikenal.")));
        }
    }
    Ok(value)
}

macro_rules! try_resp {
    ($expr:expr) => {
        match $expr {
            Ok(v) => v,
            Err(r) => return r,
        }
    };
}

pub async fn lifecycle_admin_update(request: Request) -> Response {
    let actor = match require_admin_like(&request).await {
        Ok(v) => v,
        Err(r) => return r,
    };
    let Some(id) = path_id(&request, 3) else {
        return not_found("Karyawan tidak ditemukan.");
    };
    let body = body_json(&request);
    let update = repo::LifecycleUpdate {
        nik: try_resp!(opt_text(&body, "nik", 32)),
        birth_place: try_resp!(opt_text(&body, "birth_place", 100)),
        birth_date: try_resp!(opt_date(&body, "birth_date")),
        gender: try_resp!(opt_enum(
            &body,
            "gender",
            &["laki_laki", "perempuan"],
            "Jenis kelamin"
        )),
        marital_status: try_resp!(opt_enum(
            &body,
            "marital_status",
            &["belum_kawin", "kawin", "cerai_hidup", "cerai_mati"],
            "Status perkawinan",
        )),
        religion: try_resp!(opt_text(&body, "religion", 50)),
        join_date: try_resp!(opt_date(&body, "join_date")),
        employment_type: try_resp!(opt_enum(
            &body,
            "employment_type",
            &["pkwt", "pkwtt", "harian_lepas", "magang"],
            "Jenis hubungan kerja",
        )),
        contract_start: try_resp!(opt_date(&body, "contract_start")),
        contract_end: try_resp!(opt_date(&body, "contract_end")),
        probation_end: try_resp!(opt_date(&body, "probation_end")),
        resign_date: try_resp!(opt_date(&body, "resign_date")),
        employment_status: try_resp!(opt_enum(
            &body,
            "employment_status",
            &["probation", "aktif", "nonaktif", "resign", "pensiun", "phk"],
            "Status kepegawaian",
        )),
    };
    if repo::update_employee_lifecycle(id, &update).await == 0 {
        return not_found("Karyawan tidak ditemukan.");
    }
    audit(
        &actor,
        "employee.lifecycle_update",
        "employee",
        Some(id),
        "",
        "Data lifecycle karyawan diperbarui",
        json!({}),
    )
    .await;
    secure_resp(&request, 200, lifecycle_payload(id).await)
}

pub async fn lifecycle_event_create(request: Request) -> Response {
    let actor = match require_admin_like(&request).await {
        Ok(v) => v,
        Err(r) => return r,
    };
    let Some(id) = path_id(&request, 3) else {
        return not_found("Karyawan tidak ditemukan.");
    };
    let body = body_json(&request);
    let event_type = str_field(&body, "event_type");
    if !EVENT_TYPES.contains(&event_type) {
        return validation("Jenis peristiwa lifecycle tidak dikenal.");
    }
    let effective_date = str_field(&body, "effective_date");
    if !clock::valid_date(effective_date) {
        return validation("Tanggal efektif wajib format YYYY-MM-DD.");
    }
    if repo::employee_lifecycle(id).await.is_null() {
        return not_found("Karyawan tidak ditemukan.");
    }
    let event_id = repo::event_insert(
        id,
        event_type,
        effective_date,
        opt_str_field(&body, "from_value"),
        opt_str_field(&body, "to_value"),
        opt_str_field(&body, "note"),
        uid(&actor),
    )
    .await;
    if event_id.is_none() {
        return err_code(500, "server_error", "Peristiwa lifecycle gagal disimpan.");
    }
    // Peristiwa keluar/masuk menyelaraskan status kepegawaian.
    let status = match event_type {
        "resignation" => Some("resign"),
        "retirement" => Some("pensiun"),
        "termination" => Some("phk"),
        "rehire" | "probation_passed" => Some("aktif"),
        _ => None,
    };
    if let Some(status) = status {
        let update = repo::LifecycleUpdate {
            employment_status: Some(status.to_string()),
            resign_date: if matches!(event_type, "resignation" | "retirement" | "termination") {
                Some(effective_date.to_string())
            } else {
                None
            },
            ..Default::default()
        };
        repo::update_employee_lifecycle(id, &update).await;
    }
    audit(
        &actor,
        "employee.lifecycle_event",
        "employee",
        Some(id),
        "",
        "Peristiwa lifecycle dicatat",
        json!({"event_type": event_type, "effective_date": effective_date}),
    )
    .await;
    secure_resp(&request, 201, lifecycle_payload(id).await)
}

async fn family_create(request: Request, user_id: i64) -> Response {
    let body = body_json(&request);
    let name = str_field(&body, "name");
    if name.is_empty() || name.chars().count() > 100 {
        return validation("Nama anggota keluarga wajib diisi (maks 100 karakter).");
    }
    let relation = match str_field(&body, "relation") {
        "" => "anak",
        r @ ("pasangan" | "anak" | "orang_tua" | "saudara" | "lainnya") => r,
        _ => return validation("Hubungan keluarga tidak dikenal."),
    };
    let birth_date = opt_str_field(&body, "birth_date");
    if birth_date.is_some_and(|d| !clock::valid_date(d)) {
        return validation("Tanggal lahir keluarga tidak valid.");
    }
    match repo::family_insert(
        user_id,
        name,
        relation,
        birth_date,
        opt_str_field(&body, "occupation"),
        body["is_dependent"].as_bool().unwrap_or(false),
    )
    .await
    {
        Some(_) => secure_resp(&request, 201, lifecycle_payload(user_id).await),
        None => err_code(500, "server_error", "Data keluarga gagal disimpan."),
    }
}

async fn education_create(request: Request, user_id: i64) -> Response {
    let body = body_json(&request);
    let institution = str_field(&body, "institution");
    if institution.is_empty() || institution.chars().count() > 200 {
        return validation("Nama institusi pendidikan wajib diisi.");
    }
    let level = match str_field(&body, "level") {
        "" => "s1",
        l @ ("sd" | "smp" | "sma" | "smk" | "d1" | "d2" | "d3" | "d4" | "s1" | "s2" | "s3"
        | "lainnya") => l,
        _ => return validation("Jenjang pendidikan tidak dikenal."),
    };
    let year = body["graduation_year"].as_i64();
    if year.is_some_and(|y| !(1950..=2100).contains(&y)) {
        return validation("Tahun lulus tidak valid.");
    }
    match repo::education_insert(
        user_id,
        level,
        institution,
        opt_str_field(&body, "major"),
        year,
    )
    .await
    {
        Some(_) => secure_resp(&request, 201, lifecycle_payload(user_id).await),
        None => err_code(500, "server_error", "Data pendidikan gagal disimpan."),
    }
}

pub async fn family_admin_create(request: Request) -> Response {
    if let Err(r) = require_admin_like(&request).await {
        return r;
    }
    let Some(id) = path_id(&request, 3) else {
        return not_found("Karyawan tidak ditemukan.");
    };
    family_create(request, id).await
}
pub async fn education_admin_create(request: Request) -> Response {
    if let Err(r) = require_admin_like(&request).await {
        return r;
    }
    let Some(id) = path_id(&request, 3) else {
        return not_found("Karyawan tidak ditemukan.");
    };
    education_create(request, id).await
}
pub async fn family_me_create(request: Request) -> Response {
    let user = match require_auth(&request).await {
        Ok(v) => v,
        Err(r) => return r,
    };
    family_create(request, uid(&user)).await
}
pub async fn education_me_create(request: Request) -> Response {
    let user = match require_auth(&request).await {
        Ok(v) => v,
        Err(r) => return r,
    };
    education_create(request, uid(&user)).await
}

async fn family_delete(request: Request, user_id: i64, family_id: i64) -> Response {
    if repo::family_delete(user_id, family_id).await == 0 {
        return not_found("Data keluarga tidak ditemukan.");
    }
    secure_resp(&request, 200, lifecycle_payload(user_id).await)
}
async fn education_delete(request: Request, user_id: i64, education_id: i64) -> Response {
    if repo::education_delete(user_id, education_id).await == 0 {
        return not_found("Data pendidikan tidak ditemukan.");
    }
    secure_resp(&request, 200, lifecycle_payload(user_id).await)
}

pub async fn family_admin_delete(request: Request) -> Response {
    if let Err(r) = require_admin_like(&request).await {
        return r;
    }
    let (Some(id), Some(fid)) = (path_id(&request, 3), path_id(&request, 5)) else {
        return not_found("Data keluarga tidak ditemukan.");
    };
    family_delete(request, id, fid).await
}
pub async fn education_admin_delete(request: Request) -> Response {
    if let Err(r) = require_admin_like(&request).await {
        return r;
    }
    let (Some(id), Some(eid)) = (path_id(&request, 3), path_id(&request, 5)) else {
        return not_found("Data pendidikan tidak ditemukan.");
    };
    education_delete(request, id, eid).await
}
pub async fn family_me_delete(request: Request) -> Response {
    let user = match require_auth(&request).await {
        Ok(v) => v,
        Err(r) => return r,
    };
    let Some(fid) = path_id(&request, 3) else {
        return not_found("Data keluarga tidak ditemukan.");
    };
    family_delete(request, uid(&user), fid).await
}
pub async fn education_me_delete(request: Request) -> Response {
    let user = match require_auth(&request).await {
        Ok(v) => v,
        Err(r) => return r,
    };
    let Some(eid) = path_id(&request, 3) else {
        return not_found("Data pendidikan tidak ditemukan.");
    };
    education_delete(request, uid(&user), eid).await
}
