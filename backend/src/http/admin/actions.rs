//! Aksi Inertia panel admin (POST lalu redirect + flash).

use laravel::prelude::*;

use super::common::*;
use crate::http::handlers::body_json;
use crate::http::{holidays, settings};
use crate::repositories::{holidays as holidays_repo, offices, users};
use crate::services::db;

// ---------- Aksi Inertia (POST lalu redirect) ----------

async fn review_action(request: &Request, table: &str, approve: bool) -> Response {
    let admin = match require_admin(request).await {
        Ok(v) => v,
        Err(r) => return r,
    };
    let Some(id) = path_id(request, 3) else {
        return redirect("/admin/approvals");
    };
    let body = body_json(request);
    let note = body["note"].as_str().unwrap_or_default().trim();
    match review(
        table,
        id,
        approve,
        admin["id"].as_i64().unwrap_or_default(),
        note,
    )
    .await
    {
        Ok(v) => flash(&format!(
            "Pengajuan {}.",
            v["status"].as_str().unwrap_or_default()
        )),
        Err(_) => flash("Pengajuan gagal diputuskan (mungkin sudah diputuskan)."),
    }
    redirect("/admin/approvals")
}

pub async fn approve_leave(request: Request) -> Response {
    review_action(&request, "leave_requests", true).await
}
pub async fn reject_leave(request: Request) -> Response {
    review_action(&request, "leave_requests", false).await
}
pub async fn approve_overtime(request: Request) -> Response {
    review_action(&request, "overtimes", true).await
}
pub async fn reject_overtime(request: Request) -> Response {
    review_action(&request, "overtimes", false).await
}

pub async fn create_office(request: Request) -> Response {
    if let Err(r) = require_admin(&request).await {
        return r;
    }
    match save_office(None, &body_json(&request)).await {
        Ok(_) => flash("Kantor ditambahkan."),
        Err(_) => flash("Kantor gagal disimpan. Periksa nama dan koordinat."),
    }
    redirect("/admin/offices")
}

pub async fn update_office(request: Request) -> Response {
    if let Err(r) = require_admin(&request).await {
        return r;
    }
    match save_office(path_id(&request, 2), &body_json(&request)).await {
        Ok(_) => flash("Kantor diperbarui."),
        Err(_) => flash("Kantor gagal diperbarui."),
    }
    redirect("/admin/offices")
}

pub async fn delete_office(request: Request) -> Response {
    if let Err(r) = require_admin(&request).await {
        return r;
    }
    if let Some(id) = path_id(&request, 2) {
        if offices::office_in_use(id).await {
            flash("Kantor masih dipakai karyawan/absensi, tidak bisa dihapus.");
        } else {
            offices::delete_office(id).await;
            crate::services::cache::forget_offices().await;
            flash("Kantor dihapus.");
        }
    }
    redirect("/admin/offices")
}

pub async fn create_shift(request: Request) -> Response {
    if let Err(r) = require_admin(&request).await {
        return r;
    }
    match save_shift(None, &body_json(&request)).await {
        Ok(_) => flash("Shift ditambahkan."),
        Err(_) => flash("Shift gagal disimpan. Periksa jam kerja dan istirahat."),
    }
    redirect("/admin/shifts")
}

pub async fn update_shift(request: Request) -> Response {
    if let Err(r) = require_admin(&request).await {
        return r;
    }
    match save_shift(path_id(&request, 2), &body_json(&request)).await {
        Ok(_) => flash("Shift diperbarui."),
        Err(_) => flash("Shift gagal diperbarui."),
    }
    redirect("/admin/shifts")
}

pub async fn delete_shift(request: Request) -> Response {
    if let Err(r) = require_admin(&request).await {
        return r;
    }
    if let Some(id) = path_id(&request, 2) {
        if offices::shift_in_use(id).await {
            flash("Shift masih dipakai karyawan, tidak bisa dihapus.");
        } else {
            offices::delete_shift(id).await;
            crate::services::cache::forget_shifts().await;
            flash("Shift dihapus.");
        }
    }
    redirect("/admin/shifts")
}

pub async fn update_employee_page(request: Request) -> Response {
    let admin = match require_admin(&request).await {
        Ok(v) => v,
        Err(r) => return r,
    };
    let updated = match path_id(&request, 2) {
        Some(id) => update_employee(&admin, id, &body_json(&request))
            .await
            .is_ok(),
        None => false,
    };
    if updated {
        flash("Data karyawan diperbarui.");
    } else {
        flash("Data karyawan gagal diperbarui.");
    }
    redirect("/admin/employees")
}

