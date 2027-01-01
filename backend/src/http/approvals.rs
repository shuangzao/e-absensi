//! Handler approval mobile: atasan memutuskan bawahan langsung,
//! admin memutuskan semua (ganti wajah hanya admin).

use laravel::prelude::*;
use serde_json::json;

use crate::application::approvals;
use crate::domain::approval::ApprovalKind;
use crate::http::handlers::{auth, body_json, err_code, resp, unauthorized};

fn is_approver(user: &serde_json::Value) -> bool {
    crate::domain::rbac::Role::parse(user["role"].as_str().unwrap_or_default()).can_approve()
        || user["is_supervisor"].as_bool() == Some(true)
}

async fn is_approver_or_delegate(user: &serde_json::Value) -> bool {
    if is_approver(user) {
        return true;
    }
    let (today, _, _) = crate::services::clock::now_wib();
    !crate::repositories::workflow::active_delegations_for(
        user["id"].as_i64().unwrap_or_default(),
        &today,
    )
    .await
    .is_empty()
}

pub async fn list(request: Request) -> Response {
    let Some(user) = auth(&request).await else {
        return unauthorized();
    };
    if !is_approver_or_delegate(&user).await {
        return err_code(
            403,
            "approver_only",
            "Hanya atasan, admin, atau penerima delegasi aktif yang punya daftar approval.",
        );
    }
    let mut body = approvals::list_pending(
        user["id"].as_i64().unwrap_or_default(),
        user["role"].as_str().unwrap_or("karyawan"),
    )
    .await;
    body["message"] = json!("Daftar pengajuan yang menunggu keputusanmu.");
    resp(200, body)
}

async fn decide(request: &Request, approve: bool) -> Response {
    let Some(user) = auth(request).await else {
        return unauthorized();
    };
    // /api/approvals/{kind}/{id}/approve|reject
    let segments: Vec<&str> = request
        .path()
        .split('/')
        .filter(|v| !v.is_empty())
        .collect();
    let (Some(kind_raw), Some(id)) = (
        segments.get(2).copied(),
        segments.get(3).and_then(|v| v.parse::<i64>().ok()),
    ) else {
        return err_code(404, "not_found", "Pengajuan tidak ditemukan.");
    };
    let Some(kind) = ApprovalKind::parse(kind_raw) else {
        return err_code(
            422,
            "validation",
            "Jenis approval harus attendance, leave, overtime, shift-swap, atau face-change. WFH/reimbursement/lembur terpisah diputuskan di endpoint masing-masing.",
        );
    };
    let body = body_json(request);
    let note = body["note"].as_str().unwrap_or_default().trim();
    match approvals::review(
        user["id"].as_i64().unwrap_or_default(),
        user["role"].as_str().unwrap_or("karyawan"),
        kind,
        id,
        approve,
        note,
    )
    .await
    {
        Ok(result) => resp(
            200,
            json!({
                "message": if result["status"].as_str() == Some("pending") {
                    format!(
                        "Tahap ini disetujui. {}.",
                        result["workflow"]["workflow_label"].as_str().unwrap_or_default()
                    )
                } else {
                    format!("Pengajuan {}.", result["status"].as_str().unwrap_or_default())
                },
                "id": id, "kind": kind.as_str(), "status": result["status"],
                "workflow": result["workflow"].clone(),
                "item": result["item"].clone(),
            }),
        ),
        Err((status, body)) => resp(status, body),
    }
}

pub async fn approve(request: Request) -> Response {
    decide(&request, true).await
}

pub async fn reject(request: Request) -> Response {
    decide(&request, false).await
}
