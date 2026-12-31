//! Konfigurasi cache bawaan Laravel-Rust (docs/cache.md).
//!
//! Store dipilih lewat env `CACHE_STORE`:
//! - tidak diisi / `memory` (bawaan): cache di memori proses,
//!   aplikasi tetap jalan tanpa Redis sama sekali;
//! - `redis`: cache bersama di Redis (koneksi `cache`,
//!   database `REDIS_CACHE_DB`, bawaan 1);
//! - `failover` (disarankan production): Redis dulu, jatuh ke
//!   `memory` bila Redis tidak bisa dihubungi, jadi Redis mati
//!   tidak menjatuhkan absensi. Store `failover` bawaan framework
//!   adalah database -> memory; di sini didefinisikan ulang
//!   menjadi redis -> memory sesuai docs/cache.md
//!   ("Defining your own stores" / "Failing over").
//!
//! `CACHE_PREFIX` (env) ditambahkan framework di depan semua key;
//! key aplikasi sendiri sudah berprefix versi `eabsensi:v1:...`
//! (lihat services/cache.rs).

use laravel::config::cache::{Cache, StoreConfig};
use laravel::config::{self, Env};

#[config::section]
fn cache(env: &Env) -> Cache {
    let mut cache = Cache::from_env(env);
    cache.add_store("failover", StoreConfig::failover(["redis", "memory"]));
    cache
}
