//! API admin JSON (Bearer role admin).

use laravel::prelude::*;
use serde_json::{json, Value};

use super::common::*;
use crate::application::approvals as approvals_app;
use crate::http::handlers::{
    auth, body_json, err_code, leave_json, month_param, overtime_json, query_param, resp,
    unauthorized, user_json_admin,
};
use crate::repositories::users;
use crate::services::clock;

// ---------- API admin JSON (Bearer admin) ----------

macro_rules! admin_api {
    ($request:expr) => {
        match admin_from_bearer($request).await {
            Some(admin) => admin,
            None if auth($request).await.is_some() => return forbidden(),
            None => return unauthorized(),
        }
    };
}

pub async fn api_dashboard(request: Request) -> Response {
    let _admin = admin_api!(&request);
    resp(200, json!({"stats": dashboard_data().await}))
}

pub async fn api_employees(request: Request) -> Response {
    let _admin = admin_api!(&request);
    resp(200, json!({"employees": employees_data().await}))
}

pub async fn api_attendance(request: Request) -> Response {
    let _admin = admin_api!(&request);
    let (today, _, _) = clock::now_wib();
    let date = query_param(&request, "date")
        .filter(|d| clock::valid_date(d))
        .unwrap_or(today);
    resp(
        200,
        json!({"date": date, "attendance": attendance_data(&date).await}),
    )
}

pub async fn api_approvals(request: Request) -> Response {
    let _admin = admin_api!(&request);
    let (attendances, leaves, overtimes, shift_swaps, face_changes) = approvals_data().await;
    resp(
        200,
        json!({
            "attendances": attendances,
            "leaves": leaves, "overtimes": overtimes,
            "shift_swaps": shift_swaps, "face_changes": face_changes,
        }),
    )
}

async fn api_review(request: &Request, table: &str, approve: bool) -> Response {
    let admin = admin_api!(request);
    let Some(id) = path_id(request, 3) else {
        return err_code(404, "not_found", "Pengajuan tidak ditemukan.");
    };
    let body = body_json(request);
    let note = body["note"].as_str().unwrap_or_default().trim();
    match review(
        table,
        id,
        approve,
        admin["id"].as_i64().unwrap_or_default(),
        note,
    )
    .await
    {
        Ok(v) => {
            let attendance = if table == "attendances" {
                crate::http::handlers::attendance_json(id).await
            } else {
                Value::Null
            };
            let leave = if table == "leave_requests" {
                leave_json(id).await
            } else {
                Value::Null
            };
            let overtime = if table == "overtimes" {
                overtime_json(id).await
            } else {
                Value::Null
            };
            let item = approvals_app::item_json(kind_of_table(table), id).await;
            resp(
                200,
                json!({
                    "message": format!("Pengajuan {}.", v["status"].as_str().unwrap_or_default()),
                    "id": id, "status": v["status"],
                    "attendance": attendance,
                    "leave": leave,
                    "overtime": overtime,
                    "item": item,
                }),
            )
        }
        Err(r) => r,
    }
}

pub async fn api_approve_leave(request: Request) -> Response {
    api_review(&request, "leave_requests", true).await
}
pub async fn api_reject_leave(request: Request) -> Response {
    api_review(&request, "leave_requests", false).await
}
pub async fn api_approve_overtime(request: Request) -> Response {
    api_review(&request, "overtimes", true).await
}
pub async fn api_reject_overtime(request: Request) -> Response {
    api_review(&request, "overtimes", false).await
}

pub async fn api_create_office(request: Request) -> Response {
    let _admin = admin_api!(&request);
    match save_office(None, &body_json(&request)).await {
        Ok(office) => resp(
            201,
            json!({"message":"Kantor ditambahkan.","office":office}),
        ),
        Err(r) => r,
    }
}

pub async fn api_update_office(request: Request) -> Response {
    let _admin = admin_api!(&request);
    match save_office(path_id(&request, 3), &body_json(&request)).await {
        Ok(office) => resp(200, json!({"message":"Kantor diperbarui.","office":office})),
        Err(r) => r,
    }
}

