//! CORS dibatasi origin tertentu (audit v0.2.0: bawaan framework
//! `*` untuk api/*). Klien utama Android native tidak butuh CORS;
//! panel admin same-origin. Origin lintas situs hanya yang disebut
//! eksplisit di env `CORS_ALLOWED_ORIGINS` (pisah koma), ditambah
//! origin `APP_URL` dan localhost untuk pengembangan. Kredensial
//! (cookie) hanya untuk origin daftar itu, tidak pernah `*`.

use laravel::config::cors::{Allowed, Cors};
use laravel::config::{self, Env};

fn origin_of(url: &str) -> Option<String> {
    let (scheme, rest) = url.trim().split_once("://")?;
    let authority = rest.split('/').next()?.trim();
    if authority.is_empty() || !matches!(scheme, "http" | "https") {
        return None;
    }
    Some(format!("{scheme}://{authority}"))
}

#[config::section]
fn cors(env: &Env) -> Cors {
    let mut origins: Vec<String> = Vec::new();
    if let Some(raw) = env.get::<String>("CORS_ALLOWED_ORIGINS") {
        for item in raw.split(',') {
            if let Some(origin) = origin_of(item) {
                if !origins.contains(&origin) {
                    origins.push(origin);
                }
            }
        }
    }
    if let Some(app_url) = env.get::<String>("APP_URL") {
        if let Some(origin) = origin_of(&app_url) {
            if !origins.contains(&origin) {
                origins.push(origin);
            }
        }
    }
    for dev in [
        "http://localhost:8082",
        "http://127.0.0.1:8082",
        "http://localhost:5173",
        "http://127.0.0.1:5173",
    ] {
        origins.push(dev.to_string());
    }
    Cors {
        paths: vec!["api/*".to_string()],
        origins: Allowed::only(origins),
        origin_patterns: Vec::new(),
        methods: Allowed::only(["GET", "POST", "PATCH", "DELETE", "OPTIONS"]),
        headers: Allowed::only([
            "authorization",
            "content-type",
            "accept",
            "x-xsrf-token",
            "x-csrf-token",
            "x-requested-with",
            "x-scheduler-secret",
        ]),
        exposed_headers: Vec::new(),
        max_age: None,
        credentials: true,
    }
}
