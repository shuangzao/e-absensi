//! Panel admin: halaman Inertia React di `/admin` + API admin JSON
//! di `/api/admin/*` (approval izin/lembur, karyawan, kantor, shift,
//! laporan). Login admin memakai akun role `admin` dari env
//! ADMIN_USERNAME/ADMIN_PASSWORD; sesi web = token acak di cookie
//! HttpOnly (hash-nya saja yang disimpan, sama seperti token API).

use laravel::inertia;
use laravel::prelude::*;
use rusqlite::params;
use serde_json::{Value, json};

use crate::http::handlers::{
    attendance_json, auth, err_code, office_json, resp, shift_json, user_json,
};
use crate::application::approvals as approvals_app;
use crate::domain::approval::ApprovalKind;
use crate::http::reports;
use crate::services::{clock, db};

pub const ADMIN_COOKIE: &str = "eabsensi_admin";

pub(crate) fn admin_from_cookie(request: &Request) -> Option<Value> {
    let token = request.cookie(ADMIN_COOKIE)?;
    let user = db::user_by_token(token.trim())?;
    (user["role"].as_str() == Some("admin")).then_some(user)
}

/// Admin untuk API JSON: Bearer token akun role admin.
pub(crate) fn admin_from_bearer(request: &Request) -> Option<Value> {
    let user = auth(request)?;
    (user["role"].as_str() == Some("admin")).then_some(user)
}

pub(crate) fn forbidden() -> Response {
    err_code(403, "admin_only", "Hanya admin yang boleh mengakses ini.")
}

pub(crate) fn flash(message: &str) {
    let _ = inertia::flash("toast", message.to_string());
}

pub(crate) fn redirect(path: &str) -> Response {
    Redirect::to(path).into_response()
}

/// Halaman admin wajib login; belum login -> halaman login.
pub(crate) fn require_admin(request: &Request) -> Result<Value, Response> {
    admin_from_cookie(request).ok_or_else(|| redirect("/admin/login"))
}

pub(crate) fn path_id(request: &Request, segment: usize) -> Option<i64> {
    request
        .path()
        .split('/')
        .filter(|part| !part.is_empty())
        .nth(segment)
        .and_then(|part| part.parse::<i64>().ok())
}

// ---------- Data bersama halaman & API ----------

