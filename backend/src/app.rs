use crate::http::middleware::HandleInertiaRequests;
use crate::routes;
use laravel::{foundation::ApplicationBuilder, inertia, Application};

laravel::db::migrations!(fn migrations = "database/migrations");

/// Header keamanan global: CSP ketat yang tetap mengizinkan aset
/// panel admin same-origin (Vite build + Astryx) dan peta
/// OpenStreetMap, plus HSTS hanya bila request benar-benar HTTPS
/// (tidak pernah di HTTP cleartext, agar tidak mengunci domain
/// yang belum punya sertifikat). SecurityHeaders framework hanya
/// menambah X-Frame-Options + nosniff, tanpa CSP.
struct SecurityHeadersPlus;

impl laravel::http::Middleware for SecurityHeadersPlus {
    async fn handle(
        &self,
        request: laravel::http::Request,
        next: laravel::http::Next,
    ) -> laravel::Result<laravel::http::Response> {
        let https = crate::http::v020_common::request_is_https(&request);
        let mut response = next.run(request).await;
        response = response
            .with_header(
                "content-security-policy",
                "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; \
                 img-src 'self' data: blob: https://*.tile.openstreetmap.org; \
                 font-src 'self' data:; connect-src 'self' ws: wss:; \
                 frame-ancestors 'none'; base-uri 'self'; form-action 'self'; object-src 'none'",
            )
            .with_header("referrer-policy", "strict-origin-when-cross-origin")
            .with_header(
                "permissions-policy",
                "camera=(self), microphone=(self), geolocation=(self)",
            );
        if https {
            response = response.with_header(
                "strict-transport-security",
                "max-age=31536000; includeSubDomains",
            );
        }
        Ok(response)
    }
}

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .booted(|_app| async move {
            // Migrasi + seed idempoten hanya saat serve (tanpa
            // argumen / perintah serve), bukan perintah console
            // seperti migrate/db:seed yang mengelola sendiri.
            let args: Vec<String> = std::env::args().collect();
            if args.len() <= 1 || args.get(1).map(String::as_str) == Some("serve") {
                crate::services::db::init().await?;
            }
            Ok(())
        })
        .with_routing(|routing, _| {
            // API mobile stateless (Bearer) di root port khusus;
            // panel admin Inertia React di grup web (/admin).
            routing
                .routes(routes::api::routes)
                .web(routes::web::routes)
                .health("/up");
        })
        .with_middleware(|middleware, _| {
            // Hanya proxy loopback (nginx di VPS yang sama) yang
            // boleh meneruskan X-Forwarded-*; klien publik langsung
            // tidak bisa memalsukan skema HTTPS/host lewat header.
            middleware.trust_proxies(["127.0.0.1", "::1"]);
            // Tanpa "*": host sah = IP VPS, loopback, dan host
            // APP_URL (domain HTTPS nanti) bila terkonfigurasi.
            let mut hosts = vec![
                "109.123.235.168".to_string(),
                "127.0.0.1".to_string(),
                "localhost".to_string(),
                // Dashboard + API HTTPS produksi (ejaan persis
                // "neza"); tanpa ini Host salah satu vhost
                // ditolak/direwrite dan CSRF Origin tak cocok.
                "neza-workforce.nurqalam.my.id".to_string(),
                "api-neza-workforce.nurqalam.my.id".to_string(),
            ];
            if let Ok(list) = std::env::var("TRUSTED_HOSTS") {
                for host in list.split(',') {
                    let host = host.trim();
                    if !host.is_empty() && !hosts.iter().any(|h| h == host) {
                        hosts.push(host.to_string());
                    }
                }
            }
            if let Ok(app_url) = std::env::var("APP_URL") {
                if let Some(authority) = app_url
                    .trim()
                    .split_once("://")
                    .map(|(_, rest)| rest.split('/').next().unwrap_or_default())
                {
                    let host = authority.split(':').next().unwrap_or_default().trim();
                    if !host.is_empty() && !hosts.iter().any(|h| h == host) {
                        hosts.push(host.to_string());
                    }
                }
            }
            middleware.trust_hosts(hosts);
            middleware.append(SecurityHeadersPlus);
            middleware.web(|web| {
                web.append(inertia::middleware(HandleInertiaRequests));
            });
        })
}
pub fn create() -> Application {
    configure().create()
}
