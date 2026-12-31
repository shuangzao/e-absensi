//! Notifikasi dalam aplikasi, termasuk pemberitahuan pengajuan baru
//! ke atasan langsung dan admin.

use rusqlite::Connection;

use crate::repositories::query::{complex_execute, complex_get};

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
    // Kompleks: predikat penerima OR + subquery atasan dengan
    // parameter di dalam subquery tidak bisa disusun builder
    // (where_expr statis tanpa parameter), dan INSERT-SELECT
    // harus tetap satu pernyataan dengan predikat yang sama
    // persis untuk push FCM dan baris notifikasi.
    let admin_flag = admin_only as i64;
    let recipients: Vec<i64> = complex_get(
        c,
        "SELECT u.id FROM users u
         WHERE u.id<>?1
           AND (u.role='admin'
                OR (?2=0 AND u.id=(SELECT supervisor_id FROM users WHERE id=?1)))",
        &[&owner_id, &admin_flag],
        |r| r.get::<_, i64>(0),
    );
    let notif_type = db::notification_type(kind);
    // Kompleks: INSERT-SELECT satu pernyataan (lihat alasan di atas).
    let inserted = complex_execute(
        c,
        "INSERT INTO notifications(user_id,title,body,type,created_at,updated_at)
         SELECT u.id,?2,?3,?4,datetime('now'),datetime('now')
         FROM users u
         WHERE u.id<>?1
           AND (u.role='admin'
                OR (?5=0 AND u.id=(SELECT supervisor_id FROM users WHERE id=?1)))",
        &[&owner_id, &title, &body, &notif_type, &admin_flag],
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
