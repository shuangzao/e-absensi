//! Notifikasi dalam aplikasi, termasuk pemberitahuan pengajuan baru
//! ke atasan langsung dan admin.

use rusqlite::{Connection, params};

use crate::services::db;

pub fn notify(c: &Connection, user_id: i64, title: &str, body: &str, kind: &str) {
    db::notify(c, user_id, title, body, kind);
}

/// Beri tahu pihak yang berhak memutuskan pengajuan milik `owner_id`:
/// atasan langsungnya + semua admin (kecuali pemilik sendiri).
/// `admin_only` untuk ganti wajah.
pub fn notify_approvers(
    c: &Connection,
    owner_id: i64,
    title: &str,
    body: &str,
    kind: &str,
    admin_only: bool,
) {
    let mut recipients: Vec<i64> = Vec::new();
    if !admin_only {
        if let Ok(supervisor) = c.query_row(
            "SELECT supervisor_id FROM users WHERE id=?1",
            params![owner_id],
            |r| r.get::<_, Option<i64>>(0),
        ) {
            if let Some(id) = supervisor {
                recipients.push(id);
            }
        }
    }
    if let Ok(mut stmt) = c.prepare("SELECT id FROM users WHERE role='admin'") {
        if let Ok(rows) = stmt.query_map([], |r| r.get::<_, i64>(0)) {
            recipients.extend(rows.filter_map(|r| r.ok()));
        }
    }
    recipients.sort_unstable();
    recipients.dedup();
    for id in recipients {
        if id != owner_id {
            db::notify(c, id, title, body, kind);
        }
    }
}
