//! Konfigurasi Redis bawaan Laravel-Rust (docs/redis.md).
//!
//! Dua koneksi dari env yang sama (`Redis::from_env`):
//! - `default`: `REDIS_URL` (bawaan `redis://127.0.0.1:6379`),
//!   database `REDIS_DB` (bawaan 0) — dipakai lock cache;
//! - `cache`: URL sama, database `REDIS_CACHE_DB` (bawaan 1) —
//!   dipakai store cache `redis`, terpisah agar flush cache
//!   tidak menghapus data lain.
//!
//! Membaca konfigurasi tidak membuka koneksi; tanpa
//! `CACHE_STORE=redis|failover` Redis tidak pernah dihubungi,
//! jadi aplikasi tetap jalan di mesin tanpa Redis.
//!
//! Timeout respons diturunkan dari bawaan 5 detik menjadi
//! 2 detik: Redis production ada di localhost yang sama, dan
//! cache yang lambat tidak boleh menahan request absensi.
//! Timeout koneksi tetap bawaan framework (1 detik).

use laravel::config::redis::Redis;
use laravel::config::{self, Env};
use laravel::time::ToSpan;

#[config::section]
fn redis(env: &Env) -> Redis {
    let mut redis = Redis::from_env(env);
    for connection in redis.connections.values_mut() {
        connection.response_timeout = Some(2.seconds().into());
    }
    redis
}
