//! Notifikasi dalam aplikasi, termasuk pemberitahuan pengajuan
//! baru ke atasan langsung dan admin. Akses database lewat
//! repository (ORM/query builder bawaan).

use crate::repositories::{notifications as repo, users};
use crate::services::db;

pub async fn notify(user_id: i64, title: &str, body: &str, kind: &str) {
    db::notify(user_id, title, body, kind).await;
}

/// Beri tahu pihak yang berhak memutuskan pengajuan milik
/// `owner_id`: atasan langsungnya + semua admin (kecuali pemilik
/// sendiri). `admin_only` untuk ganti wajah.
pub async fn notify_approvers(
    owner_id: i64,
    title: &str,
    body: &str,
    kind: &str,
    admin_only: bool,
) {
    let recipients = users::approver_ids(owner_id, admin_only).await;
    if repo::insert_notifications(&recipients, title, body, kind).await {
        // Non-blocking: diantrekan ke pekerja FCM.
        crate::services::push::dispatch(
            recipients,
            title,
            body,
            repo::notification_type(kind),
        );
    }
}
