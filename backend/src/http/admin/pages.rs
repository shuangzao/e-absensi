//! Halaman Inertia panel admin.

use laravel::cookie::{Cookie, SameSite};
use laravel::inertia::{self, props};
use laravel::prelude::*;
use serde_json::Value;

use super::common::*;
use crate::http::handlers::{body_json, issue_token, month_param, query_param};
use crate::http::holidays;
use crate::infrastructure::settings as settings_infra;
use crate::repositories::users;
use crate::services::{auth as authsvc, clock, security};

// ---------- Halaman Inertia ----------

pub async fn login_page(request: Request) -> Response {
    if let Some(user) = panel_from_cookie(&request).await {
        return redirect(panel_home(&user));
    }
    inertia::render("Admin/Login", props! { error => Value::Null }).into_response()
}

pub async fn login(request: Request) -> Response {
    let body = body_json(&request);
    let ident = body["username"]
        .as_str()
        .or_else(|| body["email"].as_str())
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    let password = body["password"].as_str().unwrap_or_default();
    // Throttle login admin persisten (per identitas+IP dan per IP).
    let key = security::attempt_key(&request, "admin-login", &ident);
    let ip_key = security::attempt_key(&request, "admin-login-ip", "ip");
    for attempt_key in [&key, &ip_key] {
        if security::check_not_locked(attempt_key).await.is_err() {
            return inertia::render(
                "Admin/Login",
                props! {
                    error => "Terlalu banyak percobaan masuk gagal. Coba lagi nanti."
                },
            )
            .with_status(429)
            .into_response();
        }
    }
    let row = if ident.len() > 254 || password.len() > 256 {
        None
    } else {
        users::find_login_user(&ident).await
    };
    let verified = match &row {
        Some((_, hash, role)) => {
            crate::domain::rbac::Role::parse(role).can_approve()
                && authsvc::verify_password(password, hash)
        }
        None => {
            let _ = authsvc::verify_password(
                password,
                "pbkdf2-sha256$600000$00000000000000000000000000000000$\
                 0000000000000000000000000000000000000000000000000000000000000000",
            );
            false
        }
    };
    match row {
        Some((id, hash, role)) if verified => {
            security::clear(&key).await;
            if authsvc::needs_rehash(&hash) {
                users::set_password_hash(id, &authsvc::hash_password(password)).await;
            }
            let token = issue_token(id).await;
            let home = if crate::domain::rbac::Role::parse(&role).is_admin_like() {
                "/admin"
            } else {
                "/admin/hr/tasks"
            };
            Redirect::to(home)
                .with_cookie(
                    Cookie::new(ADMIN_COOKIE, token)
                        .max_age(7.days())
                        .http_only(true)
                        // Secure hanya lewat HTTPS (proxy/domain);
                        // HTTP lokal/VPS tanpa domain tetap bisa login.
                        .secure(crate::http::v020_common::request_is_https(&request))
                        .same_site(SameSite::Lax)
                        .path("/"),
                )
                .into_response()
        }
        _ => {
            let _ = security::record_failure(
                &key,
                security::LOGIN_MAX_FAILURES,
                security::WINDOW_SECONDS,
                security::LOCK_SECONDS,
            )
            .await;
            let _ = security::record_failure(
                &ip_key,
                security::LOGIN_IP_MAX_FAILURES,
                security::WINDOW_SECONDS,
                security::LOCK_SECONDS,
            )
            .await;
            inertia::render(
                "Admin/Login",
                props! {
                    error => "Username atau kata sandi admin salah."
                },
            )
            .with_status(422)
            .into_response()
        }
    }
}

pub async fn logout(request: Request) -> Response {
    if let Some(token) = request.cookie(ADMIN_COOKIE) {
        users::delete_token(token.trim()).await;
    }
    Redirect::to("/admin/login")
        .without_cookie(
            Cookie::new(ADMIN_COOKIE, "")
                .path("/")
                .http_only(true)
                .secure(crate::http::v020_common::request_is_https(&request))
                .same_site(SameSite::Lax),
        )
        .into_response()
}

pub async fn dashboard_page(request: Request) -> Response {
    if let Err(r) = require_admin(&request).await {
        return r;
    }
    let (today, _, _) = clock::now_wib();
    inertia::render(
        "Admin/Dashboard",
        props! {
            stats => dashboard_data().await,
            attendance => attendance_data(&today).await,
        },
    )
    .into_response()
}

