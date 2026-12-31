//! Panel admin: halaman Inertia React di `/admin` + API admin JSON
//! di `/api/admin/*` (approval izin/lembur, karyawan, kantor, shift,
//! laporan). Login admin memakai akun role `admin` dari env
//! ADMIN_USERNAME/ADMIN_PASSWORD; sesi web = token acak di cookie
//! HttpOnly (hash-nya saja yang disimpan, sama seperti token API).

use laravel::inertia;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::repositories::{Delete, Insert, Select, Update, now, query};
use crate::http::handlers::{
    attendances_json, auth, err_code, leaves_json, month_range, office_json, offices_json,
    overtimes_json, resp, shift_json, shifts_json, user_json, users_json,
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
    // Satu query JOIN (kantor/shift/atasan/status wajah ikut).
    json!(users_json(c, "role"))
}

pub(crate) fn attendance_data(c: &rusqlite::Connection, date: &str) -> Value {
    json!(attendances_json(
        c,
        "WHERE a.date=?1 ORDER BY a.check_in_at ASC",
        &[&date],
    ))
}

/// Approval admin: semua status (pending didahulukan), satu query
/// per jenis. Urutan tuple: absensi, izin, lembur, tukar, wajah.
pub(crate) fn approvals_data(c: &rusqlite::Connection) -> (Value, Value, Value, Value, Value) {
    let attendances = attendances_json(
        c,
        "ORDER BY (a.approval_status='pending') DESC, a.id DESC LIMIT 100",
        &[],
    );
    let leaves = leaves_json(
        c,
        "ORDER BY (l.status='pending') DESC, l.id DESC LIMIT 100",
        &[],
    );
    let overtimes = overtimes_json(
        c,
        "ORDER BY (o.status='pending') DESC, o.id DESC LIMIT 100",
        &[],
    );
    let shift_swaps = crate::application::shift_swaps::shift_swaps_json(
        c,
        "ORDER BY (w.status='pending_approval') DESC, w.id DESC LIMIT 100",
        &[],
    );
    let face_changes = approvals_app::face_changes_json(
        c,
        "ORDER BY (f.status='pending') DESC, f.id DESC LIMIT 100",
        &[],
    );
    let tag = |items: Vec<Value>, kind: &str| -> Value {
        json!(items.into_iter().map(|mut item| {
            item["kind"] = json!(kind);
            item
        }).collect::<Vec<_>>())
    };
    (
        tag(attendances, "attendance"),
        tag(leaves, "leave"),
        tag(overtimes, "overtime"),
        tag(shift_swaps, "shift-swap"),
        tag(face_changes, "face-change"),
    )
}

pub(crate) fn offices_data(c: &rusqlite::Connection) -> Value {
    json!(offices_json(c))
}

pub(crate) fn shifts_data(c: &rusqlite::Connection) -> Value {
    json!(shifts_json(c))
}

