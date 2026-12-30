//! Panel admin: halaman Inertia React di `/admin` + API admin JSON
//! di `/api/admin/*` (approval izin/lembur, karyawan, kantor, shift,
//! laporan). Login admin memakai akun role `admin` dari env
//! ADMIN_USERNAME/ADMIN_PASSWORD; sesi web = token acak di cookie
//! HttpOnly (hash-nya saja yang disimpan, sama seperti token API).

use laravel::cookie::{Cookie, SameSite};
use laravel::inertia::{self, props};
use laravel::prelude::*;
use rusqlite::params;
use serde_json::{Value, json};

use crate::http::handlers::{
    attendance_json, auth, body_json, err_code, issue_token, leave_json, month_param,
    office_json, overtime_json, query_param, resp, shift_json, unauthorized, user_json,
};
use crate::services::{auth as authsvc, clock, db};

pub const ADMIN_COOKIE: &str = "eabsensi_admin";

fn admin_from_cookie(request: &Request) -> Option<Value> {
    let token = request.cookie(ADMIN_COOKIE)?;
    let user = db::user_by_token(token.trim())?;
    (user["role"].as_str() == Some("admin")).then_some(user)
}

/// Admin untuk API JSON: Bearer token akun role admin.
fn admin_from_bearer(request: &Request) -> Option<Value> {
    let user = auth(request)?;
    (user["role"].as_str() == Some("admin")).then_some(user)
}

fn forbidden() -> Response {
    err_code(403, "admin_only", "Hanya admin yang boleh mengakses ini.")
}

fn flash(message: &str) {
    let _ = inertia::flash("toast", message.to_string());
}

fn redirect(path: &str) -> Response {
    Redirect::to(path).into_response()
}

/// Halaman admin wajib login; belum login -> halaman login.
fn require_admin(request: &Request) -> Result<Value, Response> {
    admin_from_cookie(request).ok_or_else(|| redirect("/admin/login"))
}

fn path_id(request: &Request, segment: usize) -> Option<i64> {
    request
        .path()
        .split('/')
        .filter(|part| !part.is_empty())
        .nth(segment)
        .and_then(|part| part.parse::<i64>().ok())
}

// ---------- Data bersama halaman & API ----------

fn employees_data(c: &rusqlite::Connection) -> Value {
    let ids: Vec<i64> = c
        .prepare("SELECT id FROM users ORDER BY role DESC, name ASC")
        .and_then(|mut s| {
            s.query_map([], |r| r.get(0))
                .map(|rows| rows.filter_map(|r| r.ok()).collect())
        })
        .unwrap_or_default();
    let items: Vec<Value> = ids
        .iter()
        .map(|id| {
            let mut user = user_json(c, *id);
            if let Some(office_id) = user["office_id"].as_i64() {
                user["office_name"] = office_json(c, office_id)["name"].clone();
            }
            if let Some(shift_id) = user["shift_id"].as_i64() {
                user["shift_name"] = shift_json(c, shift_id)["name"].clone();
            }
            user
        })
        .collect();
    json!(items)
}

fn attendance_data(c: &rusqlite::Connection, date: &str) -> Value {
    let ids: Vec<i64> = c
        .prepare("SELECT id FROM attendances WHERE date=?1 ORDER BY check_in_at ASC")
        .and_then(|mut s| {
            s.query_map(params![date], |r| r.get(0))
                .map(|rows| rows.filter_map(|r| r.ok()).collect())
        })
        .unwrap_or_default();
    let items: Vec<Value> = ids
        .iter()
        .map(|id| {
            let mut att = attendance_json(c, *id);
            let user_id: i64 = c
                .query_row("SELECT user_id FROM attendances WHERE id=?1", params![id], |r| {
                    r.get(0)
                })
                .unwrap_or_default();
            let user = user_json(c, user_id);
            att["user_id"] = json!(user_id);
            att["employee_name"] = user["name"].clone();
            att["position"] = user["position"].clone();
            att
        })
        .collect();
    json!(items)
}

