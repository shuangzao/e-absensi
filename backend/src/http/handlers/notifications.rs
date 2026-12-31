//! Handler notifikasi dalam aplikasi.

use laravel::prelude::*;
use rusqlite::params;
use serde_json::{Value, json};

use super::common::*;
use crate::services::{db, push};

// ---------- Notifikasi ----------

pub async fn notifications(request: Request) -> Response {
    let Some(user) = auth(&request) else { return unauthorized() };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let c = db::conn();
    let mut items: Vec<Value> = Vec::new();
    if let Ok(mut stmt) = c.prepare_cached(
        "SELECT id,title,body,
                CASE WHEN type IN ('attendance','leave','overtime','shift_swap','face','approval','system')
                     THEN type ELSE 'system' END,
                is_read,created_at FROM notifications
         WHERE user_id=?1 ORDER BY id DESC LIMIT 100") {
        if let Ok(rows) = stmt.query_map(params![user_id], |r| {
            Ok(json!({
                "id":r.get::<_,i64>(0)?,"title":r.get::<_,String>(1)?,
                "body":r.get::<_,String>(2)?,"type":r.get::<_,String>(3)?,
                "is_read":r.get::<_,i64>(4)?==1,"read":r.get::<_,i64>(4)?==1,"created_at":r.get::<_,Option<String>>(5)?
            }))
        }) {
            items = rows.filter_map(|r| r.ok()).collect();
        }
    }
    let unread: i64 = c.query_row(
        "SELECT COUNT(*) FROM notifications WHERE user_id=?1 AND is_read=0",
        params![user_id], |r| r.get(0)).unwrap_or(0);
    resp(200, json!({"notifications": items, "unread_count": unread}))
}

pub async fn read_notifications(request: Request) -> Response {
    let Some(user) = auth(&request) else { return unauthorized() };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let body = body_json(&request);
    let c = db::conn();
    // Tanpa id = tandai semua terbaca; dengan id/ids = yang disebut saja.
    let mut ids: Vec<i64> = Vec::new();
    if let Some(id) = body["id"].as_i64() {
        ids.push(id);
    }
    if let Some(arr) = body["ids"].as_array() {
        ids.extend(arr.iter().filter_map(|v| v.as_i64()));
    }
    let updated = if ids.is_empty() {
        c.execute(
            "UPDATE notifications SET is_read=1,updated_at=datetime('now') WHERE user_id=?1 AND is_read=0",
            params![user_id]).unwrap_or(0)
    } else {
        // Satu UPDATE untuk semua id (bukan satu query per id).
        let placeholders = ids.iter().map(|_| "?").collect::<Vec<_>>().join(",");
        let sql = format!(
            "UPDATE notifications SET is_read=1,updated_at=datetime('now')
             WHERE user_id=? AND is_read=0 AND id IN ({placeholders})"
        );
        let mut values: Vec<&dyn rusqlite::ToSql> = vec![&user_id];
        values.extend(ids.iter().map(|id| id as &dyn rusqlite::ToSql));
        c.execute(&sql, values.as_slice()).unwrap_or(0)
    };
    resp(200, json!({"message":"Notifikasi ditandai terbaca.","updated":updated}))
}

// ---------- Token push FCM ----------

/// Daftarkan token FCM perangkat ini: {token, platform, device_id}.
/// Idempoten (upsert per token unik); aman dipanggil tiap login dan
/// tiap token FCM berotasi. Token tidak pernah diecho kembali.
pub async fn register_push_token(request: Request) -> Response {
    let Some(user) = auth(&request) else { return unauthorized() };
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
    let c = db::conn();
    match push::upsert_token(&c, user_id, token, &platform, device_id) {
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
    let Some(user) = auth(&request) else { return unauthorized() };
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
    let c = db::conn();
    let removed = push::remove_token(&c, user_id, token, device_id);
    resp(
        200,
        json!({"message":"Token push dilepas.","registered":false,"removed":removed}),
    )
}

/// Broadcast admin ke semua pengguna: notifikasi in-app + push FCM
/// (push hanya terkirim bila Firebase terkonfigurasi di server).
pub async fn broadcast_notification(request: Request) -> Response {
    if let Err(resp) = admin_user(&request) { return resp; }
    let body = body_json(&request);
    let title = body["title"].as_str().unwrap_or("E-ABSENSI").trim();
    let text = body["body"].as_str().unwrap_or_default().trim();
    if title.is_empty() || text.is_empty() || title.len() > 120 || text.len() > 500 {
        return err_code(422, "broadcast_invalid", "Judul dan isi notifikasi wajib diisi.");
    }
    let c = db::conn();
    let ids: Vec<i64> = c.prepare_cached("SELECT id FROM users ORDER BY id")
        .and_then(|mut stmt| stmt.query_map([], |r| r.get::<_, i64>(0))
            .map(|rows| rows.filter_map(|r| r.ok()).collect()))
        .unwrap_or_default();
    for id in &ids { db::notify(&c, *id, title, text, "system"); }
    resp(200, json!({
        "message": "Notifikasi terkirim ke semua pengguna.",
        "recipients": ids.len(),
        "firebase_configured": push::configured()
    }))
}
