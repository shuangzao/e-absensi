//! Panel admin: halaman Inertia React di `/admin` + API admin JSON
//! di `/api/admin/*` (approval izin/lembur, karyawan, kantor, shift,
//! laporan). Login admin memakai akun role `admin` dari env
//! ADMIN_USERNAME/ADMIN_PASSWORD; sesi web = token acak di cookie
//! HttpOnly (hash-nya saja yang disimpan, sama seperti token API).

use laravel::inertia;
use laravel::prelude::*;
use serde_json::{json, Value};

use crate::application::approvals as approvals_app;
use crate::domain::approval::ApprovalKind;
use crate::http::handlers::{
    auth, err_code, month_range, office_json, offices_json, resp, shift_json, shifts_json,
    user_json_admin, users_json_admin,
};
use crate::http::reports;
use crate::repositories::{
    attendances, face, face_changes, leave_overtime, offices, shift_swaps, stats, users,
};
use crate::services::{clock, db};

pub const ADMIN_COOKIE: &str = "eabsensi_admin";

pub(crate) async fn admin_from_cookie(request: &Request) -> Option<Value> {
    let token = request.cookie(ADMIN_COOKIE)?;
    let user = users::user_by_token(token.trim()).await?;
    crate::domain::rbac::Role::parse(user["role"].as_str().unwrap_or_default())
        .is_admin_like()
        .then_some(user)
}

