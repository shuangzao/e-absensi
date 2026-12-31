//! Repository token push FCM per pengguna.

use laravel::db::{self, col, values};

use super::now_string;
use crate::models::PushToken;

/// Upsert token: token unik global. Token yang sama didaftarkan
/// akun lain (HP berganti pemilik) berpindah kepemilikan. Bila
/// device_id diketahui, token lama perangkat+akun yang sama
/// dibuang (rotasi token FCM tidak menumpuk baris basi).
pub async fn upsert_token(
    user_id: i64,
    token: &str,
    platform: &str,
    device_id: Option<&str>,
) -> Result<(), ()> {
    let now = now_string();
    let excluded_device = db::excluded("device_id");
    db::table("push_tokens")
        .upsert(
            values! {
                user_id: user_id,
                token: token,
                platform: platform,
                device_id: device_id,
                created_at: now.clone(),
                updated_at: now.clone(),
            },
            ["token"],
            values! {
                user_id: db::excluded("user_id"),
                platform: db::excluded("platform"),
                // device_id lama dipertahankan bila pendaftaran baru
                // tidak menyebut perangkat.
                device_id: db::raw!(
                    "coalesce({excluded_device}, push_tokens.device_id)"),
                updated_at: now,
            },
        )
        .await
        .map_err(|_| ())?;
    if let Some(device) = device_id {
        let _ = PushToken::query()
            .filter(
                PushToken::user_id.eq(user_id)
                    & PushToken::device_id.eq(device)
                    & PushToken::token.ne(token),
            )
            .delete()
            .await;
    }
    Ok(())
}

/// Lepas token milik pengguna ini (logout/ganti akun). Idempoten:
/// mengembalikan jumlah baris terhapus, 0 bukan error.
pub async fn remove_token(
    user_id: i64,
    token: Option<&str>,
    device_id: Option<&str>,
) -> u64 {
    match (token, device_id) {
        (Some(token), _) => PushToken::query()
            .filter(
                PushToken::user_id.eq(user_id)
                    & PushToken::token.eq(token),
            )
            .delete()
            .await
            .unwrap_or(0),
        (None, Some(device)) => PushToken::query()
            .filter(
                PushToken::user_id.eq(user_id)
                    & PushToken::device_id.eq(device),
            )
            .delete()
            .await
            .unwrap_or(0),
        (None, None) => 0,
    }
}

/// (id baris, token) token pengguna, terbaru dulu.
pub async fn tokens_for_user(user_id: i64, limit: u64) -> Vec<(i64, String)> {
    #[derive(db::FromRow)]
    struct Row {
        id: i64,
        token: String,
    }
    db::table("push_tokens")
        .select(["id", "token"])
        .filter(col("user_id").eq(user_id))
        .order_by(col("updated_at").desc())
        .order_by(col("id").desc())
        .limit(limit)
        .get::<Row>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|r| (r.id, r.token))
        .collect()
}

/// Hapus token yang dijawab FCM UNREGISTERED.
pub async fn delete_tokens(ids: &[i64]) {
    if ids.is_empty() {
        return;
    }
    let _ = PushToken::query()
        .filter(PushToken::id.is_in(ids))
        .delete()
        .await;
}
