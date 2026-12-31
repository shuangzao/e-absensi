//! Handler tukar shift mobile: buat, daftar (pengajuan + masuk),
//! dan tanggapan rekan. Persetujuan akhir lewat /api/approvals.

use laravel::prelude::*;
use serde_json::{Value, json};

use crate::repositories::{Select, col};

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
    let items = shift_swaps::shift_swaps_for_user(&c, user_id);
    // Assignment hasil tukar yang sudah disetujui (shift efektif per tanggal).
    let assignments: Vec<Value> = Select::table("shift_assignments a")
        .columns(vec![col("a.date"), col("a.shift_id"), col("s.name")])
        .join("JOIN shifts s ON s.id=a.shift_id")
        .where_eq("a.user_id", user_id)
        .order_by("a.date DESC")
        .limit(100)
        .get(&c, |r| {
            Ok(json!({
                "date": r.get::<_, String>(0)?,
                "shift_id": r.get::<_, i64>(1)?,
                "shift_name": r.get::<_, String>(2)?,
            }))
        });
    resp(200, json!({"shift_swaps": items, "assignments": assignments}))
}

/// Daftar rekan (selain diri sendiri) untuk memilih tujuan tukar shift.
pub async fn colleagues(request: Request) -> Response {
    let Some(user) = auth(&request) else { return unauthorized() };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let c = db::conn();
    let items: Vec<Value> = Select::table("users u")
        .columns(vec![
            col("u.id"), col("u.name"), col("u.position"), col("u.role"), col("s.name"),
            col("u.employee_number"), col("u.avatar_path"), col("u.division"),
        ])
        .join("LEFT JOIN shifts s ON s.id=u.shift_id")
        .where_op("u.id", "<>", user_id)
        .where_eq("u.account_status", "approved")
        .order_by("u.name ASC")
        .limit(200)
        .get(&c, |r| {
            Ok(json!({
                "id": r.get::<_, i64>(0)?, "name": r.get::<_, String>(1)?,
                "position": r.get::<_, String>(2)?, "role": r.get::<_, String>(3)?,
                "shift_name": r.get::<_, Option<String>>(4)?,
                "employee_number": r.get::<_, Option<String>>(5)?,
                "avatar_url": crate::services::files::url_of(
                    "avatars", r.get::<_, Option<String>>(6)?.as_deref()),
                "division": r.get::<_, String>(7)?,
            }))
        });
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
