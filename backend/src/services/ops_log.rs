//! Logging terstruktur satu baris JSON ke stdout (ditangkap
//! systemd/journal di VPS) dan opsional ke berkas
//! `EABSENSI_LOG_FILE`. Tanpa dependensi logging baru; jangan
//! pernah menulis secret/token/PIN ke sini.

use serde_json::{Value, json};

use crate::services::clock;

pub fn log_event(level: &str, event: &str, fields: Value) {
    let line = json!({
        "ts": clock::now_utc_string(),
        "level": level,
        "service": "e-absensi",
        "event": event,
        "fields": fields,
    })
    .to_string();
    println!("{line}");
    if let Ok(path) = std::env::var("EABSENSI_LOG_FILE") {
        let path = path.trim().to_string();
        if !path.is_empty() {
            use std::io::Write;
            if let Ok(mut file) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&path)
            {
                let _ = writeln!(file, "{line}");
            }
        }
    }
}