pub async fn reset_device(request: Request) -> Response {
    if let Err(r) = require_admin(&request).await {
        return r;
    }
    if let Some(id) = path_id(&request, 2) {
        users::reset_device(id).await;
        db::notify(
            id,
            "Ikatan perangkat direset",
            "Admin mereset ikatan perangkat akun kamu. Login dari HP baru untuk mengikat ulang.",
            "system",
        )
        .await;
        flash("Ikatan perangkat direset. Karyawan bisa mengikat HP baru.");
    }
    redirect("/admin/employees")
}

pub async fn reset_face(request: Request) -> Response {
    if let Err(r) = require_admin(&request).await {
        return r;
    }
    if let Some(id) = path_id(&request, 2) {
        reset_face_data(id).await;
        flash(
            "Wajah, PIN, dan pengajuan ganti wajah pending dihapus. Karyawan wajib daftar ulang.",
        );
    }
    redirect("/admin/employees")
}

pub async fn create_holiday(request: Request) -> Response {
    let admin = match require_admin(&request).await {
        Ok(v) => v,
        Err(r) => return r,
    };
    match holidays::save_holiday(
        None,
        &body_json(&request),
        admin["id"].as_i64().unwrap_or_default(),
    )
    .await
    {
        Ok(_) => flash("Hari libur ditambahkan."),
        Err(_) => flash("Hari libur gagal disimpan. Tanggal mungkin sudah tercatat."),
    }
    redirect("/admin/holidays")
}

pub async fn update_holiday(request: Request) -> Response {
    let admin = match require_admin(&request).await {
        Ok(v) => v,
        Err(r) => return r,
    };
    match holidays::save_holiday(
        path_id(&request, 2),
        &body_json(&request),
        admin["id"].as_i64().unwrap_or_default(),
    )
    .await
    {
        Ok(_) => flash("Hari libur diperbarui."),
        Err(_) => flash("Hari libur gagal diperbarui."),
    }
    redirect("/admin/holidays")
}

pub async fn delete_holiday(request: Request) -> Response {
    if let Err(r) = require_admin(&request).await {
        return r;
    }
    if let Some(id) = path_id(&request, 2) {
        let month = holidays::holiday_json(id).await["date"]
            .as_str()
            .and_then(crate::services::cache::month_of_date);
        let _ = holidays_repo::delete_holiday(id).await;
        if let Some(month) = month {
            crate::services::cache::forget_holiday_months(&[month]).await;
        }
        flash("Hari libur dihapus.");
    }
    redirect("/admin/holidays")
}

pub async fn update_settings(request: Request) -> Response {
    if let Err(r) = require_admin(&request).await {
        return r;
    }
    match settings::save_settings(&body_json(&request)).await {
        Ok(_) => flash("Pengaturan tarif lembur diperbarui."),
        Err(_) => flash("Pengaturan gagal disimpan. Periksa pembagi dan pengali."),
    }
    redirect("/admin/settings")
}

pub async fn approve_shift_swap(request: Request) -> Response {
    review_action(&request, "shift_swaps", true).await
}
pub async fn reject_shift_swap(request: Request) -> Response {
    review_action(&request, "shift_swaps", false).await
}
pub async fn approve_face_change(request: Request) -> Response {
    review_action(&request, "face_change_requests", true).await
}
pub async fn reject_face_change(request: Request) -> Response {
    review_action(&request, "face_change_requests", false).await
}

pub async fn approve_attendance(request: Request) -> Response {
    review_action(&request, "attendances", true).await
}
pub async fn reject_attendance(request: Request) -> Response {
    review_action(&request, "attendances", false).await
}

async fn registration_action(request: &Request, approve: bool) -> Response {
    let admin = match require_admin(request).await {
        Ok(v) => v,
        Err(r) => return r,
    };
    let Some(id) = path_id(request, 2) else {
        return redirect("/admin/employees");
    };
    let body = body_json(request);
    let note = body["note"].as_str().unwrap_or_default().trim();
    match review_registration(id, approve, admin["id"].as_i64().unwrap_or_default(), note).await {
        Ok(v) if v["status"].as_str() == Some("approved") => {
            flash("Pendaftaran diterima. Notifikasi lanjut sudah dikirim ke karyawan.")
        }
        Ok(_) => flash("Pendaftaran ditolak. Notifikasi sudah dikirim ke pendaftar."),
        Err(_) => flash("Pendaftaran gagal diputuskan (mungkin sudah diputuskan)."),
    }
    redirect("/admin/employees")
}

pub async fn approve_registration(request: Request) -> Response {
    registration_action(&request, true).await
}
pub async fn reject_registration(request: Request) -> Response {
    registration_action(&request, false).await
}