fn approvals_data(c: &rusqlite::Connection) -> (Value, Value) {
    let leave_ids: Vec<i64> = c
        .prepare("SELECT id FROM leave_requests ORDER BY (status='pending') DESC, id DESC LIMIT 100")
        .and_then(|mut s| {
            s.query_map([], |r| r.get(0))
                .map(|rows| rows.filter_map(|r| r.ok()).collect())
        })
        .unwrap_or_default();
    let leaves: Vec<Value> = leave_ids
        .iter()
        .map(|id| {
            let mut item = leave_json(c, *id);
            if let Some(user_id) = item["user_id"].as_i64() {
                item["employee_name"] = user_json(c, user_id)["name"].clone();
            }
            item
        })
        .collect();
    let overtime_ids: Vec<i64> = c
        .prepare("SELECT id FROM overtimes ORDER BY (status='pending') DESC, id DESC LIMIT 100")
        .and_then(|mut s| {
            s.query_map([], |r| r.get(0))
                .map(|rows| rows.filter_map(|r| r.ok()).collect())
        })
        .unwrap_or_default();
    let overtimes: Vec<Value> = overtime_ids
        .iter()
        .map(|id| {
            let mut item = overtime_json(c, *id);
            if let Some(user_id) = item["user_id"].as_i64() {
                item["employee_name"] = user_json(c, user_id)["name"].clone();
            }
            item
        })
        .collect();
    (json!(leaves), json!(overtimes))
}

fn offices_data(c: &rusqlite::Connection) -> Value {
    let ids: Vec<i64> = c
        .prepare("SELECT id FROM offices ORDER BY id")
        .and_then(|mut s| {
            s.query_map([], |r| r.get(0))
                .map(|rows| rows.filter_map(|r| r.ok()).collect())
        })
        .unwrap_or_default();
    json!(ids.iter().map(|id| office_json(c, *id)).collect::<Vec<_>>())
}

fn shifts_data(c: &rusqlite::Connection) -> Value {
    let ids: Vec<i64> = c
        .prepare("SELECT id FROM shifts ORDER BY id")
        .and_then(|mut s| {
            s.query_map([], |r| r.get(0))
                .map(|rows| rows.filter_map(|r| r.ok()).collect())
        })
        .unwrap_or_default();
    json!(ids.iter().map(|id| shift_json(c, *id)).collect::<Vec<_>>())
}

fn dashboard_data(c: &rusqlite::Connection) -> Value {
    let (today, _, _) = clock::now_wib();
    let month = clock::month_wib();
    let count = |sql: &str, p: &[&dyn rusqlite::ToSql]| -> i64 {
        c.query_row(sql, p, |r| r.get(0)).unwrap_or(0)
    };
    json!({
        "date": today,
        "month": month,
        "total_employees": count("SELECT COUNT(*) FROM users WHERE role='karyawan'", &[]),
        "present_today": count(
            "SELECT COUNT(*) FROM attendances WHERE date=?1 AND check_in_at IS NOT NULL", &[&today]),
        "late_today": count(
            "SELECT COUNT(*) FROM attendances WHERE date=?1 AND status='telat'", &[&today]),
        "on_break_now": count(
            "SELECT COUNT(*) FROM attendances WHERE date=?1 AND break_start_at IS NOT NULL AND break_end_at IS NULL",
            &[&today]),
        "checked_out_today": count(
            "SELECT COUNT(*) FROM attendances WHERE date=?1 AND check_out_at IS NOT NULL", &[&today]),
        "pending_leave": count("SELECT COUNT(*) FROM leave_requests WHERE status='pending'", &[]),
        "pending_overtime": count("SELECT COUNT(*) FROM overtimes WHERE status='pending'", &[]),
        "face_enrolled": count("SELECT COUNT(*) FROM face_templates", &[]),
        "device_flagged": count("SELECT COUNT(*) FROM users WHERE device_flagged=1", &[]),
        "present_month": count(
            "SELECT COUNT(*) FROM attendances WHERE substr(date,1,7)=?1 AND check_in_at IS NOT NULL",
            &[&month]),
    })
}

