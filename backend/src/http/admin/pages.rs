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
use crate::services::{auth as authsvc, clock};

// ---------- Halaman Inertia ----------

pub async fn login_page(request: Request) -> Response {
    if admin_from_cookie(&request).await.is_some() {
        return redirect("/admin");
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
    let row = users::find_login_user(&ident).await;
    let verified = match &row {
        Some((_, hash, role)) => {
            crate::domain::rbac::Role::parse(&role).is_admin_like()
                && authsvc::verify_password(password, hash)
        }
        None => {
            let _ = authsvc::verify_password(password, "s256$00$00");
            false
        }
    };
    match row {
        Some((id, _, _)) if verified => {
            let token = issue_token(id).await;
            Redirect::to("/admin")
                .with_cookie(
                    Cookie::new(ADMIN_COOKIE, token)
                        .max_age(7.days())
                        .http_only(true)
                        .same_site(SameSite::Lax)
                        .path("/"),
                )
                .into_response()
        }
        _ => inertia::render(
            "Admin/Login",
            props! {
                error => "Username atau kata sandi admin salah."
            },
        )
        .with_status(422)
        .into_response(),
    }
}

pub async fn logout(request: Request) -> Response {
    if let Some(token) = request.cookie(ADMIN_COOKIE) {
        users::delete_token(token.trim()).await;
    }
    Redirect::to("/admin/login")
        .without_cookie(Cookie::new(ADMIN_COOKIE, "").path("/"))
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
    if let Err(r) = require_admin(&request).await {
        return r;
    }
    let slug = request.path().trim_start_matches("/admin/hr/").trim_matches('/');
    let component = match slug {
        "divisions" => "Admin/Hr/Divisions",
        "tasks" => "Admin/Hr/Tasks",
        "announcements" => "Admin/Hr/Announcements",
        "documents" => "Admin/Hr/Documents",
        "reimbursements" => "Admin/Hr/Reimbursements",
        "assets" => "Admin/Hr/Assets",
        "surveys" => "Admin/Hr/Surveys",
        "payslips" => "Admin/Hr/Payslips",
        "wfh" => "Admin/Hr/Wfh",
        "audit" => "Admin/Hr/Audit",
        _ => return redirect("/admin"),
    };
    inertia::render(component, props! {}).into_response()
}
