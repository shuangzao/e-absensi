//! Notifikasi dalam aplikasi, termasuk pemberitahuan pengajuan baru
//! ke atasan langsung dan admin.

use rusqlite::{Connection, params};

use crate::services::db;

pub fn notify(c: &Connection, user_id: i64, title: &str, body: &str, kind: &str) {
    db::notify(c, user_id, title, body, kind);
}

/// Beri tahu pihak yang berhak memutuskan pengajuan milik `owner_id`:
/// atasan langsungnya + semua admin (kecuali pemilik sendiri), dalam
/// satu INSERT-SELECT. `admin_only` untuk ganti wajah.
pub fn notify_approvers(
    c: &Connection,
    owner_id: i64,
    title: &str,
    body: &str,
    kind: &str,
    admin_only: bool,
) {
    // Penerima dihitung dengan predikat yang sama persis untuk
    // push FCM; INSERT-SELECT di bawah tetap satu pernyataan.
    let recipients: Vec<i64> = c
        .prepare_cached(
            "SELECT u.id FROM users u
             WHERE u.id<>?1
               AND (u.role='admin'
                    OR (?2=0 AND u.id=(SELECT supervisor_id FROM users WHERE id=?1)))",
        )
        .and_then(|mut stmt| {
            stmt.query_map(params![owner_id, admin_only as i64], |r| {
                r.get::<_, i64>(0)
            })
            .map(|rows| rows.filter_map(|r| r.ok()).collect())
        })
        .unwrap_or_default();
    let inserted = c.execute(
        "INSERT INTO notifications(user_id,title,body,type,created_at,updated_at)
         SELECT u.id,?2,?3,?4,datetime('now'),datetime('now')
         FROM users u
         WHERE u.id<>?1
           AND (u.role='admin'
                OR (?5=0 AND u.id=(SELECT supervisor_id FROM users WHERE id=?1)))",
        params![
            owner_id,
            title,
            body,
            db::notification_type(kind),
            admin_only as i64
        ],
    );
    if inserted.is_ok() {
        // Non-blocking: diantrekan ke thread pekerja FCM.
        crate::services::push::dispatch(
            recipients,
            title,
            body,
            db::notification_type(kind),
        );
    }
}
