//! Handler tukar shift mobile: buat, daftar (pengajuan + masuk),
//! dan tanggapan rekan. Persetujuan akhir lewat /api/approvals.

use laravel::prelude::*;
use rusqlite::params;
use serde_json::json;

use crate::application::shift_swaps;
use crate::http::handlers::{auth, body_json, err_code, resp, unauthorized};
use crate::services::db;

pub async fn create(request: Request) -> Response {
    let Some(user) = auth(&request) else { return unauthorized() };
    let c = db::conn();
    match shift_swaps::create(&c, user["id"].as_i64().unwrap_or_default(), &body_json(&request)) {
        Ok(item) => resp(201, json!({
            "message": "Pengajuan tukar shift terkirim ke rekan.",
            "shift_swap": item,
        })),
        Err((status, body)) => resp(status, body),
    }
}

pub async fn list(request: Request) -> Response {
    let Some(user) = auth(&request) else { return unauthorized() };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let c = db::conn();
    let items = shift_swaps::shift_swaps_json(
        &c,
        "WHERE w.requester_id=?1 OR w.target_user_id=?1 ORDER BY w.id DESC LIMIT 100",
        &[&user_id],
    );
    // Assignment hasil tukar yang sudah disetujui (shift efektif per tanggal).
    let mut assignments = Vec::new();
    if let Ok(mut stmt) = c.prepare_cached(
        "SELECT a.date,a.shift_id,s.name FROM shift_assignments a
         JOIN shifts s ON s.id=a.shift_id WHERE a.user_id=?1 ORDER BY a.date DESC LIMIT 100",
    ) {
        if let Ok(rows) = stmt.query_map(params![user_id], |r| {
            Ok(json!({
                "date": r.get::<_, String>(0)?,
                "shift_id": r.get::<_, i64>(1)?,
                "shift_name": r.get::<_, String>(2)?,
            }))
        }) {
            assignments = rows.filter_map(|r| r.ok()).collect();
        }
    }
    resp(200, json!({"shift_swaps": items, "assignments": assignments}))
}

/// Daftar rekan (selain diri sendiri) untuk memilih tujuan tukar shift.
pub async fn colleagues(request: Request) -> Response {
    let Some(user) = auth(&request) else { return unauthorized() };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let c = db::conn();
    let mut items = Vec::new();
    if let Ok(mut stmt) = c.prepare_cached(
        "SELECT u.id,u.name,u.position,u.role,s.name,u.employee_number,u.avatar_path,u.division
         FROM users u
         LEFT JOIN shifts s ON s.id=u.shift_id WHERE u.id<>?1 ORDER BY u.name ASC LIMIT 200",
    ) {
        if let Ok(rows) = stmt.query_map(params![user_id], |r| {
            Ok(json!({
                "id": r.get::<_, i64>(0)?, "name": r.get::<_, String>(1)?,
                "position": r.get::<_, String>(2)?, "role": r.get::<_, String>(3)?,
                "shift_name": r.get::<_, Option<String>>(4)?,
                "employee_number": r.get::<_, Option<String>>(5)?,
                "avatar_url": crate::services::files::url_of(
                    "avatars", r.get::<_, Option<String>>(6)?.as_deref()),
                "division": r.get::<_, String>(7)?,
            }))
        }) {
            items = rows.filter_map(|r| r.ok()).collect();
        }
    }
    resp(200, json!({"colleagues": items}))
}

pub async fn accept(request: Request) -> Response { respond_with(request, true).await }
pub async fn reject(request: Request) -> Response { respond_with(request, false).await }

async fn respond_with(request: Request, accept: bool) -> Response {
    let Some(user) = auth(&request) else { return unauthorized() };
    let id = request.path().split('/').filter(|v| !v.is_empty()).nth(2)
        .and_then(|v| v.parse::<i64>().ok());
    let Some(id) = id else {
        return err_code(404, "not_found", "Pengajuan tukar shift tidak ditemukan.");
    };
    let c = db::conn();
    match shift_swaps::respond(&c, user["id"].as_i64().unwrap_or_default(), id, accept) {
        Ok(item) => resp(200, json!({
            "message": if accept {
                "Tukar shift diterima. Menunggu persetujuan atasan/admin."
            } else { "Tukar shift ditolak." },
            "shift_swap": item,
        })),
        Err((status, body)) => resp(status, body),
    }
}

pub async fn respond(request: Request) -> Response {
    let Some(user) = auth(&request) else { return unauthorized() };
    // /api/shift-swaps/{id}/respond
    let id = request.path().split('/').filter(|v| !v.is_empty()).nth(2)
        .and_then(|v| v.parse::<i64>().ok());
    let Some(id) = id else {
        return err_code(404, "not_found", "Pengajuan tukar shift tidak ditemukan.");
    };
    let body = body_json(&request);
    let accept = body["accept"].as_bool()
        .or_else(|| body["accepted"].as_bool())
        .or_else(|| match body["action"].as_str().unwrap_or_default().to_lowercase().as_str() {
            "accept" | "accepted" | "terima" | "setujui" => Some(true),
            "reject" | "rejected" | "tolak" => Some(false),
            _ => None,
        });
    let Some(accept) = accept else {
        return err_code(422, "validation",
            "Kirim accept=true/false atau action=accept/reject.");
    };
    let c = db::conn();
    match shift_swaps::respond(&c, user["id"].as_i64().unwrap_or_default(), id, accept) {
        Ok(item) => resp(200, json!({
            "message": if accept {
                "Tukar shift diterima. Menunggu persetujuan atasan/admin."
            } else {
                "Tukar shift ditolak."
            },
            "shift_swap": item,
        })),
        Err((status, body)) => resp(status, body),
    }
}
