//! API admin JSON (Bearer role admin).

use laravel::prelude::*;
use serde_json::{Value, json};

use super::common::*;
use crate::repositories::{Update, now};
use crate::application::approvals as approvals_app;
use crate::http::handlers::{
    auth, body_json, err_code, leave_json, month_param, overtime_json, query_param, resp,
    unauthorized, user_json,
};
use crate::services::{clock, db};

// ---------- API admin JSON (Bearer admin) ----------

macro_rules! admin_api {
    ($request:expr) => {
        match admin_from_bearer($request) {
            Some(admin) => admin,
            None if auth($request).is_some() => return forbidden(),
            None => return unauthorized(),
        }
    };
}

pub async fn api_dashboard(request: Request) -> Response {
    let _admin = admin_api!(&request);
    let c = db::conn();
    resp(200, json!({"stats": dashboard_data(&c)}))
}

pub async fn api_employees(request: Request) -> Response {
    let _admin = admin_api!(&request);
    let c = db::conn();
    resp(200, json!({"employees": employees_data(&c)}))
}

pub async fn api_attendance(request: Request) -> Response {
    let _admin = admin_api!(&request);
    let (today, _, _) = clock::now_wib();
    let date = query_param(&request, "date")
        .filter(|d| clock::valid_date(d))
        .unwrap_or(today);
    let c = db::conn();
    resp(200, json!({"date": date, "attendance": attendance_data(&c, &date)}))
}

pub async fn api_approvals(request: Request) -> Response {
    let _admin = admin_api!(&request);
    let c = db::conn();
    let (attendances, leaves, overtimes, shift_swaps, face_changes) = approvals_data(&c);
    resp(200, json!({
        "attendances": attendances,
        "leaves": leaves, "overtimes": overtimes,
        "shift_swaps": shift_swaps, "face_changes": face_changes,
    }))
}

fn api_review(request: &Request, table: &str, approve: bool) -> Response {
    let admin = admin_api!(request);
    let Some(id) = path_id(request, 3) else {
        return err_code(404, "not_found", "Pengajuan tidak ditemukan.");
    };
    let body = body_json(request);
    let note = body["note"].as_str().unwrap_or_default().trim();
    let c = db::conn();
    match review(&c, table, id, approve, admin["id"].as_i64().unwrap_or_default(), note) {
        Ok(v) => resp(200, json!({
            "message": format!("Pengajuan {}.", v["status"].as_str().unwrap_or_default()),
            "id": id, "status": v["status"],
            "attendance": if table == "attendances" {
                crate::http::handlers::attendance_json(&c, id)
            } else { Value::Null },
            "leave": if table == "leave_requests" { leave_json(&c, id) } else { Value::Null },
            "overtime": if table == "overtimes" { overtime_json(&c, id) } else { Value::Null },
            "item": approvals_app::item_json(&c, kind_of_table(table), id),
        })),
        Err(r) => r,
    }
}

pub async fn api_approve_leave(request: Request) -> Response {
    api_review(&request, "leave_requests", true)
}
pub async fn api_reject_leave(request: Request) -> Response {
    api_review(&request, "leave_requests", false)
}
pub async fn api_approve_overtime(request: Request) -> Response {
    api_review(&request, "overtimes", true)
}
pub async fn api_reject_overtime(request: Request) -> Response {
    api_review(&request, "overtimes", false)
}

pub async fn api_create_office(request: Request) -> Response {
    let _admin = admin_api!(&request);
    let c = db::conn();
    match save_office(&c, None, &body_json(&request)) {
        Ok(office) => resp(201, json!({"message":"Kantor ditambahkan.","office":office})),
        Err(r) => r,
    }
}

pub async fn api_update_office(request: Request) -> Response {
    let _admin = admin_api!(&request);
    let c = db::conn();
    match save_office(&c, path_id(&request, 3), &body_json(&request)) {
        Ok(office) => resp(200, json!({"message":"Kantor diperbarui.","office":office})),
        Err(r) => r,
    }
}

