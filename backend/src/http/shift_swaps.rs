//! Handler tukar shift mobile: buat, daftar (pengajuan + masuk),
//! dan tanggapan rekan. Persetujuan akhir lewat /api/approvals.

use laravel::prelude::*;
use serde_json::json;

use crate::application::shift_swaps;
use crate::http::handlers::{auth, body_json, err_code, resp, unauthorized};
use crate::http::v020_common::audit;
use crate::http::v023::{discard_resolved, resolve_attachment, store_resolved};
use crate::repositories::shift_swaps as shift_swaps_repo;

pub async fn create(request: Request) -> Response {
    let Some(user) = auth(&request).await else {
        return unauthorized();
    };
    let body = body_json(&request);
    // Lampiran opsional purpose shift-swap milik pengaju;
    // disimpan ke baris tukar shift, presenter hanya untuk
    // pengaju/rekan/approver yang berhak melihat baris itu.
    let attachment = match resolve_attachment(&body, &user, "shift-swap").await {
        Ok(v) => v,
        Err(r) => return r,
    };
    match shift_swaps::create(user["id"].as_i64().unwrap_or_default(), &body).await {
        Ok(item) => {
            let id = item["id"].as_i64().unwrap_or_default();
            store_resolved("shift_swaps", id, &attachment).await;
            audit(
                &user,
                "shift_swap.create",
                "shift_swap",
                Some(id),
                "",
                body["reason"].as_str().unwrap_or_default(),
                json!({
                    "target_user_id": item["target_user_id"],
                    "date": item["date"],
                    "has_attachment": attachment.is_some(),
                }),
            )
            .await;
            resp(
                201,
                json!({
                    "message": "Pengajuan tukar shift terkirim ke rekan.",
                    "shift_swap": shift_swaps::shift_swap_json(id).await,
                }),
            )
        }
        Err((status, body)) => {
            discard_resolved(&attachment);
            resp(status, body)
        }
    }
}

pub async fn list(request: Request) -> Response {
    let Some(user) = auth(&request).await else {
        return unauthorized();
    };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let items = shift_swaps::shift_swaps_for_user(user_id).await;
    // Assignment hasil tukar yang sudah disetujui (shift efektif per tanggal).
    let assignments = shift_swaps_repo::assignments_for_user(user_id).await;
    resp(
        200,
        json!({"shift_swaps": items, "assignments": assignments}),
    )
}

/// Daftar rekan (selain diri sendiri) untuk memilih tujuan tukar shift.
pub async fn colleagues(request: Request) -> Response {
    let Some(user) = auth(&request).await else {
        return unauthorized();
    };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let items = shift_swaps_repo::colleagues(user_id).await;
    resp(200, json!({"colleagues": items}))
}

pub async fn accept(request: Request) -> Response {
    respond_with(request, true).await
}
pub async fn reject(request: Request) -> Response {
    respond_with(request, false).await
}

async fn respond_with(request: Request, accept: bool) -> Response {
    let Some(user) = auth(&request).await else {
        return unauthorized();
    };
    let id = request
        .path()
        .split('/')
        .filter(|v| !v.is_empty())
        .nth(2)
        .and_then(|v| v.parse::<i64>().ok());
    let Some(id) = id else {
        return err_code(404, "not_found", "Pengajuan tukar shift tidak ditemukan.");
    };
    match shift_swaps::respond(user["id"].as_i64().unwrap_or_default(), id, accept).await {
        Ok(item) => {
            audit(
                &user,
                if accept {
                    "shift_swap.accept"
                } else {
                    "shift_swap.reject"
                },
                "shift_swap",
                Some(id),
                item["status"].as_str().unwrap_or_default(),
                "",
                json!({"requester_id": item["requester_id"]}),
            )
            .await;
            resp(
                200,
                json!({
                    "message": if accept {
                        "Tukar shift diterima. Menunggu persetujuan atasan/admin."
                    } else { "Tukar shift ditolak." },
                    "shift_swap": item,
                }),
            )
        }
        Err((status, body)) => resp(status, body),
    }
}

pub async fn respond(request: Request) -> Response {
    let Some(user) = auth(&request).await else {
        return unauthorized();
    };
    // /api/shift-swaps/{id}/respond
    let id = request
        .path()
        .split('/')
        .filter(|v| !v.is_empty())
        .nth(2)
        .and_then(|v| v.parse::<i64>().ok());
    let Some(id) = id else {
        return err_code(404, "not_found", "Pengajuan tukar shift tidak ditemukan.");
    };
    let body = body_json(&request);
    let accept = body["accept"]
        .as_bool()
        .or_else(|| body["accepted"].as_bool())
        .or_else(|| {
            match body["action"]
                .as_str()
                .unwrap_or_default()
                .to_lowercase()
                .as_str()
            {
                "accept" | "accepted" | "terima" | "setujui" => Some(true),
                "reject" | "rejected" | "tolak" => Some(false),
                _ => None,
            }
        });
    let Some(accept) = accept else {
        return err_code(
            422,
            "validation",
            "Kirim accept=true/false atau action=accept/reject.",
        );
    };
    match shift_swaps::respond(user["id"].as_i64().unwrap_or_default(), id, accept).await {
        Ok(item) => resp(
            200,
            json!({
                "message": if accept {
                    "Tukar shift diterima. Menunggu persetujuan atasan/admin."
                } else {
                    "Tukar shift ditolak."
                },
                "shift_swap": item,
            }),
        ),
        Err((status, body)) => resp(status, body),
    }
}