/// Admin untuk API JSON: Bearer token akun role admin.
pub(crate) async fn admin_from_bearer(request: &Request) -> Option<Value> {
    let user = auth(request).await?;
    crate::domain::rbac::Role::parse(user["role"].as_str().unwrap_or_default())
        .is_admin_like()
        .then_some(user)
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
pub(crate) async fn require_admin(request: &Request) -> Result<Value, Response> {
    admin_from_cookie(request)
        .await
        .ok_or_else(|| redirect("/admin/login"))
}

/// Pengguna panel: owner/HR penuh; manager/supervisor hanya
/// halaman HR lingkupnya (tugas/WFH/reimbursement/pengumuman).
pub(crate) async fn panel_from_cookie(request: &Request) -> Option<Value> {
    let token = request.cookie(ADMIN_COOKIE)?;
    let user = users::user_by_token(token.trim()).await?;
    crate::domain::rbac::Role::parse(user["role"].as_str().unwrap_or_default())
        .can_approve()
        .then_some(user)
}

pub(crate) fn panel_home(user: &Value) -> &'static str {
    if crate::domain::rbac::Role::parse(user["role"].as_str().unwrap_or_default()).is_admin_like() {
        "/admin"
    } else {
        "/admin/hr/tasks"
    }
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

pub(crate) async fn employees_data() -> Value {
    // Satu query JOIN (kantor/shift/atasan/status wajah ikut).
    json!(users_json_admin("role").await)
}

pub(crate) async fn attendance_data(date: &str) -> Value {
    json!(attendances::attendances_on_date(date).await)
}

/// Approval admin: semua status (pending didahulukan), satu query
/// per jenis. Urutan tuple: absensi, izin, lembur, tukar, wajah.
pub(crate) async fn approvals_data() -> (Value, Value, Value, Value, Value) {
    let mut attendances = attendances::attendances_pending_first().await;
    let mut leaves = leave_overtime::leaves_pending_first().await;
    let mut overtimes = leave_overtime::overtimes_pending_first().await;
    let mut shift_swaps = shift_swaps::shift_swaps_pending_first().await;
    let face_changes = face_changes::face_changes_pending_first().await;
    // Tahap workflow bertingkat tampil di dashboard approval.
    let viewer = json!({"id": 0, "role": "employee"});
    crate::application::workflow::enrich_items("attendance", &viewer, &mut attendances).await;
    crate::application::workflow::enrich_items("leave", &viewer, &mut leaves).await;
    crate::application::workflow::enrich_items("overtime", &viewer, &mut overtimes).await;
    crate::application::workflow::enrich_items("shift-swap", &viewer, &mut shift_swaps).await;
    let tag = |items: Vec<Value>, kind: &str| -> Value {
        json!(items
            .into_iter()
            .map(|mut item| {
                item["kind"] = json!(kind);
                item
            })
            .collect::<Vec<_>>())
    };
    (
        tag(attendances, "attendance"),
        tag(leaves, "leave"),
        tag(overtimes, "overtime"),
        tag(shift_swaps, "shift-swap"),
        tag(face_changes, "face-change"),
    )
}

pub(crate) async fn offices_data() -> Value {
    json!(offices_json().await)
}

pub(crate) async fn shifts_data() -> Value {
    json!(shifts_json().await)
}

pub(crate) async fn dashboard_data() -> Value {
    let (today, _, _) = clock::now_wib();
    let month = clock::month_wib();
    let (month_start, month_end) = month_range(&month);
    // Hitungan agregat builder/ORM bawaan. Hadir hari ini
    // menghitung pending juga (orangnya ada, belum final) tetapi
    // tidak yang ditolak; hadir bulan ini hanya yang final.
    let stats = stats::admin_stats(&today, &month_start, &month_end).await;
    json!({
        "date": today,
        "month": month,
        "total_employees": stats.total_users,
        "total_users": stats.total_users,
        "present_today": stats.present_today,
        "late_today": stats.late_today,
        "on_break_now": stats.on_break_now,
        "checked_out_today": stats.checked_out_today,
        "pending_leave": stats.pending_leave,
        "pending_overtime": stats.pending_overtime,
        "pending_shift_swap": stats.pending_shift_swap,
        "pending_face_change": stats.pending_face_change,
        "face_enrolled": stats.face_enrolled,
        "device_flagged": stats.device_flagged,
        "present_month": stats.present_month,
        "pending_attendance": stats.pending_attendance,
        "pending_attendance_today": stats.pending_attendance_today,
        "pending_registrations": users::pending_registrations_count().await,
    })
}

pub(crate) async fn report_data(month: &str) -> Value {
    // Semua pengguna termasuk admin/atasan, dengan kolom rekap otomatis.
    reports::admin_recap_data(month).await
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
pub(crate) async fn review_registration(
    id: i64,
    approve: bool,
    admin_id: i64,
    note: &str,
) -> Result<Value, Response> {
    if !users::decide_registration(id, approve, admin_id, note).await {
        return Err(err_code(
            409,
            "registration_already_reviewed",
            "Pendaftaran tidak ditemukan atau sudah diputuskan.",
        ));
    }
    let status = if approve { "approved" } else { "rejected" };
    if approve {
        db::notify(
            id,
            "Pendaftaran diterima",
            "Akun kamu sudah diterima admin perusahaan. Klik notifikasi ini untuk masuk, daftar wajah, lengkapi profil, lalu absen.",
            "registration_approved",
        ).await;
    } else {
        let body = if note.trim().is_empty() {
            "Pendaftaran kamu ditolak admin perusahaan. Hubungi admin bila ini keliru.".to_string()
        } else {
            format!(
                "Pendaftaran kamu ditolak admin perusahaan. Alasan: {}",
                note.trim()
            )
        };
        db::notify(id, "Pendaftaran ditolak", &body, "registration_rejected").await;
    }
    Ok(json!({"id": id, "status": status, "account_status": status,
              "user": user_json_admin(id).await}))
}

pub(crate) async fn review(
    table: &str,
    id: i64,
    approve: bool,
    admin_id: i64,
    note: &str,
) -> Result<Value, Response> {
    match approvals_app::review(admin_id, "admin", kind_of_table(table), id, approve, note).await {
        Ok(v) => Ok(json!({"id": id, "status": v["status"]})),
        Err((status, body)) => Err(resp(status, body)),
    }
}

pub(crate) async fn save_office(id: Option<i64>, body: &Value) -> Result<Value, Response> {
    let name = body["name"].as_str().unwrap_or_default().trim();
    let address = body["address"].as_str().unwrap_or_default().trim();
    let lat = body["latitude"].as_f64().or_else(|| body["lat"].as_f64());
    let lng = body["longitude"].as_f64().or_else(|| body["lng"].as_f64());
    let radius = body["radius_m"]
        .as_i64()
        .or_else(|| body["radius"].as_i64())
        .unwrap_or(200);
    let (Some(lat), Some(lng)) = (lat, lng) else {
        return Err(err_code(422, "validation", "Koordinat kantor wajib diisi."));
    };
    if name.is_empty()
        || name.chars().count() > 128
        || address.chars().count() > 500
        || !crate::services::geo::valid_coord(lat, lng)
        || !(10..=100_000).contains(&radius)
    {
        return Err(err_code(
            422,
            "validation",
            "Nama, koordinat, dan radius (10-100000 m) kantor harus valid.",
        ));
    }
    let result = offices::save_office(
        id,
        &offices::OfficeInput {
            name,
            address,
            latitude: lat,
            longitude: lng,
            radius_m: radius,
        },
    )
    .await;
    match result {
        offices::SaveResult::NotFound => Err(err_code(404, "not_found", "Kantor tidak ditemukan.")),
        offices::SaveResult::Saved(saved_id) => {
            crate::services::cache::forget_offices().await;
            Ok(office_json(saved_id).await)
        }
        offices::SaveResult::Conflict => {
            Err(err_code(409, "conflict", "Nama kantor sudah dipakai."))
        }
    }
}

pub(crate) async fn save_shift(id: Option<i64>, body: &Value) -> Result<Value, Response> {
    let name = body["name"].as_str().unwrap_or_default().trim();
    let start = body["start_time"].as_str().unwrap_or_default().trim();
    let end = body["end_time"].as_str().unwrap_or_default().trim();
    let tolerance = body["late_tolerance_minutes"].as_i64().unwrap_or(15);
    let break_start = body["break_start_time"].as_str().unwrap_or("12:00").trim();
    let break_end = body["break_end_time"].as_str().unwrap_or("13:00").trim();
    let break_duration = body["break_duration_minutes"].as_i64().unwrap_or(60);
    if name.is_empty()
        || name.chars().count() > 128
        || clock::parse_hhmm(start).is_none()
        || clock::parse_hhmm(end).is_none()
        || clock::parse_hhmm(break_start).is_none()
        || clock::parse_hhmm(break_end).is_none()
        || !(0..=240).contains(&tolerance)
        || !(0..=480).contains(&break_duration)
    {
        return Err(err_code(
            422,
            "validation",
            "Nama shift, jam kerja, dan jam istirahat (HH:MM) harus valid.",
        ));
    }
    let result = offices::save_shift(
        id,
        &offices::ShiftInput {
            name,
            start_time: start,
            end_time: end,
            late_tolerance_minutes: tolerance,
            break_start_time: break_start,
            break_end_time: break_end,
            break_duration_minutes: break_duration,
        },
    )
    .await;
    match result {
        offices::SaveResult::NotFound => Err(err_code(404, "not_found", "Shift tidak ditemukan.")),
        offices::SaveResult::Saved(saved_id) => {
            crate::services::cache::forget_shifts().await;
            Ok(shift_json(saved_id).await)
        }
        offices::SaveResult::Conflict => {
            Err(err_code(409, "conflict", "Nama shift sudah dipakai."))
        }
    }
}

/// Ubah karyawan oleh aktor admin-like. Perubahan role owner/HR
/// (naik maupun turun) HANYA owner; HR tidak bisa menaikkan diri
/// sendiri/sesama menjadi owner. Semua perubahan role diaudit.
pub(crate) async fn update_employee(
    actor: &Value,
    id: i64,
    body: &Value,
) -> Result<Value, Response> {
    let current = user_json_admin(id).await;
    if current.is_null() {
        return Err(err_code(404, "not_found", "Karyawan tidak ditemukan."));
    }
    let name = body["name"]
        .as_str()
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| current["name"].as_str().unwrap_or_default());
    let position = body["position"]
        .as_str()
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| current["position"].as_str().unwrap_or("Karyawan"));
    if body.get("role").is_some()
        && !body["role"]
            .as_str()
            .is_some_and(crate::domain::rbac::is_storable_role)
    {
        return Err(err_code(422, "validation", "Role karyawan tidak dikenal."));
    }
    let role = body["role"]
        .as_str()
        .filter(|v| crate::domain::rbac::is_storable_role(v))
        .unwrap_or_else(|| current["role"].as_str().unwrap_or("karyawan"));
    let actor_role = crate::domain::rbac::Role::parse(actor["role"].as_str().unwrap_or_default());
    let old_role = crate::domain::rbac::Role::parse(current["role"].as_str().unwrap_or_default());
    let new_role = crate::domain::rbac::Role::parse(role);
    if new_role != old_role {
        let touches_privileged = matches!(
            old_role,
            crate::domain::rbac::Role::Owner | crate::domain::rbac::Role::Hr
        ) || matches!(
            new_role,
            crate::domain::rbac::Role::Owner | crate::domain::rbac::Role::Hr
        );
        if touches_privileged && actor_role != crate::domain::rbac::Role::Owner {
            return Err(err_code(
                403,
                "role_escalation_forbidden",
                "Hanya owner yang boleh mengubah role owner/HR. HR tidak bisa menaikkan diri sendiri atau sesama menjadi owner.",
            ));
        }
        // Owner tidak menurunkan dirinya sendiri (mengunci panel).
        if actor["id"].as_i64() == Some(id)
            && old_role == crate::domain::rbac::Role::Owner
            && new_role != crate::domain::rbac::Role::Owner
        {
            return Err(err_code(
                422,
                "validation",
                "Owner tidak bisa menurunkan role dirinya sendiri.",
            ));
        }
    }
    if name.chars().count() > 128 || position.chars().count() > 128 {
        return Err(err_code(
            422,
            "validation",
            "Nama/jabatan karyawan maksimal 128 karakter.",
        ));
    }
    let office_id = body["office_id"]
        .as_i64()
        .or_else(|| current["office_id"].as_i64());
    let shift_id = body["shift_id"]
        .as_i64()
        .or_else(|| current["shift_id"].as_i64());
    if body.get("base_salary").is_some()
        && !body["base_salary"]
            .as_i64()
            .is_some_and(|v| (0..=1_000_000_000_000).contains(&v))
    {
        return Err(err_code(
            422,
            "validation",
            "Gaji pokok harus 0 sampai Rp1 triliun.",
        ));
    }
    let base_salary = body["base_salary"]
        .as_i64()
        .filter(|v| *v >= 0)
        .unwrap_or_else(|| current["base_salary"].as_i64().unwrap_or_default());
    // Divisi/kontak: kunci hadir = ubah (termasuk dikosongkan).
    let text_field = |key: &str, max_len: usize| -> Option<String> {
        if body.get(key).is_some() {
            Some(
                body[key]
                    .as_str()
                    .map(str::trim)
                    .filter(|v| v.len() <= max_len)
                    .unwrap_or_default()
                    .to_string(),
            )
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
                    return Err(err_code(
                        422,
                        "validation",
                        "Pengguna tidak bisa menjadi atasan dirinya sendiri.",
                    ));
                }
                if !users::user_exists(supervisor_id).await {
                    return Err(err_code(422, "validation", "Atasan tidak ditemukan."));
                }
                // Siklus rantai atasan: CTE rekursif di repository.
                let cycle = users::supervisor_chain_contains(supervisor_id, id).await;
                if cycle {
                    return Err(err_code(
                        422,
                        "validation",
                        "Atasan itu membentuk siklus rantai atasan.",
                    ));
                }
                Some(supervisor_id)
            }
            None => None,
        }
    } else {
        current["supervisor_id"].as_i64()
    };
    // Divisi terstruktur: division_id eksplisit menang; teks
    // division lama tetap diterima untuk klien lama.
    let division_id = if body.get("division_id").is_some() {
        match body["division_id"].as_i64() {
            Some(division_id) => {
                if !crate::repositories::v020::division_exists(division_id).await {
                    return Err(err_code(422, "validation", "Divisi tidak ditemukan."));
                }
                Some(division_id)
            }
            None => None,
        }
    } else {
        current["division_id"].as_i64()
    };
    let division = match division_id {
        Some(division_id) => crate::repositories::v020::division_json(division_id).await["name"]
            .as_str()
            .unwrap_or(&division)
            .to_string(),
        None => division,
    };
    users::update_employee(
        id,
        &users::EmployeeUpdate {
            name,
            position,
            role,
            office_id,
            shift_id,
            base_salary,
            supervisor_id,
            division: &division,
            division_id,
            phone: &phone,
            address: &address,
        },
    )
    .await;
    if new_role != old_role {
        crate::repositories::v020::audit(
            actor,
            "employee.role_change",
            "user",
            Some(id),
            new_role.as_str(),
            "",
            json!({
                "old_role": old_role.as_str(),
                "new_role": new_role.as_str(),
                "actor_id": actor["id"],
            }),
        )
        .await;
    }
    Ok(user_json_admin(id).await)
}

/// Reset wajah admin: hapus template + PIN + pengajuan ganti wajah
/// pending, sehingga enroll berikutnya adalah enroll pertama lagi.
pub(crate) async fn reset_face_data(id: i64) {
    face::reset_face_data(id).await;
    db::notify(id, "Pendaftaran wajah direset",
        "Admin mereset wajah terdaftar dan PIN wajah kamu. Daftarkan ulang wajah (buat PIN baru) sebelum absensi.", "face").await;
}
