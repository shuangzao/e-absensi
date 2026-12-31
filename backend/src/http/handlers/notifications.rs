//! Handler notifikasi dalam aplikasi.

use laravel::prelude::*;
use rusqlite::params;
use serde_json::{Value, json};

use super::common::*;
use crate::services::db;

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
