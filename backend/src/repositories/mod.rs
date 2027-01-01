//! Repository layer: satu-satunya lapisan yang mengakses database.
//!
//! Handler -> service/application -> repository -> ORM/query builder
//! bawaan Laravel-Rust (`Model::query()` dengan kolom typed dan
//! `laravel::db::table` + `col` + `values!`). Tidak ada query
//! builder/ORM buatan sendiri di sini: repository hanya berisi
//! fungsi query spesifik per agregat yang memakai API bawaan.
//!
//! SQL mentah hanya boleh lewat jalur raw bawaan framework
//! (`laravel::db::query!`) untuk query yang benar-benar tidak bisa
//! dinyatakan builder (mis. CTE rekursif), dan wajib diberi komentar
//! alasan kompleks di tiap pemakaian.
//!
//! Timestamp created_at/updated_at ditulis sebagai string UTC
//! "YYYY-MM-DD HH:MM:SS" (format `datetime('now')` yang selama ini
//! tersimpan dan terkirim ke klien Android), bukan format ISO
//! Timestamp framework, agar kontrak JSON dan data lama tidak
//! berubah. Jam absensi (check_in_at dll.) adalah string WIB.

pub mod approvals;
pub mod attendances;
pub mod face;
pub mod face_changes;
pub mod holidays;
pub mod lifecycle;
pub mod leave_overtime;
pub mod notifications;
pub mod offices;
pub mod push_tokens;
pub mod recap;
pub mod security;
pub mod settings;
pub mod shift_swaps;
pub mod stats;
pub mod users;
pub mod v020;
pub mod workflow;

/// Sekarang dalam format timestamp tersimpan (UTC, lihat di atas).
pub fn now_string() -> String {
    crate::services::clock::now_utc_string()
}
