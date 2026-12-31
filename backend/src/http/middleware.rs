use laravel::inertia::{self, props, Props};
use laravel::prelude::*;
use serde_json::json;

use crate::http::admin::ADMIN_COOKIE;
use crate::repositories::users;

/// Middleware Inertia panel admin: props bersama `name` + `auth.user`
/// (admin yang login lewat cookie, atau null di halaman login).
pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let user = match request.cookie(ADMIN_COOKIE) {
            Some(token) => users::user_by_token(token.trim()).await,
            None => None,
        }
        .filter(|user| {
            crate::domain::rbac::Role::parse(user["role"].as_str().unwrap_or_default())
                .can_approve()
        })
        .map(users::strip_base_salary);
        Ok(props! {
            name => "E-Absensi Admin",
            auth => json!({ "user": user }),
        })
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}