pub async fn api_create_shift(request: Request) -> Response {
    let _admin = admin_api!(&request);
    match save_shift(None, &body_json(&request)).await {
        Ok(shift) => resp(201, json!({"message":"Shift ditambahkan.","shift":shift})),
        Err(r) => r,
    }
}

pub async fn api_update_shift(request: Request) -> Response {
    let _admin = admin_api!(&request);
    match save_shift(path_id(&request, 3), &body_json(&request)).await {
        Ok(shift) => resp(200, json!({"message":"Shift diperbarui.","shift":shift})),
        Err(r) => r,
    }
}

pub async fn api_update_employee(request: Request) -> Response {
    let admin = admin_api!(&request);
    match path_id(&request, 3) {
        Some(id) => match update_employee(&admin, id, &body_json(&request)).await {
            Ok(user) => resp(
                200,
                json!({"message":"Data karyawan diperbarui.","user":user}),
            ),
            Err(r) => r,
        },
        None => err_code(404, "not_found", "Karyawan tidak ditemukan."),
    }
}

pub async fn api_reset_device(request: Request) -> Response {
    let _admin = admin_api!(&request);
    let Some(id) = path_id(&request, 3) else {
        return err_code(404, "not_found", "Karyawan tidak ditemukan.");
    };
    users::reset_device(id).await;
    resp(
        200,
        json!({"message":"Ikatan perangkat direset.","user":user_json_admin(id).await}),
    )
}

pub async fn api_reset_face(request: Request) -> Response {
    let _admin = admin_api!(&request);
    let Some(id) = path_id(&request, 3) else {
        return err_code(404, "not_found", "Karyawan tidak ditemukan.");
    };
    reset_face_data(id).await;
    resp(
        200,
        json!({"message":"Wajah, PIN, dan pengajuan ganti wajah pending dihapus.","user":user_json_admin(id).await}),
    )
}

pub async fn api_report(request: Request) -> Response {
    let _admin = admin_api!(&request);
    let month = month_param(&request);
    resp(200, report_data(&month).await)
}

pub async fn api_approve_shift_swap(request: Request) -> Response {
    api_review(&request, "shift_swaps", true).await
}
pub async fn api_reject_shift_swap(request: Request) -> Response {
    api_review(&request, "shift_swaps", false).await
}
pub async fn api_approve_face_change(request: Request) -> Response {
    api_review(&request, "face_change_requests", true).await
}
pub async fn api_reject_face_change(request: Request) -> Response {
    api_review(&request, "face_change_requests", false).await
}

pub async fn api_approve_attendance(request: Request) -> Response {
    api_review(&request, "attendances", true).await
}
pub async fn api_reject_attendance(request: Request) -> Response {
    api_review(&request, "attendances", false).await
}

async fn api_review_registration(request: &Request, approve: bool) -> Response {
    let admin = admin_api!(request);
    let Some(id) = path_id(request, 3) else {
        return err_code(404, "not_found", "Pendaftaran tidak ditemukan.");
    };
    let body = body_json(request);
    let note = body["note"].as_str().unwrap_or_default().trim();
    match review_registration(id, approve, admin["id"].as_i64().unwrap_or_default(), note).await {
        Ok(v) => resp(
            200,
            json!({
                "message": if approve {
                    "Pendaftaran diterima. Notifikasi lanjut sudah dikirim ke karyawan."
                } else {
                    "Pendaftaran ditolak. Notifikasi sudah dikirim ke pendaftar."
                },
                "id": id, "status": v["status"], "account_status": v["account_status"],
                "user": v["user"],
            }),
        ),
        Err(r) => r,
    }
}

pub async fn api_approve_registration(request: Request) -> Response {
    api_review_registration(&request, true).await
}
pub async fn api_reject_registration(request: Request) -> Response {
    api_review_registration(&request, false).await
}
