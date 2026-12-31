//! Halaman Inertia panel admin.

use laravel::cookie::{Cookie, SameSite};
use laravel::inertia::{self, props};
use laravel::prelude::*;
use serde_json::Value;

use super::common::*;
use crate::repositories::{Delete, query};
use crate::http::handlers::{body_json, issue_token, month_param, query_param};
use crate::http::holidays;
use crate::infrastructure::settings as settings_infra;
use crate::services::{auth as authsvc, clock, db};

// ---------- Halaman Inertia ----------

pub async fn login_page(request: Request) -> Response {
    if admin_from_cookie(&request).is_some() {
        return redirect("/admin");
    }
    inertia::render("Admin/Login", props! { error => Value::Null }).into_response()
}

pub async fn login(request: Request) -> Response {
    let body = body_json(&request);
    let ident = body["username"].as_str()
        .or_else(|| body["email"].as_str())
        .unwrap_or_default().trim().to_lowercase();
    let password = body["password"].as_str().unwrap_or_default();
    let c = db::conn();
    // Kompleks: OR dua kolom dengan satu parameter yang sama tidak
    // didukung builder (where builder digabung AND).
    let row = query::complex_first(
        &c,
        "SELECT id,password_hash,role FROM users WHERE username=?1 OR email=?1",
        &[&ident],
        |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)),
    );
    let verified = match &row {
        Ok((_, hash, role)) => role == "admin" && authsvc::verify_password(password, hash),
        Err(_) => {
            let _ = authsvc::verify_password(password, "s256$00$00");
            false
        }
    };
    match row {
        Ok((id, _, _)) if verified => {
            let token = issue_token(&c, id);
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
        _ => inertia::render("Admin/Login", props! {
            error => "Username atau kata sandi admin salah."
        })
        .with_status(422)
        .into_response(),
    }
}

pub async fn logout(request: Request) -> Response {
    if let Some(token) = request.cookie(ADMIN_COOKIE) {
        let c = db::conn();
        let _ = Delete::from("tokens")
            .where_eq("token_hash", authsvc::sha256_hex(token.trim()))
            .execute(&c);
    }
    Redirect::to("/admin/login")
        .without_cookie(Cookie::new(ADMIN_COOKIE, "").path("/"))
        .into_response()
}

pub async fn dashboard_page(request: Request) -> Response {
    if let Err(r) = require_admin(&request) {
        return r;
    }
    let c = db::conn();
    let (today, _, _) = clock::now_wib();
    inertia::render("Admin/Dashboard", props! {
        stats => dashboard_data(&c),
        attendance => attendance_data(&c, &today),
    })
    .into_response()
}

pub async fn employees_page(request: Request) -> Response {
    if let Err(r) = require_admin(&request) {
        return r;
    }
    let c = db::conn();
    inertia::render("Admin/Employees", props! {
        employees => employees_data(&c),
        offices => offices_data(&c),
        shifts => shifts_data(&c),
    })
    .into_response()
}

pub async fn attendance_page(request: Request) -> Response {
    if let Err(r) = require_admin(&request) {
        return r;
    }
    let (today, _, _) = clock::now_wib();
    let date = query_param(&request, "date")
        .filter(|d| clock::valid_date(d))
        .unwrap_or(today);
    let c = db::conn();
    inertia::render("Admin/Attendance", props! {
        date => date.clone(),
        attendance => attendance_data(&c, &date),
    })
    .into_response()
}

pub async fn approvals_page(request: Request) -> Response {
    if let Err(r) = require_admin(&request) {
        return r;
    }
    let c = db::conn();
    let (attendances, leaves, overtimes, shift_swaps, face_changes) = approvals_data(&c);
    inertia::render("Admin/Approvals", props! {
        attendances => attendances,
        leaves => leaves,
        overtimes => overtimes,
        shift_swaps => shift_swaps,
        face_changes => face_changes,
    })
    .into_response()
}

pub async fn offices_page(request: Request) -> Response {
    if let Err(r) = require_admin(&request) {
        return r;
    }
    let c = db::conn();
    inertia::render("Admin/Offices", props! { offices => offices_data(&c) }).into_response()
}

pub async fn shifts_page(request: Request) -> Response {
    if let Err(r) = require_admin(&request) {
        return r;
    }
    let c = db::conn();
    inertia::render("Admin/Shifts", props! { shifts => shifts_data(&c) }).into_response()
}

pub async fn reports_page(request: Request) -> Response {
    if let Err(r) = require_admin(&request) {
        return r;
    }
    let month = month_param(&request);
    let c = db::conn();
    inertia::render("Admin/Reports", props! {
        report => report_data(&c, &month),
    })
    .into_response()
}


pub async fn holidays_page(request: Request) -> Response {
    if let Err(r) = require_admin(&request) {
        return r;
    }
    let month = month_param(&request);
    let c = db::conn();
    inertia::render("Admin/Holidays", props! {
        month => month.clone(),
        holidays => holidays::holidays_data(&c, &month),
    })
    .into_response()
}


pub async fn settings_page(request: Request) -> Response {
    if let Err(r) = require_admin(&request) {
        return r;
    }
    let c = db::conn();
    inertia::render("Admin/Settings", props! {
        settings => settings_infra::settings_json(&c),
    })
    .into_response()
}

