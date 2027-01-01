//! Repository notifikasi dalam aplikasi: buat (satu/banyak
//! penerima), daftar, tandai terbaca, dan pemetaan type kontrak.

use laravel::db::{self, col, values};
use serde_json::{Value, json};

use super::now_string;
use crate::models::Notification;

/// Type notifikasi kontrak: attendance, leave, overtime,
/// shift_swap, face, approval, system, registration,
/// registration_approved, registration_rejected. Nilai lain (mis. "info"
/// lama) dipetakan ke "system" agar klien tidak menerima type
/// di luar kontrak.
pub fn notification_type(kind: &str) -> &'static str {
    match kind {
        "attendance" => "attendance",
        "leave" => "leave",
        "overtime" => "overtime",
        "shift_swap" => "shift_swap",
        "face" => "face",
        "approval" => "approval",
        "registration" => "registration",
        "registration_approved" => "registration_approved",
        "registration_rejected" => "registration_rejected",
        "chat" => "chat",
        "payslip" => "payslip",
        "hr" => "hr",
        _ => "system",
    }
}

const CONTRACT_TYPES: [&str; 13] = [
    "attendance", "leave", "overtime", "shift_swap", "face",
    "approval", "system", "registration", "registration_approved",
    "registration_rejected", "chat", "payslip", "hr",
];

/// Buat satu notifikasi; true bila tersimpan (push FCM hanya
/// diantrekan pemanggil bila tersimpan).
pub async fn insert_notification(
    user_id: i64,
    title: &str,
    body: &str,
    kind: &str,
) -> bool {
    insert_notification_target(user_id, title, body, kind, None, None).await
}

/// Sama, dengan target deep link (jenis + id baris tujuan) supaya
/// klik notifikasi membuka detail konteksnya langsung.
pub async fn insert_notification_target(
    user_id: i64,
    title: &str,
    body: &str,
    kind: &str,
    target_type: Option<&str>,
    target_id: Option<i64>,
) -> bool {
    let now = now_string();
    db::table("notifications")
        .insert(values! {
            user_id: user_id,
            title: title,
            body: body,
            "type": notification_type(kind),
            target_type: target_type,
            target_id: target_id,
            created_at: now.clone(),
            updated_at: now,
        })
        .await
        .is_ok()
}

/// Buat notifikasi yang sama untuk banyak penerima dalam satu
/// insert; true bila tersimpan.
pub async fn insert_notifications(
    user_ids: &[i64],
    title: &str,
    body: &str,
    kind: &str,
) -> bool {
    if user_ids.is_empty() {
        return true;
    }
    let now = now_string();
    let rows: Vec<_> = user_ids
        .iter()
        .map(|user_id| {
            values! {
                user_id: *user_id,
                title: title,
                body: body,
                "type": notification_type(kind),
                created_at: now.clone(),
                updated_at: now.clone(),
            }
        })
        .collect();
    db::table("notifications").insert(rows).await.is_ok()
}

/// Daftar notifikasi pengguna (terbaru dulu) + jumlah belum dibaca.
pub async fn list_notifications(user_id: i64) -> (Vec<Value>, i64) {
    #[derive(db::FromRow)]
    struct Row {
        id: i64,
        title: String,
        body: String,
        #[db(rename = "type")]
        kind: String,
        is_read: i64,
        created_at: Option<String>,
        target_type: Option<String>,
        target_id: Option<i64>,
    }
    let items = db::table("notifications")
        .select(["id", "title", "body", "type", "is_read", "created_at", "target_type", "target_id"])
        .filter(col("user_id").eq(user_id))
        .order_by(col("id").desc())
        .limit(100)
        .get::<Row>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|r| {
            json!({
                "id": r.id, "title": r.title,
                "body": r.body, "type": notification_type(&r.kind),
                "is_read": r.is_read == 1, "read": r.is_read == 1,
                "created_at": r.created_at,
                "target_type": r.target_type, "target_id": r.target_id
            })
        })
        .collect();
    let unread = Notification::query()
        .filter(
            Notification::user_id.eq(user_id)
                & Notification::is_read.eq(false),
        )
        .count()
        .await
        .unwrap_or(0) as i64;
    (items, unread)
}

/// Tandai terbaca: tanpa id = semua, dengan ids = yang disebut
/// saja. Mengembalikan jumlah yang berubah.
pub async fn mark_read(user_id: i64, ids: &[i64]) -> u64 {
    let mut query = db::table("notifications")
        .filter(col("user_id").eq(user_id) & col("is_read").eq(0i64));
    if !ids.is_empty() {
        query = query.filter(col("id").is_in(ids));
    }
    query
        .update(values! {
            is_read: 1i64,
            updated_at: now_string(),
        })
        .await
        .unwrap_or(0)
}

/// Type notifikasi lama di luar kontrak dipetakan ke 'system'
/// (dijalankan saat boot).
pub async fn normalize_legacy_types() {
    let _ = db::table("notifications")
        .filter(col("type").is_not_in(CONTRACT_TYPES))
        .update(values! { "type": "system" })
        .await;
}
