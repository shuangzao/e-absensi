use laravel::{Application, foundation::ApplicationBuilder, inertia};
use crate::http::middleware::HandleInertiaRequests;
use crate::routes;

laravel::db::migrations!(fn migrations = "database/migrations");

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
            middleware.trust_hosts(["109.123.235.168", "127.0.0.1", "localhost", "*"]);
            middleware.web(|web| {
                web.append(inertia::middleware(HandleInertiaRequests));
            });
        })
}
pub fn create() -> Application { configure().create() }