pub(crate) fn dashboard_data(c: &rusqlite::Connection) -> Value {
    let (today, _, _) = clock::now_wib();
    let month = clock::month_wib();
    let (month_start, month_end) = month_range(&month);
    // Kompleks: 14 subquery agregat dalam satu query gabungan.
    // Satu query gabungan untuk semua statistik. Hadir hari ini
    // menghitung pending juga (orangnya ada, belum final) tetapi
    // tidak yang ditolak; hadir bulan ini hanya yang final.
    let stats = query::complex_first(
        c,
            "SELECT
               (SELECT COUNT(*) FROM users),
               (SELECT COUNT(*) FROM attendances WHERE date=?1
                  AND check_in_at IS NOT NULL AND approval_status<>'rejected'),
               (SELECT COUNT(*) FROM attendances WHERE date=?1 AND status='telat'
                  AND approval_status<>'rejected'),
               (SELECT COUNT(*) FROM attendances WHERE date=?1
                  AND break_start_at IS NOT NULL AND break_end_at IS NULL
                  AND approval_status<>'rejected'),
               (SELECT COUNT(*) FROM attendances WHERE date=?1
                  AND check_out_at IS NOT NULL AND approval_status<>'rejected'),
               (SELECT COUNT(*) FROM leave_requests WHERE status='pending'),
               (SELECT COUNT(*) FROM overtimes WHERE status='pending'),
               (SELECT COUNT(*) FROM shift_swaps WHERE status='pending_approval'),
               (SELECT COUNT(*) FROM face_change_requests WHERE status='pending'),
               (SELECT COUNT(*) FROM face_templates),
               (SELECT COUNT(*) FROM users WHERE device_flagged=1),
               (SELECT COUNT(*) FROM attendances WHERE date>=?2 AND date<?3
                  AND check_in_at IS NOT NULL AND approval_status='approved'),
               (SELECT COUNT(*) FROM attendances WHERE approval_status='pending'),
               (SELECT COUNT(*) FROM attendances WHERE date=?1
                  AND approval_status='pending')",
            &[&today, &month_start, &month_end],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?,
                    r.get::<_, i64>(3)?, r.get::<_, i64>(4)?, r.get::<_, i64>(5)?,
                    r.get::<_, i64>(6)?, r.get::<_, i64>(7)?, r.get::<_, i64>(8)?,
                    r.get::<_, i64>(9)?, r.get::<_, i64>(10)?, r.get::<_, i64>(11)?,
                    r.get::<_, i64>(12)?, r.get::<_, i64>(13)?,
                ))
            },
        )
        .unwrap_or((0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0));
    json!({
        "date": today,
        "month": month,
        "total_employees": stats.0,
        "total_users": stats.0,
        "present_today": stats.1,
        "late_today": stats.2,
        "on_break_now": stats.3,
        "checked_out_today": stats.4,
        "pending_leave": stats.5,
        "pending_overtime": stats.6,
        "pending_shift_swap": stats.7,
        "pending_face_change": stats.8,
        "face_enrolled": stats.9,
        "device_flagged": stats.10,
        "present_month": stats.11,
        "pending_attendance": stats.12,
        "pending_attendance_today": stats.13,
        "pending_registrations": Select::table("users")
            .where_eq("account_status", "pending").count(c),
    })
}

pub(crate) fn report_data(c: &rusqlite::Connection, month: &str) -> Value {
    // Semua pengguna termasuk admin/atasan, dengan kolom rekap otomatis.
    reports::admin_recap_data(c, month)
}

// ---------- Aksi inti (dipakai halaman Inertia & API) ----------

pub(crate) fn kind_of_table(table: &str) -> ApprovalKind {
    match table {
        "attendances" => ApprovalKind::Attendance,
        "overtimes" => ApprovalKind::Overtime,
        "shift_swaps" => ApprovalKind::ShiftSwap,
        "face_change_requests" => ApprovalKind::FaceChange,
        _ => ApprovalKind::Leave,
    }
}

