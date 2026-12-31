//! Profil pengguna: ubah nama/telepon/alamat sendiri, unggah
//! avatar, dan penyajian berkas unggahan publik (`/files/...`).
//!
//! Field kepegawaian (role, position, supervisor_id,
//! employee_number, division, gaji, kantor, shift) hanya boleh
//! diubah admin; mengirimnya ke PATCH /api/me ditolak 422 agar
//! tidak ada perubahan diam-diam yang membingungkan klien.

use laravel::prelude::*;
use serde_json::{Value, json};

use super::common::*;
use crate::repositories::{Select, Update, col, now};
use crate::services::{db, files};

const EDITABLE: [&str; 3] = ["name", "phone", "address"];

pub async fn update_me(request: Request) -> Response {
    let Some(user) = auth(&request) else { return unauthorized() };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let body = body_json(&request);
    let Some(object) = body.as_object() else {
        return err_code(422, "validation", "Kirim JSON berisi name, phone, dan/atau address.");
    };
    if object.is_empty() {
        return err_code(422, "validation", "Tidak ada field yang diubah. Kirim name, phone, dan/atau address.");
    }
    for key in object.keys() {
        if !EDITABLE.contains(&key.as_str()) {
            return resp(422, json!({
                "message": format!("Field '{key}' tidak boleh diubah sendiri. Yang boleh diubah: name, phone, address."),
                "code": "field_not_editable", "reason": "field_not_editable",
                "field": key, "editable_fields": EDITABLE
            }));
        }
    }
    // Nilai harus string (null = kosongkan, khusus phone/address).
    let mut name: Option<String> = None;
    let mut phone: Option<String> = None;
    let mut address: Option<String> = None;
    for (key, target, max_len) in [
        ("name", &mut name, 100usize),
        ("phone", &mut phone, 32usize),
        ("address", &mut address, 500usize),
    ] {
        if let Some(value) = object.get(key) {
            let text = match value {
                Value::String(v) => v.trim().to_string(),
                Value::Null if key != "name" => String::new(),
                _ => {
                    return err_code(422, "validation",
                        &format!("Field '{key}' harus berupa teks."));
                }
            };
            if text.chars().count() > max_len {
                return err_code(422, "validation",
                    &format!("Field '{key}' maksimal {max_len} karakter."));
            }
            *target = Some(text);
        }
    }
    if let Some(name) = &name {
        if name.is_empty() {
            return err_code(422, "validation", "Nama tidak boleh kosong.");
        }
    }
    if let Some(phone) = &phone {
        let valid = phone.is_empty()
            || (phone.len() >= 6
                && phone
                    .chars()
                    .all(|ch| ch.is_ascii_digit() || matches!(ch, '+' | '-' | ' ' | '(' | ')')));
        if !valid {
            return err_code(422, "validation", "Nomor telepon tidak valid.");
        }
    }
    let c = db::conn();
    let current = user_json(&c, user_id);
    if current.is_null() {
        return unauthorized();
    }
    let _ = Update::table("users")
        .set(
            "name",
            name.unwrap_or_else(|| current["name"].as_str().unwrap_or_default().to_string()),
        )
        .set(
            "phone",
            phone.unwrap_or_else(|| current["phone"].as_str().unwrap_or_default().to_string()),
        )
        .set(
            "address",
            address
                .unwrap_or_else(|| current["address"].as_str().unwrap_or_default().to_string()),
        )
        .set_expr("updated_at", now())
        .where_eq("id", user_id)
        .execute(&c);
    resp(200, json!({"message": "Profil diperbarui.", "user": user_json(&c, user_id)}))
}

/// POST /api/me/avatar {image_base64, mime}: JPEG/PNG/WebP maks
/// 2 MB, magic bytes harus cocok dengan mime yang diklaim.
pub async fn upload_avatar(request: Request) -> Response {
    let Some(user) = auth(&request) else { return unauthorized() };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let body = body_json(&request);
    let Some(image_base64) = body["image_base64"].as_str().filter(|v| !v.trim().is_empty()) else {
        return err_code(422, "validation", "Field image_base64 wajib dikirim.");
    };
    let mime = body["mime"].as_str();
    let decoded = match files::decode_upload(
        image_base64,
        mime,
        files::MAX_AVATAR_BYTES,
        &["jpg", "png", "webp"],
    ) {
        Ok(v) => v,
        Err(message) => return err_code(422, "avatar_invalid", &message),
    };
    let Some(filename) = files::save_upload(
        "avatars",
        &format!("user-{user_id}"),
        &decoded.bytes,
        decoded.ext,
    ) else {
        return err_code(500, "server_error", "Avatar gagal disimpan di server.");
    };
    let c = db::conn();
    let old: Option<String> = Select::table("users")
        .columns(vec![col("avatar_path")])
        .where_eq("id", user_id)
        .first(&c, |r| r.get(0))
        .ok()
        .flatten();
    let _ = Update::table("users")
        .set("avatar_path", filename.as_str())
        .set_expr("updated_at", now())
        .where_eq("id", user_id)
        .execute(&c);
    if let Some(old) = old.filter(|v| *v != filename) {
        files::delete_upload("avatars", &old);
    }
    let user = user_json(&c, user_id);
    resp(200, json!({
        "message": "Avatar diperbarui.",
        "avatar_url": user["avatar_url"].clone(),
        "user": user
    }))
}

/// GET /files/{kind}/{filename}: berkas unggahan publik (avatar,
/// lampiran, surat libur). Nama berkas acak; path traversal dan
/// jenis di luar daftar putih ditolak.
pub async fn serve_file(request: Request) -> Response {
    let segments: Vec<&str> = request.path().split('/').filter(|v| !v.is_empty()).collect();
    let (Some(kind), Some(filename)) = (segments.get(1).copied(), segments.get(2).copied()) else {
        return err_code(404, "not_found", "Berkas tidak ditemukan.");
    };
    if segments.len() != 3 {
        return err_code(404, "not_found", "Berkas tidak ditemukan.");
    }
    let Some(bytes) = files::read_upload(kind, filename) else {
        return err_code(404, "not_found", "Berkas tidak ditemukan.");
    };
    let ext = filename.rsplit('.').next().unwrap_or_default();
    Response::new(bytes)
        .with_header("content-type", files::mime_for_ext(ext))
        .with_header("cache-control", "public, max-age=86400")
        .with_header("x-content-type-options", "nosniff")
        .with_header("content-disposition", "inline")
}