pub async fn api_create_shift(request: Request) -> Response {
    let _admin = admin_api!(&request);
    let c = db::conn();
    match save_shift(&c, None, &body_json(&request)) {
        Ok(shift) => resp(201, json!({"message":"Shift ditambahkan.","shift":shift})),
        Err(r) => r,
    }
}

pub async fn api_update_shift(request: Request) -> Response {
    let _admin = admin_api!(&request);
    let c = db::conn();
    match save_shift(&c, path_id(&request, 3), &body_json(&request)) {
        Ok(shift) => resp(200, json!({"message":"Shift diperbarui.","shift":shift})),
        Err(r) => r,
    }
}

pub async fn api_update_employee(request: Request) -> Response {
    let _admin = admin_api!(&request);
    let c = db::conn();
    match path_id(&request, 3).map(|id| update_employee(&c, id, &body_json(&request))) {
        Some(Ok(user)) => resp(200, json!({"message":"Data karyawan diperbarui.","user":user})),
        Some(Err(r)) => r,
        None => err_code(404, "not_found", "Karyawan tidak ditemukan."),
    }
}

pub async fn api_reset_device(request: Request) -> Response {
    let _admin = admin_api!(&request);
    let c = db::conn();
    let Some(id) = path_id(&request, 3) else {
        return err_code(404, "not_found", "Karyawan tidak ditemukan.");
    };
    let _ = Update::table("users")
        .set("device_id", Option::<String>::None)
        .set("device_bound_at", Option::<String>::None)
        .set("device_flagged", 0)
        .set_expr("updated_at", now())
        .where_eq("id", id)
        .execute(&c);
    resp(200, json!({"message":"Ikatan perangkat direset.","user":user_json(&c, id)}))
}

pub async fn api_reset_face(request: Request) -> Response {
    let _admin = admin_api!(&request);
    let c = db::conn();
    let Some(id) = path_id(&request, 3) else {
        return err_code(404, "not_found", "Karyawan tidak ditemukan.");
    };
    reset_face_data(&c, id);
    resp(200, json!({"message":"Wajah, PIN, dan pengajuan ganti wajah pending dihapus.","user":user_json(&c, id)}))
}

pub async fn api_report(request: Request) -> Response {
    let _admin = admin_api!(&request);
    let month = month_param(&request);
    let c = db::conn();
    resp(200, report_data(&c, &month))
}


pub async fn api_approve_shift_swap(request: Request) -> Response {
    api_review(&request, "shift_swaps", true)
}
pub async fn api_reject_shift_swap(request: Request) -> Response {
    api_review(&request, "shift_swaps", false)
}
pub async fn api_approve_face_change(request: Request) -> Response {
    api_review(&request, "face_change_requests", true)
}
pub async fn api_reject_face_change(request: Request) -> Response {
    api_review(&request, "face_change_requests", false)
}

pub async fn api_approve_attendance(request: Request) -> Response {
    api_review(&request, "attendances", true)
}
pub async fn api_reject_attendance(request: Request) -> Response {
    api_review(&request, "attendances", false)
}

fn api_review_registration(request: &Request, approve: bool) -> Response {
    let admin = admin_api!(request);
    let Some(id) = path_id(request, 3) else {
        return err_code(404, "not_found", "Pendaftaran tidak ditemukan.");
    };
    let body = body_json(request);
    let note = body["note"].as_str().unwrap_or_default().trim();
    let c = db::conn();
    match review_registration(
        &c, id, approve, admin["id"].as_i64().unwrap_or_default(), note,
    ) {
        Ok(v) => resp(200, json!({
            "message": if approve {
                "Pendaftaran diterima. Notifikasi lanjut sudah dikirim ke karyawan."
            } else {
                "Pendaftaran ditolak. Notifikasi sudah dikirim ke pendaftar."
            },
            "id": id, "status": v["status"], "account_status": v["account_status"],
            "user": v["user"],
        })),
        Err(r) => r,
    }
}

pub async fn api_approve_registration(request: Request) -> Response {
    api_review_registration(&request, true)
}
pub async fn api_reject_registration(request: Request) -> Response {
    api_review_registration(&request, false)
}
