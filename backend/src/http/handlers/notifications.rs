//! Handler notifikasi dalam aplikasi. Akses database lewat
//! repository (ORM/query builder bawaan).

use laravel::prelude::*;
use serde_json::json;

use super::common::*;
use crate::repositories::{notifications as repo, push_tokens, users};
use crate::services::{db, push};

// ---------- Notifikasi ----------

pub async fn notifications(request: Request) -> Response {
    let Some(user) = auth(&request).await else { return unauthorized() };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let (items, unread) = repo::list_notifications(user_id).await;
    resp(200, json!({"notifications": items, "unread_count": unread}))
}

pub async fn read_notifications(request: Request) -> Response {
    let Some(user) = auth(&request).await else { return unauthorized() };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let body = body_json(&request);
    // Tanpa id = tandai semua terbaca; dengan id/ids = yang disebut saja.
    let mut ids: Vec<i64> = Vec::new();
    if let Some(id) = body["id"].as_i64() {
        ids.push(id);
    }
    if let Some(arr) = body["ids"].as_array() {
        ids.extend(arr.iter().filter_map(|v| v.as_i64()));
    }
    let updated = repo::mark_read(user_id, &ids).await;
    resp(200, json!({"message":"Notifikasi ditandai terbaca.","updated":updated}))
}

// ---------- Token push FCM ----------

/// Daftarkan token FCM perangkat ini: {token, platform, device_id}.
/// Idempoten (upsert per token unik); aman dipanggil tiap login dan
/// tiap token FCM berotasi. Token tidak pernah diecho kembali.
pub async fn register_push_token(request: Request) -> Response {
    let Some(user) = auth(&request).await else { return unauthorized() };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let body = body_json(&request);
    let token = body["token"].as_str().unwrap_or_default().trim();
    if !push::valid_token(token) {
        return err_code(422, "push_token_invalid", "Token push tidak valid.");
    }
    let Some(platform) = push::normalize_platform(body["platform"].as_str()) else {
        return err_code(422, "platform_invalid", "Platform tidak dikenal.");
    };
    let device_id = body["device_id"]
        .as_str()
        .map(str::trim)
        .filter(|v| !v.is_empty() && v.len() <= 256);
    match push_tokens::upsert_token(user_id, token, &platform, device_id).await {
        Ok(()) => resp(
            200,
            json!({
                "message": "Token push terdaftar.",
                "registered": true,
                "platform": platform,
                "firebase_configured": push::configured()
            }),
        ),
        Err(_) => err_code(
            500,
            "push_token_failed",
            "Token push gagal disimpan, coba lagi.",
        ),
    }
}

/// Lepas token FCM perangkat ini (logout/ganti akun): {token} atau
/// {device_id}. Idempoten — token yang sudah tidak ada tetap 200.
pub async fn unregister_push_token(request: Request) -> Response {
    let Some(user) = auth(&request).await else { return unauthorized() };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let body = body_json(&request);
    let token = body["token"]
        .as_str()
        .map(str::trim)
        .filter(|v| !v.is_empty());
    let device_id = body["device_id"]
        .as_str()
        .map(str::trim)
        .filter(|v| !v.is_empty() && v.len() <= 256);
    if token.is_none() && device_id.is_none() {
        return err_code(
            422,
            "push_token_required",
            "Token atau device_id wajib dikirim.",
        );
    }
    let removed = push_tokens::remove_token(user_id, token, device_id).await;
    resp(
        200,
        json!({"message":"Token push dilepas.","registered":false,"removed":removed}),
    )
}

/// Broadcast admin ke semua pengguna: notifikasi in-app + push FCM
/// (push hanya terkirim bila Firebase terkonfigurasi di server).
pub async fn broadcast_notification(request: Request) -> Response {
    if let Err(resp) = admin_user(&request).await { return resp; }
    let body = body_json(&request);
    let title = body["title"].as_str().unwrap_or("E-ABSENSI").trim();
    let text = body["body"].as_str().unwrap_or_default().trim();
    if title.is_empty() || text.is_empty() || title.len() > 120 || text.len() > 500 {
        return err_code(422, "broadcast_invalid", "Judul dan isi notifikasi wajib diisi.");
    }
    let ids = users::all_user_ids().await;
    for id in &ids { db::notify(*id, title, text, "system").await; }
    resp(200, json!({
        "message": "Notifikasi terkirim ke semua pengguna.",
        "recipients": ids.len(),
        "firebase_configured": push::configured()
    }))
}