fn report_data(c: &rusqlite::Connection, month: &str) -> Value {
    let ids: Vec<i64> = c
        .prepare("SELECT id FROM users WHERE role='karyawan' ORDER BY name ASC")
        .and_then(|mut s| {
            s.query_map([], |r| r.get(0))
                .map(|rows| rows.filter_map(|r| r.ok()).collect())
        })
        .unwrap_or_default();
    let rows: Vec<Value> = ids
        .iter()
        .map(|id| {
            let s = crate::http::handlers::month_stats(c, *id, month);
            let user = user_json(c, *id);
            json!({
                "user_id": id,
                "name": user["name"], "position": user["position"],
                "present_days": s.present_days, "late_days": s.late_days,
                "late_minutes": s.late_minutes,
                "work_hours": (s.work_minutes as f64 / 60.0 * 100.0).round() / 100.0,
                "total_break_minutes": s.break_minutes, "break_days": s.break_days,
                "avg_break_minutes": if s.break_days > 0 {
                    (s.break_minutes as f64 / s.break_days as f64 * 10.0).round() / 10.0
                } else { 0.0 },
                "leave_approved": s.leave_days,
                "overtime_hours_approved": s.overtime_hours_approved,
                "overtime_pay_approved": s.overtime_amount_approved,
            })
        })
        .collect();
    json!({"month": month, "rows": rows})
}

// ---------- Aksi inti (dipakai halaman Inertia & API) ----------

fn review(c: &rusqlite::Connection, table: &str, id: i64, approve: bool,
          admin_id: i64, note: &str) -> Result<Value, Response> {
    let status = if approve { "disetujui" } else { "ditolak" };
    let user_id: Option<i64> = c
        .query_row(&format!("SELECT user_id FROM {table} WHERE id=?1"), params![id], |r| {
            r.get(0)
        })
        .ok();
    let Some(user_id) = user_id else {
        return Err(err_code(404, "not_found", "Pengajuan tidak ditemukan."));
    };
    let updated = c
        .execute(
            &format!(
                "UPDATE {table} SET status=?1,reviewed_by=?2,reviewed_at=datetime('now'),
                 review_note=?3,updated_at=datetime('now') WHERE id=?4 AND status='pending'"
            ),
            params![status, admin_id, note, id],
        )
        .unwrap_or(0);
    if updated == 0 {
        return Err(err_code(409, "already_reviewed",
            "Pengajuan ini sudah diputuskan sebelumnya."));
    }
    let kind = if table == "leave_requests" { "izin/cuti" } else { "lembur" };
    db::notify(c, user_id, &format!("Pengajuan {kind} {status}"),
        &format!("Pengajuan {kind} kamu {status} oleh admin.{}", 
            if note.is_empty() { String::new() } else { format!(" Catatan: {note}") }),
        if table == "leave_requests" { "leave" } else { "overtime" });
    Ok(json!({"id": id, "status": status}))
}

fn save_office(c: &rusqlite::Connection, id: Option<i64>, body: &Value) -> Result<Value, Response> {
    let name = body["name"].as_str().unwrap_or_default().trim();
    let address = body["address"].as_str().unwrap_or_default().trim();
    let lat = body["latitude"].as_f64().or_else(|| body["lat"].as_f64());
    let lng = body["longitude"].as_f64().or_else(|| body["lng"].as_f64());
    let radius = body["radius_m"].as_i64().or_else(|| body["radius"].as_i64()).unwrap_or(200);
    let (Some(lat), Some(lng)) = (lat, lng) else {
        return Err(err_code(422, "validation", "Koordinat kantor wajib diisi."));
    };
    if name.is_empty() || !crate::services::geo::valid_coord(lat, lng) || !(10..=100_000).contains(&radius) {
        return Err(err_code(422, "validation",
            "Nama, koordinat, dan radius (10-100000 m) kantor harus valid."));
    }
    let result = match id {
        Some(id) => c.execute(
            "UPDATE offices SET name=?1,address=?2,latitude=?3,longitude=?4,radius_m=?5,
             updated_at=datetime('now') WHERE id=?6",
            params![name, address, lat, lng, radius, id]),
        None => c.execute(
            "INSERT INTO offices(name,address,latitude,longitude,radius_m,created_at,updated_at)
             VALUES(?1,?2,?3,?4,?5,datetime('now'),datetime('now'))",
            params![name, address, lat, lng, radius]),
    };
    match result {
        Ok(0) => Err(err_code(404, "not_found", "Kantor tidak ditemukan.")),
        Ok(_) => Ok(office_json(c, id.unwrap_or_else(|| c.last_insert_rowid()))),
        Err(_) => Err(err_code(409, "conflict", "Nama kantor sudah dipakai.")),
    }
}

