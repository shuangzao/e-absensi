//! Aksi Inertia panel admin (POST lalu redirect + flash).

use laravel::prelude::*;

use super::common::*;
use crate::repositories::{Delete, Select, Update, now};
use crate::http::handlers::body_json;
use crate::http::{holidays, settings};
use crate::services::db;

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
        let used = Select::table("users").where_eq("office_id", id).count(&c)
            + Select::table("attendances").where_eq("office_id", id).count(&c);
        if used > 0 {
            flash("Kantor masih dipakai karyawan/absensi, tidak bisa dihapus.");
        } else {
            let _ = Delete::from("offices").where_eq("id", id).execute(&c);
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
        let used = Select::table("users").where_eq("shift_id", id).count(&c);
        if used > 0 {
            flash("Shift masih dipakai karyawan, tidak bisa dihapus.");
        } else {
            let _ = Delete::from("shifts").where_eq("id", id).execute(&c);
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
        let _ = Update::table("users")
            .set("device_id", Option::<String>::None)
            .set("device_bound_at", Option::<String>::None)
            .set("device_flagged", 0)
            .set_expr("updated_at", now())
            .where_eq("id", id)
            .execute(&c);
        db::notify(&c, id, "Ikatan perangkat direset",
            "Admin mereset ikatan perangkat akun kamu. Login dari HP baru untuk mengikat ulang.", "system");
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
        reset_face_data(&c, id);
        flash("Wajah, PIN, dan pengajuan ganti wajah pending dihapus. Karyawan wajib daftar ulang.");
    }
    redirect("/admin/employees")
}


pub async fn create_holiday(request: Request) -> Response {
    let admin = match require_admin(&request) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let c = db::conn();
    match holidays::save_holiday(&c, None, &body_json(&request),
                                 admin["id"].as_i64().unwrap_or_default()) {
        Ok(_) => flash("Hari libur ditambahkan."),
        Err(_) => flash("Hari libur gagal disimpan. Tanggal mungkin sudah tercatat."),
    }
    redirect("/admin/holidays")
}

pub async fn update_holiday(request: Request) -> Response {
    let admin = match require_admin(&request) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let c = db::conn();
    match holidays::save_holiday(&c, path_id(&request, 2), &body_json(&request),
                                 admin["id"].as_i64().unwrap_or_default()) {
        Ok(_) => flash("Hari libur diperbarui."),
        Err(_) => flash("Hari libur gagal diperbarui."),
    }
    redirect("/admin/holidays")
}

pub async fn delete_holiday(request: Request) -> Response {
    if let Err(r) = require_admin(&request) {
        return r;
    }
    let c = db::conn();
    if let Some(id) = path_id(&request, 2) {
        let _ = Delete::from("holidays").where_eq("id", id).execute(&c);
        flash("Hari libur dihapus.");
    }
    redirect("/admin/holidays")
}


pub async fn update_settings(request: Request) -> Response {
    if let Err(r) = require_admin(&request) {
        return r;
    }
    let c = db::conn();
    match settings::save_settings(&c, &body_json(&request)) {
        Ok(_) => flash("Pengaturan tarif lembur diperbarui."),
        Err(_) => flash("Pengaturan gagal disimpan. Periksa pembagi dan pengali."),
    }
    redirect("/admin/settings")
}

pub async fn approve_shift_swap(request: Request) -> Response {
    review_action(&request, "shift_swaps", true)
}
pub async fn reject_shift_swap(request: Request) -> Response {
    review_action(&request, "shift_swaps", false)
}
pub async fn approve_face_change(request: Request) -> Response {
    review_action(&request, "face_change_requests", true)
}
pub async fn reject_face_change(request: Request) -> Response {
    review_action(&request, "face_change_requests", false)
}


pub async fn approve_attendance(request: Request) -> Response {
    review_action(&request, "attendances", true)
}
pub async fn reject_attendance(request: Request) -> Response {
    review_action(&request, "attendances", false)
}

fn registration_action(request: &Request, approve: bool) -> Response {
    let admin = match require_admin(request) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let Some(id) = path_id(request, 2) else {
        return redirect("/admin/employees");
    };
    let body = body_json(request);
    let note = body["note"].as_str().unwrap_or_default().trim();
    let c = db::conn();
    match review_registration(
        &c, id, approve, admin["id"].as_i64().unwrap_or_default(), note,
    ) {
        Ok(v) if v["status"].as_str() == Some("approved") =>
            flash("Pendaftaran diterima. Notifikasi lanjut sudah dikirim ke karyawan."),
        Ok(_) => flash("Pendaftaran ditolak. Notifikasi sudah dikirim ke pendaftar."),
        Err(_) => flash("Pendaftaran gagal diputuskan (mungkin sudah diputuskan)."),
    }
    redirect("/admin/employees")
}

pub async fn approve_registration(request: Request) -> Response {
    registration_action(&request, true)
}
pub async fn reject_registration(request: Request) -> Response {
    registration_action(&request, false)
}