/// Putuskan pendaftaran akun. Hanya akun pending yang bisa
/// diputuskan; diterima -> nomor pegawai + notifikasi klik-lanjut,
/// ditolak -> semua token sesi dicabut + notifikasi penolakan.
pub(crate) fn review_registration(
    c: &rusqlite::Connection,
    id: i64,
    approve: bool,
    admin_id: i64,
    note: &str,
) -> Result<Value, Response> {
    let status = if approve { "approved" } else { "rejected" };
    let updated = Update::table("users")
        .set("account_status", status)
        .set("registration_reviewed_by", admin_id)
        .set_expr("registration_reviewed_at", now())
        .set("registration_review_note", note)
        .set_expr("updated_at", now())
        .where_eq("id", id)
        .where_eq("account_status", "pending")
        .execute(c)
        .unwrap_or(0);
    if updated == 0 {
        return Err(err_code(
            409,
            "registration_already_reviewed",
            "Pendaftaran tidak ditemukan atau sudah diputuskan.",
        ));
    }
    if approve {
        db::ensure_employee_number(c, id);
        db::notify(
            c,
            id,
            "Pendaftaran diterima",
            "Akun kamu sudah diterima admin perusahaan. Klik notifikasi ini untuk masuk, daftar wajah, lengkapi profil, lalu absen.",
            "registration_approved",
        );
    } else {
        let _ = Delete::from("tokens").where_eq("user_id", id).execute(c);
        let body = if note.trim().is_empty() {
            "Pendaftaran kamu ditolak admin perusahaan. Hubungi admin bila ini keliru.".to_string()
        } else {
            format!("Pendaftaran kamu ditolak admin perusahaan. Alasan: {}", note.trim())
        };
        db::notify(c, id, "Pendaftaran ditolak", &body, "registration_rejected");
    }
    Ok(json!({"id": id, "status": status, "account_status": status,
              "user": user_json(c, id)}))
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
        Some(id) => Update::table("offices")
            .set("name", name)
            .set("address", address)
            .set("latitude", lat)
            .set("longitude", lng)
            .set("radius_m", radius)
            .set_expr("updated_at", now())
            .where_eq("id", id)
            .execute(c),
        None => Insert::into("offices")
            .value("name", name)
            .value("address", address)
            .value("latitude", lat)
            .value("longitude", lng)
            .value("radius_m", radius)
            .expr("created_at", now())
            .expr("updated_at", now())
            .execute(c),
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
        Some(id) => Update::table("shifts")
            .set("name", name)
            .set("start_time", start)
            .set("end_time", end)
            .set("late_tolerance_minutes", tolerance)
            .set("break_start_time", break_start)
            .set("break_end_time", break_end)
            .set("break_duration_minutes", break_duration)
            .set_expr("updated_at", now())
            .where_eq("id", id)
            .execute(c),
        None => Insert::into("shifts")
            .value("name", name)
            .value("start_time", start)
            .value("end_time", end)
            .value("late_tolerance_minutes", tolerance)
            .value("break_start_time", break_start)
            .value("break_end_time", break_end)
            .value("break_duration_minutes", break_duration)
            .expr("created_at", now())
            .expr("updated_at", now())
            .execute(c),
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
    // Divisi/kontak: kunci hadir = ubah (termasuk dikosongkan).
    let text_field = |key: &str, max_len: usize| -> Option<String> {
        if body.get(key).is_some() {
            Some(body[key].as_str().map(str::trim)
                .filter(|v| v.len() <= max_len).unwrap_or_default().to_string())
        } else {
            current[key].as_str().map(str::to_string)
        }
    };
    let division = text_field("division", 100).unwrap_or_default();
    let phone = text_field("phone", 32).unwrap_or_default();
    let address = text_field("address", 500).unwrap_or_default();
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
                let exists = Select::table("users")
                    .where_eq("id", supervisor_id)
                    .exists(c);
                if !exists {
                    return Err(err_code(422, "validation", "Atasan tidak ditemukan."));
                }
                // Siklus rantai atasan dicek satu query rekursif.
                // Kompleks: CTE rekursif tidak didukung builder.
                let cycle: bool = query::complex_first(
                    c,
                    "WITH RECURSIVE chain(id, supervisor_id, depth) AS (
                       SELECT id, supervisor_id, 0 FROM users WHERE id=?1
                       UNION ALL
                       SELECT u.id, u.supervisor_id, chain.depth + 1
                       FROM users u JOIN chain ON u.id = chain.supervisor_id
                       WHERE chain.depth < 100
                     )
                     SELECT COUNT(*) FROM chain WHERE id=?2",
                    &[&supervisor_id, &id],
                    |r| r.get::<_, i64>(0),
                ).map(|n| n > 0).unwrap_or(false);
                if cycle {
                    return Err(err_code(422, "validation",
                        "Atasan itu membentuk siklus rantai atasan."));
                }
                Some(supervisor_id)
            }
            None => None,
        }
    } else {
        current["supervisor_id"].as_i64()
    };
    let _ = Update::table("users")
        .set("name", name)
        .set("position", position)
        .set("role", role)
        .set("office_id", office_id)
        .set("shift_id", shift_id)
        .set("base_salary", base_salary)
        .set("supervisor_id", supervisor_id)
        .set("division", division.as_str())
        .set("phone", phone.as_str())
        .set("address", address.as_str())
        .set_expr("updated_at", now())
        .where_eq("id", id)
        .execute(c);
    Ok(user_json(c, id))
}

/// Reset wajah admin: hapus template + PIN + pengajuan ganti wajah
/// pending, sehingga enroll berikutnya adalah enroll pertama lagi.
pub(crate) fn reset_face_data(c: &rusqlite::Connection, id: i64) {
    let _ = Delete::from("face_templates").where_eq("user_id", id).execute(c);
    let _ = Delete::from("face_change_requests")
        .where_eq("user_id", id)
        .where_eq("status", "pending")
        .execute(c);
    db::notify(c, id, "Pendaftaran wajah direset",
        "Admin mereset wajah terdaftar dan PIN wajah kamu. Daftarkan ulang wajah (buat PIN baru) sebelum absensi.", "face");
}