fn save_shift(c: &rusqlite::Connection, id: Option<i64>, body: &Value) -> Result<Value, Response> {
    let name = body["name"].as_str().unwrap_or_default().trim();
    let start = body["start_time"].as_str().unwrap_or_default().trim();
    let end = body["end_time"].as_str().unwrap_or_default().trim();
    let tolerance = body["late_tolerance_minutes"].as_i64().unwrap_or(15);
    let break_start = body["break_start_time"].as_str().unwrap_or("12:00").trim();
    let break_end = body["break_end_time"].as_str().unwrap_or("13:00").trim();
    let break_duration = body["break_duration_minutes"].as_i64().unwrap_or(60);
    if name.is_empty()
        || clock::parse_hhmm(start).is_none()
        || clock::parse_hhmm(end).is_none()
        || clock::parse_hhmm(break_start).is_none()
        || clock::parse_hhmm(break_end).is_none()
        || !(0..=240).contains(&tolerance)
        || !(0..=480).contains(&break_duration)
    {
        return Err(err_code(422, "validation",
            "Nama shift, jam kerja, dan jam istirahat (HH:MM) harus valid."));
    }
    let result = match id {
        Some(id) => c.execute(
            "UPDATE shifts SET name=?1,start_time=?2,end_time=?3,late_tolerance_minutes=?4,
             break_start_time=?5,break_end_time=?6,break_duration_minutes=?7,
             updated_at=datetime('now') WHERE id=?8",
            params![name, start, end, tolerance, break_start, break_end, break_duration, id]),
        None => c.execute(
            "INSERT INTO shifts(name,start_time,end_time,late_tolerance_minutes,
             break_start_time,break_end_time,break_duration_minutes,created_at,updated_at)
             VALUES(?1,?2,?3,?4,?5,?6,?7,datetime('now'),datetime('now'))",
            params![name, start, end, tolerance, break_start, break_end, break_duration]),
    };
    match result {
        Ok(0) => Err(err_code(404, "not_found", "Shift tidak ditemukan.")),
        Ok(_) => Ok(shift_json(c, id.unwrap_or_else(|| c.last_insert_rowid()))),
        Err(_) => Err(err_code(409, "conflict", "Nama shift sudah dipakai.")),
    }
}

