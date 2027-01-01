//! Handler workflow persetujuan bertingkat: konfigurasi definisi
//! (owner/HR), daftar instance/tugas saya, delegasi persetujuan,
//! dan pemicu eskalasi SLA manual. Keputusan pengajuan tetap
//! lewat endpoint persetujuan masing-masing jenis; gerbang
//! gilirannya di `application::workflow::gate`.

use laravel::prelude::*;
use serde_json::json;

use super::v020_common::*;
use crate::application::workflow as app;
use crate::domain::workflow as wf;
use crate::http::handlers::{body_json, err_code, query_param};
use crate::repositories::workflow as repo;
use crate::services::{clock, db};

/// GET /api/workflow/definitions — konfigurasi alur per jenis.
pub async fn definitions_list(request: Request) -> Response {
    if let Err(r) = require_approver(&request).await {
        return r;
    }
    secure_resp(&request, 200, app::definitions_json().await)
}

/// PUT|POST /api/workflow/definitions/{kind} — simpan definisi
/// (owner/HR). Langkah divalidasi penuh di application layer.
pub async fn definitions_save(request: Request) -> Response {
    let user = match require_admin_like(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let kind = request
        .path()
        .split('/')
        .filter(|v| !v.is_empty())
        .nth(3)
        .unwrap_or_default()
        .to_string();
    let body = body_json(&request);
    match app::save_definition_from_body(&user, &kind, &body).await {
        Ok(mut result) => {
            result["message"] = json!("Konfigurasi workflow tersimpan.");
            secure_resp(&request, 200, result)
        }
        Err((status, body)) => secure_resp(&request, status, body),
    }
}

/// GET /api/workflow/instances?status=pending — alur berjalan.
/// Owner/HR melihat semua; peninjau lain hanya alur yang bisa ia
/// putuskan atau pengajuannya sendiri.
pub async fn instances_list(request: Request) -> Response {
    let user = match require_approver(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let status = query_param(&request, "status").filter(|v| !v.is_empty());
    let mut result = app::instances_json(&user, status.as_deref()).await;
    if !role_of(&user).is_admin_like() {
        if let Some(items) = result["instances"].as_array_mut() {
            items.retain(|item| {
                item["can_decide"].as_bool() == Some(true)
                    || item["requester_id"].as_i64() == Some(uid(&user))
            });
        }
    }
    secure_resp(&request, 200, result)
}

/// GET /api/workflow/my-tasks — langkah aktif yang menunggu aktor
/// (termasuk lewat delegasi).
pub async fn my_tasks(request: Request) -> Response {
    let user = match require_approver_or_delegate(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    secure_resp(&request, 200, app::my_tasks_json(&user).await)
}

/// GET /api/workflow/instance?kind=leave&subject_id=12 — timeline
/// satu pengajuan untuk pemohon/peninjau/owner-HR.
pub async fn instance_get(request: Request) -> Response {
    let user = match require_auth(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let kind = query_param(&request, "kind").unwrap_or_default();
    let subject_id = query_param(&request, "subject_id")
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or_default();
    if wf::normalize_kind(&kind).is_none() || subject_id <= 0 {
        return validation("Parameter kind dan subject_id wajib valid.");
    }
    let workflow = app::workflow_for(&kind, subject_id, Some(&user)).await;
    if workflow.is_null() {
        return secure_resp(
            &request,
            200,
            json!({ "workflow": null, "message": "Pengajuan ini tidak memakai workflow bertingkat." }),
        );
    }
    let allowed = role_of(&user).is_admin_like()
        || workflow["requester_id"].as_i64() == Some(uid(&user))
        || workflow["can_decide"].as_bool() == Some(true)
        || role_of(&user).can_approve();
    if !allowed {
        return forbidden("Kamu tidak berhak melihat alur pengajuan ini.");
    }
    secure_resp(&request, 200, json!({ "workflow": workflow }))
}

/// GET /api/workflow/delegations — delegasi saya (owner/HR: semua).
pub async fn delegations_list(request: Request) -> Response {
    let user = match require_auth(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    secure_resp(&request, 200, app::delegations_json(&user).await)
}

/// POST /api/workflow/delegations — delegasikan persetujuan saya
/// ke rekan selama rentang tanggal (mis. saat cuti). Owner/HR
/// boleh membuatkan untuk karyawan lain (delegator_id di body).
pub async fn delegations_create(request: Request) -> Response {
    let user = match require_auth(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let body = body_json(&request);
    let delegator_id = body["delegator_id"].as_i64().unwrap_or_else(|| uid(&user));
    if delegator_id != uid(&user) && !role_of(&user).is_admin_like() {
        return forbidden("Kamu hanya boleh mendelegasikan persetujuanmu sendiri.");
    }
    let Some(delegate_id) = body["delegate_id"].as_i64().filter(|id| *id > 0) else {
        return validation("Pilih karyawan penerima delegasi dari daftar.");
    };
    if delegate_id == delegator_id {
        return validation("Penerima delegasi tidak boleh diri sendiri.");
    }
    // Dashboard mengirim datetime-local; mobile mengirim tanggal.
    // Keduanya dinormalisasi ke tanggal WIB "YYYY-MM-DD".
    let starts_raw = str_field(&body, "starts_at");
    let ends_raw = str_field(&body, "ends_at");
    let starts_at = starts_raw.get(..10).unwrap_or(starts_raw);
    let ends_at = ends_raw.get(..10).unwrap_or(ends_raw);
    if !clock::valid_date(starts_at) || !clock::valid_date(ends_at) || ends_at < starts_at {
        return validation("Tanggal delegasi tidak valid.");
    }
    let span_ok = crate::domain::calendar::parse_date(starts_at)
        .zip(crate::domain::calendar::parse_date(ends_at))
        .is_some_and(|(a, b)| b.3 - a.3 <= 90);
    if !span_ok {
        return validation("Delegasi maksimal 90 hari per pengajuan.");
    }
    let reason = str_field(&body, "reason");
    if reason.chars().count() > 500 {
        return validation("Alasan delegasi maksimal 500 karakter.");
    }
    let (Some(delegator), Some(delegate)) = (
        repo::person(delegator_id).await,
        repo::person(delegate_id).await,
    ) else {
        return validation("Karyawan delegasi tidak ditemukan.");
    };
    // Hanya peninjau yang punya persetujuan untuk didelegasikan;
    // karyawan biasa tidak bisa mengangkat penerima delegasi
    // menjadi approver lewat pintu belakang.
    let delegator_can_approve =
        crate::domain::rbac::Role::parse(&delegator.role).can_approve()
            || (delegator_id == uid(&user)
                && user["is_supervisor"].as_bool() == Some(true));
    if !delegator_can_approve {
        return forbidden(
            "Hanya atasan/HR/owner yang bisa mendelegasikan persetujuan.",
        );
    }
    let Some(id) = repo::insert_delegation(
        delegator_id,
        delegate_id,
        starts_at,
        ends_at,
        reason,
        uid(&user),
    )
    .await
    else {
        return err_code(500, "server_error", "Delegasi gagal disimpan.");
    };
    audit(
        &user,
        "workflow.delegation_created",
        "workflow",
        Some(id),
        "active",
        reason,
        json!({
            "delegator_name": delegator.name,
            "delegate_name": delegate.name,
            "starts_at": starts_at,
            "ends_at": ends_at,
        }),
    )
    .await;
    db::notify(
        delegate_id,
        "Delegasi persetujuan diterima",
        &format!(
            "{} mendelegasikan persetujuannya ke kamu {starts_at} s.d. {ends_at}.{}",
            delegator.name,
            if reason.is_empty() {
                String::new()
            } else {
                format!(" Alasan: {reason}")
            }
        ),
        "approval",
    )
    .await;
    let mut result = app::delegations_json(&user).await;
    result["message"] = json!("Delegasi persetujuan tersimpan.");
    result["id"] = json!(id);
    secure_resp(&request, 201, result)
}

/// POST /api/workflow/delegations/{id}/delete — cabut delegasi
/// (pemberi, penerima, atau owner/HR).
pub async fn delegations_delete(request: Request) -> Response {
    let user = match require_auth(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let Some(id) = path_id(&request, 3) else {
        return not_found("Delegasi tidak ditemukan.");
    };
    let Some(delegation) = repo::delegation_by_id(id).await else {
        return not_found("Delegasi tidak ditemukan.");
    };
    let allowed = role_of(&user).is_admin_like()
        || delegation.delegator_id == uid(&user)
        || delegation.delegate_id == uid(&user);
    if !allowed {
        return forbidden("Kamu tidak berhak mencabut delegasi ini.");
    }
    if repo::deactivate_delegation(id).await == 0 {
        return conflict("Delegasi sudah tidak aktif.");
    }
    audit(
        &user,
        "workflow.delegation_revoked",
        "workflow",
        Some(id),
        "inactive",
        "",
        json!({}),
    )
    .await;
    let mut result = app::delegations_json(&user).await;
    result["message"] = json!("Delegasi dicabut.");
    secure_resp(&request, 200, result)
}

/// POST /api/workflow/escalate-due — jalankan eskalasi SLA
/// sekarang (owner/HR; scheduler tick juga menjalankannya).
pub async fn escalate_due(request: Request) -> Response {
    let user = match require_admin_like(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let escalated = app::escalate_due().await;
    audit(
        &user,
        "workflow.escalate_due",
        "workflow",
        None,
        "",
        "",
        json!({ "escalated": escalated }),
    )
    .await;
    secure_resp(
        &request,
        200,
        json!({
            "message": format!("{escalated} langkah persetujuan dieskalasikan."),
            "escalated": escalated,
        }),
    )
}