pub(crate) fn employees_data(c: &rusqlite::Connection) -> Value {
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

pub(crate) fn attendance_data(c: &rusqlite::Connection, date: &str) -> Value {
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

pub(crate) fn approvals_data(c: &rusqlite::Connection) -> (Value, Value, Value, Value) {
    let collect = |sql: &str, kind: ApprovalKind| -> Value {
        let ids: Vec<i64> = c
            .prepare(sql)
            .and_then(|mut stmt| {
                stmt.query_map([], |r| r.get(0))
                    .map(|rows| rows.filter_map(|r| r.ok()).collect())
            })
            .unwrap_or_default();
        json!(ids.iter().map(|id| approvals_app::item_json(c, kind, *id)).collect::<Vec<_>>())
    };
    (
        collect("SELECT id FROM leave_requests ORDER BY (status='pending') DESC, id DESC LIMIT 100",
                ApprovalKind::Leave),
        collect("SELECT id FROM overtimes ORDER BY (status='pending') DESC, id DESC LIMIT 100",
                ApprovalKind::Overtime),
        collect("SELECT id FROM shift_swaps ORDER BY (status='pending_approval') DESC, id DESC LIMIT 100",
                ApprovalKind::ShiftSwap),
        collect("SELECT id FROM face_change_requests ORDER BY (status='pending') DESC, id DESC LIMIT 100",
                ApprovalKind::FaceChange),
    )
}

pub(crate) fn offices_data(c: &rusqlite::Connection) -> Value {
    let ids: Vec<i64> = c
        .prepare("SELECT id FROM offices ORDER BY id")
        .and_then(|mut s| {
            s.query_map([], |r| r.get(0))
                .map(|rows| rows.filter_map(|r| r.ok()).collect())
        })
        .unwrap_or_default();
    json!(ids.iter().map(|id| office_json(c, *id)).collect::<Vec<_>>())
}

pub(crate) fn shifts_data(c: &rusqlite::Connection) -> Value {
    let ids: Vec<i64> = c
        .prepare("SELECT id FROM shifts ORDER BY id")
        .and_then(|mut s| {
            s.query_map([], |r| r.get(0))
                .map(|rows| rows.filter_map(|r| r.ok()).collect())
        })
        .unwrap_or_default();
    json!(ids.iter().map(|id| shift_json(c, *id)).collect::<Vec<_>>())
}

pub(crate) fn dashboard_data(c: &rusqlite::Connection) -> Value {
    let (today, _, _) = clock::now_wib();
    let month = clock::month_wib();
    let count = |sql: &str, p: &[&dyn rusqlite::ToSql]| -> i64 {
        c.query_row(sql, p, |r| r.get(0)).unwrap_or(0)
    };
    json!({
        "date": today,
        "month": month,
        "total_employees": count("SELECT COUNT(*) FROM users", &[]),
        "total_users": count("SELECT COUNT(*) FROM users", &[]),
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
        "pending_shift_swap": count(
            "SELECT COUNT(*) FROM shift_swaps WHERE status='pending_approval'", &[]),
        "pending_face_change": count(
            "SELECT COUNT(*) FROM face_change_requests WHERE status='pending'", &[]),
        "face_enrolled": count("SELECT COUNT(*) FROM face_templates", &[]),
        "device_flagged": count("SELECT COUNT(*) FROM users WHERE device_flagged=1", &[]),
        "present_month": count(
            "SELECT COUNT(*) FROM attendances WHERE substr(date,1,7)=?1 AND check_in_at IS NOT NULL",
            &[&month]),
    })
}

pub(crate) fn report_data(c: &rusqlite::Connection, month: &str) -> Value {
    // Semua pengguna termasuk admin/atasan, dengan kolom rekap otomatis.
    reports::admin_recap_data(c, month)
}

// ---------- Aksi inti (dipakai halaman Inertia & API) ----------

pub(crate) fn kind_of_table(table: &str) -> ApprovalKind {
    match table {
        "overtimes" => ApprovalKind::Overtime,
        "shift_swaps" => ApprovalKind::ShiftSwap,
        "face_change_requests" => ApprovalKind::FaceChange,
        _ => ApprovalKind::Leave,
    }
}

pub(crate) fn review(c: &rusqlite::Connection, table: &str, id: i64, approve: bool,
          admin_id: i64, note: &str) -> Result<Value, Response> {
    match approvals_app::review(c, admin_id, "admin", kind_of_table(table), id, approve, note) {
        Ok(v) => Ok(json!({"id": id, "status": v["status"]})),
        Err((status, body)) => Err(resp(status, body)),
    }
}

pub(crate) fn save_office(c: &rusqlite::Connection, id: Option<i64>, body: &Value) -> Result<Value, Response> {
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

pub(crate) fn save_shift(c: &rusqlite::Connection, id: Option<i64>, body: &Value) -> Result<Value, Response> {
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

pub(crate) fn update_employee(c: &rusqlite::Connection, id: i64, body: &Value) -> Result<Value, Response> {
    let current = user_json(c, id);
    if current.is_null() {
        return Err(err_code(404, "not_found", "Karyawan tidak ditemukan."));
    }
    let name = body["name"].as_str().map(str::trim).filter(|v| !v.is_empty())
        .unwrap_or_else(|| current["name"].as_str().unwrap_or_default());
    let position = body["position"].as_str().map(str::trim).filter(|v| !v.is_empty())
        .unwrap_or_else(|| current["position"].as_str().unwrap_or("Karyawan"));
    let role = body["role"].as_str()
        .filter(|v| ["admin", "atasan", "karyawan"].contains(v))
        .unwrap_or_else(|| current["role"].as_str().unwrap_or("karyawan"));
    let office_id = body["office_id"].as_i64().or_else(|| current["office_id"].as_i64());
    let shift_id = body["shift_id"].as_i64().or_else(|| current["shift_id"].as_i64());
    let base_salary = body["base_salary"].as_i64()
        .filter(|v| *v >= 0)
        .unwrap_or_else(|| current["base_salary"].as_i64().unwrap_or_default());
    // Atasan: kunci hadir = ubah (null/kosong = tanpa atasan), tidak
    // hadir = pertahankan. Atasan harus ada, bukan diri sendiri, dan
    // tidak membentuk siklus rantai atasan.
    let supervisor_id = if body.get("supervisor_id").is_some() {
        match body["supervisor_id"].as_i64() {
            Some(supervisor_id) => {
                if supervisor_id == id {
                    return Err(err_code(422, "validation",
                        "Pengguna tidak bisa menjadi atasan dirinya sendiri."));
                }
                let exists: bool = c.query_row(
                    "SELECT COUNT(*) FROM users WHERE id=?1", params![supervisor_id],
                    |r| r.get::<_, i64>(0)).map(|n| n > 0).unwrap_or(false);
                if !exists {
                    return Err(err_code(422, "validation", "Atasan tidak ditemukan."));
                }
                let mut cursor = Some(supervisor_id);
                for _ in 0..100 {
                    match cursor {
                        Some(current_id) if current_id == id => {
                            return Err(err_code(422, "validation",
                                "Atasan itu membentuk siklus rantai atasan."));
                        }
                        Some(current_id) => {
                            cursor = c.query_row(
                                "SELECT supervisor_id FROM users WHERE id=?1",
                                params![current_id], |r| r.get::<_, Option<i64>>(0))
                                .ok().flatten();
                        }
                        None => break,
                    }
                }
                Some(supervisor_id)
            }
            None => None,
        }
    } else {
        current["supervisor_id"].as_i64()
    };
    let _ = c.execute(
        "UPDATE users SET name=?1,position=?2,role=?3,office_id=?4,shift_id=?5,
         base_salary=?6,supervisor_id=?7,updated_at=datetime('now') WHERE id=?8",
        params![name, position, role, office_id, shift_id, base_salary, supervisor_id, id]);
    Ok(user_json(c, id))
}

/// Reset wajah admin: hapus template + PIN + pengajuan ganti wajah
/// pending, sehingga enroll berikutnya adalah enroll pertama lagi.
pub(crate) fn reset_face_data(c: &rusqlite::Connection, id: i64) {
    let _ = c.execute("DELETE FROM face_templates WHERE user_id=?1", params![id]);
    let _ = c.execute(
        "DELETE FROM face_change_requests WHERE user_id=?1 AND status='pending'", params![id]);
    db::notify(c, id, "Pendaftaran wajah direset",
        "Admin mereset wajah terdaftar dan PIN wajah kamu. Daftarkan ulang wajah (buat PIN baru) sebelum absensi.", "face");
}