pub async fn employees_page(request: Request) -> Response {
    if let Err(r) = require_admin(&request).await {
        return r;
    }
    inertia::render(
        "Admin/Employees",
        props! {
            employees => employees_data().await,
            offices => offices_data().await,
            shifts => shifts_data().await,
            divisions => crate::repositories::v020::divisions_list().await,
        },
    )
    .into_response()
}

pub async fn attendance_page(request: Request) -> Response {
    if let Err(r) = require_admin(&request).await {
        return r;
    }
    let (today, _, _) = clock::now_wib();
    let date = query_param(&request, "date")
        .filter(|d| clock::valid_date(d))
        .unwrap_or(today);
    inertia::render(
        "Admin/Attendance",
        props! {
            date => date.clone(),
            attendance => attendance_data(&date).await,
        },
    )
    .into_response()
}

pub async fn approvals_page(request: Request) -> Response {
    if let Err(r) = require_admin(&request).await {
        return r;
    }
    let (attendances, leaves, overtimes, shift_swaps, face_changes) = approvals_data().await;
    inertia::render(
        "Admin/Approvals",
        props! {
            attendances => attendances,
            leaves => leaves,
            overtimes => overtimes,
            shift_swaps => shift_swaps,
            face_changes => face_changes,
        },
    )
    .into_response()
}

pub async fn offices_page(request: Request) -> Response {
    if let Err(r) = require_admin(&request).await {
        return r;
    }
    inertia::render("Admin/Offices", props! { offices => offices_data().await }).into_response()
}

pub async fn shifts_page(request: Request) -> Response {
    if let Err(r) = require_admin(&request).await {
        return r;
    }
    inertia::render("Admin/Shifts", props! { shifts => shifts_data().await }).into_response()
}

pub async fn reports_page(request: Request) -> Response {
    if let Err(r) = require_admin(&request).await {
        return r;
    }
    let month = month_param(&request);
    inertia::render(
        "Admin/Reports",
        props! {
            report => report_data(&month).await,
        },
    )
    .into_response()
}

pub async fn holidays_page(request: Request) -> Response {
    if let Err(r) = require_admin(&request).await {
        return r;
    }
    let month = month_param(&request);
    inertia::render(
        "Admin/Holidays",
        props! {
            month => month.clone(),
            holidays => holidays::holidays_data(&month).await,
        },
    )
    .into_response()
}

pub async fn settings_page(request: Request) -> Response {
    if let Err(r) = require_admin(&request).await {
        return r;
    }
    inertia::render(
        "Admin/Settings",
        props! {
            settings => settings_infra::settings_json().await,
        },
    )
    .into_response()
}

pub async fn hr_page(request: Request) -> Response {
    let Some(panel_user) = panel_from_cookie(&request).await else {
        return redirect("/admin/login");
    };
    let slug = request
        .path()
        .trim_start_matches("/admin/hr/")
        .trim_matches('/');
    // Menu dashboard terdedup mengikuti RBAC: supervisor lingkup
    // bawahan, manager tambah divisi/pengumuman/aset/survei,
    // dokumen/slip/audit owner-HR saja.
    let role = crate::domain::rbac::Role::parse(panel_user["role"].as_str().unwrap_or_default());
    let allowed = role.is_admin_like()
        || matches!(slug, "tasks" | "progress" | "wfh" | "reimbursements" | "workflow") && role.can_approve()
        || matches!(slug, "divisions" | "announcements" | "assets" | "surveys")
            && role.can_manage_content();
    if !allowed {
        return redirect("/admin/hr/tasks");
    }
    let component = match slug {
        "divisions" => "Admin/Hr/Divisions",
        "tasks" => "Admin/Hr/Tasks",
        "progress" => "Admin/Hr/Progress",
        "announcements" => "Admin/Hr/Announcements",
        "documents" => "Admin/Hr/Documents",
        "reimbursements" => "Admin/Hr/Reimbursements",
        "assets" => "Admin/Hr/Assets",
        "surveys" => "Admin/Hr/Surveys",
        "payslips" => "Admin/Hr/Payslips",
        "wfh" => "Admin/Hr/Wfh",
        "workflow" => "Admin/Hr/Workflow",
        "lifecycle" => "Admin/Hr/EmployeeLifecycle",
        "audit" => "Admin/Hr/Audit",
        _ => return redirect("/admin"),
    };
    inertia::render(component, props! {}).into_response()
}