fn update_employee(c: &rusqlite::Connection, id: i64, body: &Value) -> Result<Value, Response> {
    let current = user_json(c, id);
    if current.is_null() {
        return Err(err_code(404, "not_found", "Karyawan tidak ditemukan."));
    }
    let name = body["name"].as_str().map(str::trim).filter(|v| !v.is_empty())
        .unwrap_or_else(|| current["name"].as_str().unwrap_or_default());
    let position = body["position"].as_str().map(str::trim).filter(|v| !v.is_empty())
        .unwrap_or_else(|| current["position"].as_str().unwrap_or("Karyawan"));
    let role = body["role"].as_str().filter(|v| ["admin", "karyawan"].contains(v))
        .unwrap_or_else(|| current["role"].as_str().unwrap_or("karyawan"));
    let office_id = body["office_id"].as_i64().or_else(|| current["office_id"].as_i64());
    let shift_id = body["shift_id"].as_i64().or_else(|| current["shift_id"].as_i64());
    let base_salary = body["base_salary"].as_i64()
        .filter(|v| *v >= 0)
        .unwrap_or_else(|| current["base_salary"].as_i64().unwrap_or_default());
    let _ = c.execute(
        "UPDATE users SET name=?1,position=?2,role=?3,office_id=?4,shift_id=?5,
         base_salary=?6,updated_at=datetime('now') WHERE id=?7",
        params![name, position, role, office_id, shift_id, base_salary, id]);
    Ok(user_json(c, id))
}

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
    let row = c.query_row(
        "SELECT id,password_hash,role FROM users WHERE username=?1 OR email=?1",
        params![ident],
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
        let _ = c.execute("DELETE FROM tokens WHERE token_hash=?1",
            params![authsvc::sha256_hex(token.trim())]);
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
    let (leaves, overtimes) = approvals_data(&c);
    inertia::render("Admin/Approvals", props! {
        leaves => leaves,
        overtimes => overtimes,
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

// ---------- Aksi Inertia (POST lalu redirect) ----------

fn review_action(request: &Request, table: &str, approve: bool) -> Response {
    let admin = match require_admin(request) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let Some(id) = path_id(request, 3) else {
        return redirect("/admin/approvals");
    };
    let body = body_json(request);
    let note = body["note"].as_str().unwrap_or_default().trim();
    let c = db::conn();
    match review(&c, table, id, approve, admin["id"].as_i64().unwrap_or_default(), note) {
        Ok(v) => flash(&format!("Pengajuan {}.", v["status"].as_str().unwrap_or_default())),
        Err(_) => flash("Pengajuan gagal diputuskan (mungkin sudah diputuskan)."),
    }
    redirect("/admin/approvals")
}

pub async fn approve_leave(request: Request) -> Response {
    review_action(&request, "leave_requests", true)
}
pub async fn reject_leave(request: Request) -> Response {
    review_action(&request, "leave_requests", false)
}
pub async fn approve_overtime(request: Request) -> Response {
    review_action(&request, "overtimes", true)
}
pub async fn reject_overtime(request: Request) -> Response {
    review_action(&request, "overtimes", false)
}

pub async fn create_office(request: Request) -> Response {
    if let Err(r) = require_admin(&request) {
        return r;
    }
    let c = db::conn();
    match save_office(&c, None, &body_json(&request)) {
        Ok(_) => flash("Kantor ditambahkan."),
        Err(_) => flash("Kantor gagal disimpan. Periksa nama dan koordinat."),
    }
    redirect("/admin/offices")
}

pub async fn update_office(request: Request) -> Response {
    if let Err(r) = require_admin(&request) {
        return r;
    }
    let c = db::conn();
    match save_office(&c, path_id(&request, 2), &body_json(&request)) {
        Ok(_) => flash("Kantor diperbarui."),
        Err(_) => flash("Kantor gagal diperbarui."),
    }
    redirect("/admin/offices")
}

pub async fn delete_office(request: Request) -> Response {
    if let Err(r) = require_admin(&request) {
        return r;
    }
    let c = db::conn();
    if let Some(id) = path_id(&request, 2) {
        let used: i64 = c.query_row(
            "SELECT (SELECT COUNT(*) FROM users WHERE office_id=?1)
                  + (SELECT COUNT(*) FROM attendances WHERE office_id=?1)",
            params![id], |r| r.get(0)).unwrap_or(0);
        if used > 0 {
            flash("Kantor masih dipakai karyawan/absensi, tidak bisa dihapus.");
        } else {
            let _ = c.execute("DELETE FROM offices WHERE id=?1", params![id]);
            flash("Kantor dihapus.");
        }
    }
    redirect("/admin/offices")
}

pub async fn create_shift(request: Request) -> Response {
    if let Err(r) = require_admin(&request) {
        return r;
    }
    let c = db::conn();
    match save_shift(&c, None, &body_json(&request)) {
        Ok(_) => flash("Shift ditambahkan."),
        Err(_) => flash("Shift gagal disimpan. Periksa jam kerja dan istirahat."),
    }
    redirect("/admin/shifts")
}

pub async fn update_shift(request: Request) -> Response {
    if let Err(r) = require_admin(&request) {
        return r;
    }
    let c = db::conn();
    match save_shift(&c, path_id(&request, 2), &body_json(&request)) {
        Ok(_) => flash("Shift diperbarui."),
        Err(_) => flash("Shift gagal diperbarui."),
    }
    redirect("/admin/shifts")
}

pub async fn delete_shift(request: Request) -> Response {
    if let Err(r) = require_admin(&request) {
        return r;
    }
    let c = db::conn();
    if let Some(id) = path_id(&request, 2) {
        let used: i64 = c.query_row(
            "SELECT COUNT(*) FROM users WHERE shift_id=?1", params![id], |r| r.get(0))
            .unwrap_or(0);
        if used > 0 {
            flash("Shift masih dipakai karyawan, tidak bisa dihapus.");
        } else {
            let _ = c.execute("DELETE FROM shifts WHERE id=?1", params![id]);
            flash("Shift dihapus.");
        }
    }
    redirect("/admin/shifts")
}

pub async fn update_employee_page(request: Request) -> Response {
    if let Err(r) = require_admin(&request) {
        return r;
    }
    let c = db::conn();
    match path_id(&request, 2).map(|id| update_employee(&c, id, &body_json(&request))) {
        Some(Ok(_)) => flash("Data karyawan diperbarui."),
        _ => flash("Data karyawan gagal diperbarui."),
    }
    redirect("/admin/employees")
}

pub async fn reset_device(request: Request) -> Response {
    if let Err(r) = require_admin(&request) {
        return r;
    }
    let c = db::conn();
    if let Some(id) = path_id(&request, 2) {
        let _ = c.execute(
            "UPDATE users SET device_id=NULL,device_bound_at=NULL,device_flagged=0,
             updated_at=datetime('now') WHERE id=?1", params![id]);
        db::notify(&c, id, "Ikatan perangkat direset",
            "Admin mereset ikatan perangkat akun kamu. Login dari HP baru untuk mengikat ulang.", "device");
        flash("Ikatan perangkat direset. Karyawan bisa mengikat HP baru.");
    }
    redirect("/admin/employees")
}

pub async fn reset_face(request: Request) -> Response {
    if let Err(r) = require_admin(&request) {
        return r;
    }
    let c = db::conn();
    if let Some(id) = path_id(&request, 2) {
        let _ = c.execute("DELETE FROM face_templates WHERE user_id=?1", params![id]);
        db::notify(&c, id, "Pendaftaran wajah direset",
            "Admin mereset wajah terdaftar kamu. Daftarkan ulang wajah sebelum absensi.", "face");
        flash("Wajah terdaftar dihapus. Karyawan wajib daftar ulang.");
    }
    redirect("/admin/employees")
}

// ---------- API admin JSON (Bearer admin) ----------

macro_rules! admin_api {
    ($request:expr) => {
        match admin_from_bearer($request) {
            Some(admin) => admin,
            None if auth($request).is_some() => return forbidden(),
            None => return unauthorized(),
        }
    };
}

pub async fn api_dashboard(request: Request) -> Response {
    let _admin = admin_api!(&request);
    let c = db::conn();
    resp(200, json!({"stats": dashboard_data(&c)}))
}

pub async fn api_employees(request: Request) -> Response {
    let _admin = admin_api!(&request);
    let c = db::conn();
    resp(200, json!({"employees": employees_data(&c)}))
}

pub async fn api_attendance(request: Request) -> Response {
    let _admin = admin_api!(&request);
    let (today, _, _) = clock::now_wib();
    let date = query_param(&request, "date")
        .filter(|d| clock::valid_date(d))
        .unwrap_or(today);
    let c = db::conn();
    resp(200, json!({"date": date, "attendance": attendance_data(&c, &date)}))
}

pub async fn api_approvals(request: Request) -> Response {
    let _admin = admin_api!(&request);
    let c = db::conn();
    let (leaves, overtimes) = approvals_data(&c);
    resp(200, json!({"leaves": leaves, "overtimes": overtimes}))
}

fn api_review(request: &Request, table: &str, approve: bool) -> Response {
    let admin = admin_api!(request);
    let Some(id) = path_id(request, 3) else {
        return err_code(404, "not_found", "Pengajuan tidak ditemukan.");
    };
    let body = body_json(request);
    let note = body["note"].as_str().unwrap_or_default().trim();
    let c = db::conn();
    match review(&c, table, id, approve, admin["id"].as_i64().unwrap_or_default(), note) {
        Ok(v) => resp(200, json!({
            "message": format!("Pengajuan {}.", v["status"].as_str().unwrap_or_default()),
            "id": id, "status": v["status"],
            "leave": if table == "leave_requests" { leave_json(&c, id) } else { Value::Null },
            "overtime": if table == "overtimes" { overtime_json(&c, id) } else { Value::Null },
        })),
        Err(r) => r,
    }
}

pub async fn api_approve_leave(request: Request) -> Response {
    api_review(&request, "leave_requests", true)
}
pub async fn api_reject_leave(request: Request) -> Response {
    api_review(&request, "leave_requests", false)
}
pub async fn api_approve_overtime(request: Request) -> Response {
    api_review(&request, "overtimes", true)
}
pub async fn api_reject_overtime(request: Request) -> Response {
    api_review(&request, "overtimes", false)
}

pub async fn api_create_office(request: Request) -> Response {
    let _admin = admin_api!(&request);
    let c = db::conn();
    match save_office(&c, None, &body_json(&request)) {
        Ok(office) => resp(201, json!({"message":"Kantor ditambahkan.","office":office})),
        Err(r) => r,
    }
}

pub async fn api_update_office(request: Request) -> Response {
    let _admin = admin_api!(&request);
    let c = db::conn();
    match save_office(&c, path_id(&request, 3), &body_json(&request)) {
        Ok(office) => resp(200, json!({"message":"Kantor diperbarui.","office":office})),
        Err(r) => r,
    }
}

pub async fn api_create_shift(request: Request) -> Response {
    let _admin = admin_api!(&request);
    let c = db::conn();
    match save_shift(&c, None, &body_json(&request)) {
        Ok(shift) => resp(201, json!({"message":"Shift ditambahkan.","shift":shift})),
        Err(r) => r,
    }
}

pub async fn api_update_shift(request: Request) -> Response {
    let _admin = admin_api!(&request);
    let c = db::conn();
    match save_shift(&c, path_id(&request, 3), &body_json(&request)) {
        Ok(shift) => resp(200, json!({"message":"Shift diperbarui.","shift":shift})),
        Err(r) => r,
    }
}

pub async fn api_update_employee(request: Request) -> Response {
    let _admin = admin_api!(&request);
    let c = db::conn();
    match path_id(&request, 3).map(|id| update_employee(&c, id, &body_json(&request))) {
        Some(Ok(user)) => resp(200, json!({"message":"Data karyawan diperbarui.","user":user})),
        Some(Err(r)) => r,
        None => err_code(404, "not_found", "Karyawan tidak ditemukan."),
    }
}

pub async fn api_reset_device(request: Request) -> Response {
    let _admin = admin_api!(&request);
    let c = db::conn();
    let Some(id) = path_id(&request, 3) else {
        return err_code(404, "not_found", "Karyawan tidak ditemukan.");
    };
    let _ = c.execute(
        "UPDATE users SET device_id=NULL,device_bound_at=NULL,device_flagged=0,
         updated_at=datetime('now') WHERE id=?1", params![id]);
    resp(200, json!({"message":"Ikatan perangkat direset.","user":user_json(&c, id)}))
}

pub async fn api_reset_face(request: Request) -> Response {
    let _admin = admin_api!(&request);
    let c = db::conn();
    let Some(id) = path_id(&request, 3) else {
        return err_code(404, "not_found", "Karyawan tidak ditemukan.");
    };
    let _ = c.execute("DELETE FROM face_templates WHERE user_id=?1", params![id]);
    resp(200, json!({"message":"Wajah terdaftar dihapus.","user":user_json(&c, id)}))
}

pub async fn api_report(request: Request) -> Response {
    let _admin = admin_api!(&request);
    let month = month_param(&request);
    let c = db::conn();
    resp(200, report_data(&c, &month))
}
