//! Handler v0.2.3: `GET /api/hr/options` (pemilih tanpa ketik
//! ID manual, lingkup RBAC), `POST /api/uploads` (multipart
//! `file` + `purpose`, berkas privat, URL unduh bertanda
//! tangan), unduh unggahan terproteksi, dan resolusi
//! `attachment_url` bersama untuk semua menu HR/layanan.
//!
//! Kontrak lampiran: klien mengunggah dulu ke `/api/uploads`,
//! lalu mengirim `attachment_url` (atau `attachment_id`) hasil
//! unggahan pada create/update resource. Server memvalidasi
//! unggahan milik aktor (atau owner/HR) + purpose terkait;
//! URL eksternal/path traversal ditolak. Alur lama
//! `attachment_base64` tetap diterima demi kompatibilitas.

use laravel::prelude::*;
use serde_json::{Value, json};

use super::v020_common::*;
use crate::domain::hr_contract::{
    self, ASSET_CONDITIONS, AUDIENCES, AttachmentRef, DOCUMENT_VISIBILITIES, PAYMENT_METHODS,
    PRIORITIES, SURVEY_QUESTION_TYPES, categories_for, normalize_asset_condition,
    normalize_category, normalize_document_visibility, normalize_payment_method, normalize_purpose,
    options, parse_attachment_url, purpose_allowed_for, statuses_for, upload_extensions_for,
    upload_purpose_allowed,
};
use crate::http::handlers::{attachment_from_body, body_json, err_code, query_param};
use crate::repositories::{offices, users, v020 as repo};
use crate::services::{clock, files};

/// Lampiran ter-resolusi siap disimpan ke kolom resource:
/// `path` penanda `upload:{id}` atau nama berkas lama.
pub(crate) struct ResolvedAttachment {
    pub name: String,
    pub path: String,
    pub mime: String,
    pub size: i64,
    /// Berkas publik baru hasil alur base64 lama pada request ini;
    /// hanya berkas ini yang boleh dibersihkan bila insert gagal
    /// (rujukan lampiran lama yang sudah ada tidak disentuh).
    pub is_new_legacy: bool,
}

impl ResolvedAttachment {
    pub(crate) fn cols(&self) -> repo::AttachmentCols<'_> {
        repo::AttachmentCols {
            name: &self.name,
            path: &self.path,
            mime: &self.mime,
            size: self.size,
        }
    }
}

/// Pasang lampiran hasil resolusi ke baris resource sesudah
/// insert/update berhasil.
pub(crate) async fn store_resolved(table: &str, id: i64, attachment: &Option<ResolvedAttachment>) {
    if let Some(attachment) = attachment {
        repo::set_attachment(table, id, Some(&attachment.cols())).await;
    }
}

/// Bersihkan berkas base64 lama yang baru disimpan pada request
/// ini bila insert/update resource gagal, agar tidak yatim.
pub(crate) fn discard_resolved(attachment: &Option<ResolvedAttachment>) {
    if let Some(attachment) = attachment {
        if attachment.is_new_legacy {
            files::delete_upload("attachments", &attachment.path);
        }
    }
}

/// Klien meminta lampiran dikosongkan eksplisit
/// (`attachment_url: null` / `""`) pada update.
pub(crate) fn attachment_clear_requested(body: &Value) -> bool {
    match body.get("attachment_url") {
        Some(Value::Null) => true,
        Some(Value::String(value)) => value.trim().is_empty(),
        _ => false,
    }
}

/// Terapkan lampiran pada update: nilai baru dipasang,
/// `attachment_url: null` mengosongkan, kunci absen berarti
/// lampiran lama dipertahankan.
pub(crate) async fn apply_attachment_update(
    table: &str,
    id: i64,
    body: &Value,
    user: &Value,
    purpose: &str,
) -> Result<(), Response> {
    if let Some(attachment) = resolve_attachment(body, user, purpose).await? {
        repo::set_attachment(table, id, Some(&attachment.cols())).await;
    } else if attachment_clear_requested(body) {
        repo::set_attachment(table, id, None).await;
    }
    Ok(())
}

/// Resolusi lampiran dari body create/update:
/// - `attachment_url`/`attachment_id` hasil `POST /api/uploads`
///   (divalidasi pemilik + purpose), atau URL lampiran lama
///   milik aktor sendiri;
/// - `attachment_base64` alur lama;
/// - metadata saja (`attachment_name/mime/size` tanpa berkas)
///   ditolak agar tidak ada lampiran palsu;
/// - tanpa ketiganya = tidak ada lampiran.
pub(crate) async fn resolve_attachment(
    body: &Value,
    user: &Value,
    purpose: &str,
) -> Result<Option<ResolvedAttachment>, Response> {
    let url = opt_str_field(body, "attachment_url");
    let upload_id = body["attachment_id"].as_i64().filter(|id| *id > 0);
    let has_base64 = body["attachment_base64"]
        .as_str()
        .is_some_and(|v| !v.trim().is_empty());
    // Dashboard dokumen mengirim attachment_url hasil unggah
    // + attachment_base64 berkas yang sama (legacyBase64):
    // unggahan terproteksi yang dipakai, base64 duplikat tidak
    // disimpan dua kali.
    if has_base64 && url.is_none() && upload_id.is_none() {
        let saved = attachment_from_body(body, uid(user))?;
        return Ok(saved.map(|saved| ResolvedAttachment {
            name: saved.name,
            path: saved.path,
            mime: saved.mime,
            size: saved.size,
            is_new_legacy: true,
        }));
    }
    let reference = match (upload_id, url) {
        (Some(id), _) => Some(AttachmentRef::Upload(id)),
        (None, Some(url)) => match parse_attachment_url(url) {
            Some(reference) => Some(reference),
            None => {
                return Err(err_code(
                    422,
                    "attachment_invalid",
                    "attachment_url harus hasil POST /api/uploads. URL eksternal tidak diterima.",
                ));
            }
        },
        (None, None) => None,
    };
    let Some(reference) = reference else {
        // Metadata tanpa berkas/url: tolak jujur (dulu juga 422).
        let has_metadata = ["attachment_name", "attachment_mime", "attachment_size"]
            .iter()
            .any(|key| !body[*key].is_null());
        if has_metadata && !attachment_clear_requested(body) {
            return Err(err_code(
                422,
                "attachment_invalid",
                "Lampiran wajib diunggah dulu lewat POST /api/uploads lalu kirim attachment_url-nya.",
            ));
        }
        return Ok(None);
    };
    match reference {
        AttachmentRef::Upload(id) => {
            let upload = repo::upload_json(id).await;
            if upload.is_null() {
                return Err(err_code(
                    422,
                    "attachment_invalid",
                    "Unggahan lampiran tidak ditemukan. Unggah ulang berkasnya.",
                ));
            }
            let owner_id = upload["user_id"].as_i64().unwrap_or_default();
            if owner_id != uid(user) && !role_of(user).is_admin_like() {
                return Err(forbidden(
                    "Lampiran itu unggahan karyawan lain dan tidak boleh dipakai.",
                ));
            }
            let upload_purpose = upload["purpose"].as_str().unwrap_or_default();
            if !purpose_allowed_for(purpose, upload_purpose) {
                return Err(err_code(
                    422,
                    "attachment_invalid",
                    "Purpose unggahan tidak cocok dengan menu ini. Unggah dengan purpose yang benar.",
                ));
            }
            Ok(Some(ResolvedAttachment {
                name: upload["filename"]
                    .as_str()
                    .unwrap_or("lampiran")
                    .to_string(),
                path: files::upload_marker(id),
                mime: upload["mime"]
                    .as_str()
                    .unwrap_or("application/octet-stream")
                    .to_string(),
                size: upload["size_bytes"].as_i64().unwrap_or(0),
                is_new_legacy: false,
            }))
        }
        AttachmentRef::Legacy(filename) => {
            // Lampiran lama alur base64: hanya berkas milik aktor
            // sendiri (awalan nama user-{id}_) yang boleh dirujuk
            // ulang, dan berkasnya harus benar-benar ada.
            let own_prefix = format!("user-{}_", uid(user));
            if !filename.starts_with(&own_prefix) && !role_of(user).is_admin_like() {
                return Err(forbidden(
                    "Lampiran lama itu bukan milikmu dan tidak boleh dipakai.",
                ));
            }
            let Some(size) = files::upload_file_size("attachments", &filename) else {
                return Err(err_code(
                    422,
                    "attachment_invalid",
                    "Berkas lampiran lama tidak ada di server. Unggah ulang berkasnya.",
                ));
            };
            let ext = filename.rsplit('.').next().unwrap_or_default().to_string();
            let name = files::sanitize_attachment_name(
                opt_str_field(body, "attachment_name").or(Some(filename.as_str())),
                &ext,
            )
            .map_err(|message| err_code(422, "attachment_invalid", &message))?;
            Ok(Some(ResolvedAttachment {
                name,
                path: filename,
                mime: files::mime_for_ext(&ext).to_string(),
                size,
                is_new_legacy: false,
            }))
        }
    }
}

/// Resolusi lampiran dengan prefix field lain, mis. bukti
/// pembayaran `payment_proof_url/name/mime/size` atau bukti
/// pengembalian `return_attachment_url/...`. Body dinormalisasi
/// ke kontrak `attachment_*` lalu memakai validator yang sama
/// (pemilik unggahan + purpose + anti URL eksternal).
pub(crate) async fn resolve_prefixed_attachment(
    body: &Value,
    user: &Value,
    purpose: &str,
    prefix: &str,
) -> Result<Option<ResolvedAttachment>, Response> {
    let mut normalized = serde_json::Map::new();
    for (target, source) in [
        ("attachment_url", format!("{prefix}_url")),
        ("attachment_id", format!("{prefix}_id")),
        ("attachment_name", format!("{prefix}_name")),
        ("attachment_mime", format!("{prefix}_mime")),
        ("attachment_size", format!("{prefix}_size")),
        ("attachment_base64", format!("{prefix}_base64")),
    ] {
        if let Some(value) = body.get(&source) {
            normalized.insert(target.to_string(), value.clone());
        }
    }
    // Dashboard memakai field file generik pada aksi bayar/
    // pengembalian; terima attachment_* sebagai alias prefix.
    if normalized.is_empty() {
        for key in [
            "attachment_url",
            "attachment_id",
            "attachment_name",
            "attachment_mime",
            "attachment_size",
            "attachment_base64",
        ] {
            if let Some(value) = body.get(key) {
                normalized.insert(key.to_string(), value.clone());
            }
        }
    }
    resolve_attachment(&Value::Object(normalized), user, purpose).await
}

/// Kategori create/update: kiriman eksplisit wajib kanonik
/// (lihat options), absen memakai nilai lama/`umum`.
pub(crate) fn category_input(
    body: &Value,
    resource: &str,
    current: Option<&str>,
) -> Result<String, Response> {
    match opt_str_field(body, "category") {
        Some(raw) => normalize_category(resource, raw)
            .map(str::to_string)
            .ok_or_else(|| {
                let allowed: Vec<&str> = categories_for(resource).iter().map(|(v, _)| *v).collect();
                validation(&format!(
                    "Kategori harus salah satu dari: {}.",
                    allowed.join(", ")
                ))
            }),
        None => Ok(current.unwrap_or("umum").to_string()),
    }
}

/// Pengajuan pribadi (WFH/reimbursement/lembur/izin) hanya
/// untuk diri sendiri: `user_id` orang lain ditolak eksplisit,
/// bukan diam-diam diabaikan.
pub(crate) fn reject_foreign_owner(body: &Value, user: &Value) -> Result<(), Response> {
    for key in ["user_id", "owner_id", "employee_id"] {
        if let Some(owner_id) = body[key].as_i64() {
            if owner_id != uid(user) {
                return Err(forbidden(
                    "Pengajuan ini hanya bisa dibuat untuk diri sendiri.",
                ));
            }
        }
    }
    Ok(())
}

/// Pemilik target create: karyawan hanya diri sendiri;
/// owner/HR boleh membuatkan untuk karyawan terpilih dari
/// pemilih visual dashboard/mobile. ID asing dari peran lain
/// ditolak eksplisit, tidak pernah diabaikan diam-diam.
pub(crate) fn resolve_owner_id(body: &Value, user: &Value) -> Result<i64, Response> {
    let mut selected = None;
    for key in ["user_id", "owner_id", "employee_id"] {
        if let Some(owner_id) = body[key].as_i64() {
            if selected.is_some_and(|v| v != owner_id) {
                return Err(validation("Pemilik data tidak konsisten."));
            }
            selected = Some(owner_id);
        }
    }
    match selected {
        None => Ok(uid(user)),
        Some(owner_id) if owner_id == uid(user) || role_of(user).is_admin_like() => Ok(owner_id),
        Some(_) => Err(forbidden(
            "Hanya owner/HR yang boleh membuatkan data untuk karyawan lain.",
        )),
    }
}

/// Target create-on-behalf wajib karyawan approved; id tidak
/// ada / pending / rejected ditolak jelas.
pub(crate) async fn ensure_approved_user(user_id: i64, label: &str) -> Result<Value, Response> {
    let target = crate::http::handlers::user_json(user_id).await;
    if target.is_null() {
        return Err(validation(&format!("{label} tidak ditemukan.")));
    }
    if users::account_status_of(user_id).await != "approved" {
        return Err(validation(&format!(
            "{label} belum disetujui (approved), data tidak bisa dibuatkan untuknya."
        )));
    }
    Ok(target)
}

/// Metode pembayaran reimbursement: eksplisit wajib dikenal
/// (transfer/cash/ewallet/payroll + alias), absen memakai
/// nilai lama/default transfer.
pub(crate) fn payment_method_input(
    body: &Value,
    current: Option<&str>,
) -> Result<String, Response> {
    match opt_str_field(body, "payment_method") {
        Some(raw) => normalize_payment_method(raw)
            .map(str::to_string)
            .ok_or_else(|| {
                validation("Metode pembayaran harus transfer, cash, ewallet, atau payroll.")
            }),
        None => Ok(current.unwrap_or("transfer").to_string()),
    }
}

/// Kondisi aset kanonik dari body (alias dashboard diterima).
pub(crate) fn condition_input(
    body: &Value,
    keys: &[&str],
    current: Option<&str>,
) -> Result<String, Response> {
    for key in keys {
        if let Some(raw) = opt_str_field(body, key) {
            return normalize_asset_condition(raw)
                .map(str::to_string)
                .ok_or_else(|| {
                    validation("Kondisi aset harus baik, rusak_ringan, rusak_berat, atau hilang.")
                });
        }
    }
    Ok(current.unwrap_or("baik").to_string())
}

/// Visibilitas dokumen kanonik (private/division/company,
/// alias hr/all diterima); error menyebut tiga nilai kanonik.
pub(crate) fn visibility_input(body: &Value, current: Option<&str>) -> Result<String, Response> {
    match opt_str_field(body, "visibility") {
        Some(raw) => normalize_document_visibility(raw)
            .map(str::to_string)
            .ok_or_else(|| {
                validation("Visibilitas dokumen harus private, division, atau company.")
            }),
        None => Ok(current.unwrap_or("private").to_string()),
    }
}

/// Tanggal/datetime opsional dari beberapa alias field:
/// alias yang dikirim bersamaan wajib konsisten, hasil
/// ternormalisasi. `present` membedakan kunci absen (preserve)
/// dari kunci null/kosong eksplisit (kosongkan) untuk update.
pub(crate) fn datetime_alias_input(
    body: &Value,
    keys: &[&str],
    label: &str,
) -> Result<Option<Option<String>>, Response> {
    let mut found: Option<Option<String>> = None;
    for key in keys {
        let Some(raw) = body.get(key) else { continue };
        let value = match raw {
            Value::Null => None,
            Value::String(text) if text.trim().is_empty() => None,
            Value::String(text) => Some(hr_contract::normalize_date_or_datetime(text).ok_or_else(
                || {
                    validation(&format!(
                        "{label} tidak valid (YYYY-MM-DD atau YYYY-MM-DD HH:MM)."
                    ))
                },
            )?),
            _ => return Err(validation(&format!("{label} tidak valid."))),
        };
        // Tanggal saja dan datetime tengah malam tanggal yang
        // sama dianggap konsisten (alias Android/dashboard).
        let same = match (&found, &value) {
            (Some(Some(a)), Some(b)) => {
                a == b || a.get(..10) == b.get(..10) && (a.len() == 10 || b.len() == 10)
            }
            (Some(None), None) => true,
            (None, _) => true,
            _ => false,
        };
        if !same {
            return Err(validation(&format!("{label} tidak konsisten antar-field.")));
        }
        if found.is_none() || value.as_ref().is_some_and(|v| v.len() > 10) {
            found = Some(value);
        }
    }
    Ok(found)
}

// ---------- GET /api/hr/options ----------

/// Pilihan semua menu HR/layanan dalam satu panggilan, lingkup
/// RBAC aktor. Tanpa gaji/data sensitif; label manusiawi siap
/// tampil di dropdown mobile + dashboard.
pub async fn hr_options(request: Request) -> Response {
    let user = match require_auth(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let role = role_of(&user);
    let divisions = repo::divisions_list().await;
    let led_division_id = divisions
        .iter()
        .find(|division| division["supervisor_id"].as_i64() == Some(uid(&user)))
        .and_then(|division| division["id"].as_i64());
    let employees = repo::options_employees(&repo::OptionsScope {
        user_id: uid(&user),
        division_id: user["division_id"].as_i64(),
        led_division_id,
        admin_like: role.is_admin_like(),
        is_manager: role == crate::domain::rbac::Role::Manager,
        can_approve: role.can_approve(),
    })
    .await;
    let division_options: Vec<Value> = divisions
        .iter()
        .map(|division| {
            hr_contract::clean_item(json!({
                "id": division["id"],
                "name": division["name"],
                "label": division["name"],
                "code": division["code"],
                "head_id": division["head_id"],
                "head_name": division["head_name"],
                "supervisor_id": division["supervisor_id"],
                "supervisor_name": division["supervisor_name"],
                "member_count": division["member_count"],
                "status": division["status"],
                "status_label": division["status_label"],
            }))
        })
        .collect();
    let office_options: Vec<Value> = offices::offices_json()
        .await
        .into_iter()
        .map(|office| {
            hr_contract::clean_item(json!({
                "id": office["id"],
                "name": office["name"],
                "label": office["name"],
                "address": office["address"],
            }))
        })
        .collect();
    let asset_options: Vec<Value> = repo::options_assets()
        .await
        .into_iter()
        .map(|asset| {
            hr_contract::clean_item(json!({
                "id": asset["id"],
                "name": asset["name"],
                "label": asset["name"],
                "code": asset["code"],
                "category": asset["category"],
                "category_label": asset["category_label"],
                "status": asset["status"],
                "status_label": asset["status_label"],
                "condition": asset["condition"],
                "borrower_id": asset["borrower_id"],
                "borrower_name": asset["borrower_name"],
                "loan_id": asset["loan_id"],
                "active_loan_id": asset["active_loan_id"],
                "location": asset["location"],
            }))
        })
        .collect();
    let task_options =
        repo::options_tasks(uid(&user), led_division_id, role.can_approve_any()).await;
    // Audiens yang boleh ditarget aktor saat membuat pengumuman.
    let audiences: Vec<Value> = if role.is_admin_like() {
        options(&AUDIENCES)
    } else if role.can_manage_content() {
        options(&AUDIENCES[1..])
    } else {
        Vec::new()
    };
    let mut categories = serde_json::Map::new();
    for resource in ["documents", "reimbursements", "assets"] {
        categories.insert(
            resource.to_string(),
            json!(options(categories_for(resource))),
        );
    }
    let mut statuses = serde_json::Map::new();
    for resource in [
        "tasks",
        "progress",
        "announcements",
        "wfh",
        "reimbursements",
        "assets",
        "asset-loans",
        "surveys",
        "overtime-sessions",
        "overtime",
        "leave",
        "payslips",
        "divisions",
    ] {
        statuses.insert(resource.to_string(), json!(statuses_for(resource)));
    }
    secure_resp(
        &request,
        200,
        json!({
            "me": hr_contract::clean_item(json!({
                "id": uid(&user),
                "name": user["name"],
                "role": role.as_str(),
                "role_label": role.label(),
                "division_id": user["division_id"],
                "division_name": user["division_name"],
                "office_id": user["office_id"],
                "led_division_id": led_division_id,
            })),
            "employees": employees,
            "divisions": division_options,
            "offices": office_options,
            "assets": asset_options,
            "tasks": task_options,
            "categories": categories,
            "statuses": statuses,
            "priorities": options(&PRIORITIES),
            "audiences": audiences,
            "asset_conditions": options(&ASSET_CONDITIONS),
            "document_visibilities": options(&DOCUMENT_VISIBILITIES),
            "payment_methods": options(&PAYMENT_METHODS),
            "survey_question_types": options(&SURVEY_QUESTION_TYPES),
            "upload": {
                "url": "/api/uploads",
                "method": "POST",
                "content_type": "multipart/form-data",
                "file_field": "file",
                "purpose_field": "purpose",
                "purposes": hr_contract::UPLOAD_PURPOSES,
                "max_bytes": files::MAX_ATTACHMENT_BYTES,
                "accepted": ["pdf", "docx", "jpg", "png", "webp"],
                "chat_accepted": ["pdf", "docx", "jpg", "png", "webp", "mp3", "ogg", "wav", "m4a", "mp4"],
            },
        }),
    )
}

// ---------- POST /api/uploads + unduh terproteksi ----------

#[derive(serde::Deserialize, laravel::validation::Validate)]
#[validate(anyone)]
struct UploadForm {
    #[validate(required, max_kilobytes(5120))]
    file: laravel::http::UploadedFile,
    #[validate(max_length(32))]
    purpose: Option<String>,
}

/// Purpose yang hanya boleh diunggah peran tertentu, selaras
/// RBAC create resource-nya.
fn purpose_upload_allowed(user: &Value, purpose: &str) -> bool {
    upload_purpose_allowed(role_of(user), purpose)
}

/// Validasi isi berkas unggahan: ukuran, magic bytes termasuk
/// daftar purpose, DOCX sungguhan, mime klaim cocok.
fn validate_upload_bytes(
    bytes: &[u8],
    claimed_mime: Option<&str>,
    purpose: &str,
) -> Result<(&'static str, &'static str), Response> {
    if bytes.is_empty() {
        return Err(err_code(422, "upload_invalid", "Berkas kosong."));
    }
    if bytes.len() > files::MAX_ATTACHMENT_BYTES {
        return Err(err_code(
            422,
            "upload_invalid",
            "Berkas terlalu besar (maks 5 MB).",
        ));
    }
    let allowed = upload_extensions_for(purpose);
    let (ext, mime) = files::detect_type(bytes)
        .filter(|(ext, _)| allowed.contains(ext))
        .filter(|(ext, _)| *ext != "docx" || bytes.windows(17).any(|w| w == b"word/document.xml"))
        .ok_or_else(|| {
            err_code(
                422,
                "upload_invalid",
                &format!(
                    "Jenis berkas tidak didukung untuk purpose ini. Yang diterima: {}.",
                    allowed.join(", ")
                ),
            )
        })?;
    if let Some(claimed) = claimed_mime.map(str::trim).filter(|v| !v.is_empty()) {
        let claimed = claimed
            .split(';')
            .next()
            .unwrap_or_default()
            .trim()
            .to_lowercase();
        let claimed = if claimed == "image/jpg" {
            "image/jpeg".to_string()
        } else {
            claimed
        };
        if claimed != mime && claimed != "application/octet-stream" {
            return Err(err_code(
                422,
                "upload_invalid",
                "Mime berkas tidak cocok dengan isi berkas.",
            ));
        }
    }
    Ok((ext, mime))
}

/// POST /api/uploads — multipart `file` + `purpose` (utama),
/// atau JSON `{purpose, attachment_base64, attachment_name,
/// attachment_mime}` untuk klien lama. Berkas disimpan privat
/// dengan nama acak; respons memuat `url` unduh bertanda tangan
/// kedaluwarsa + metadata untuk langsung dipakai sebagai
/// `attachment_url` resource HR/chat.
pub async fn uploads_create(request: Request) -> Response {
    let user = match require_auth(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let is_multipart = request
        .header("content-type")
        .is_some_and(|v| v.to_lowercase().starts_with("multipart/form-data"));
    let (bytes, display_name, claimed_mime, purpose) = if is_multipart {
        let form: UploadForm = match request.validate().await {
            Ok(form) => form,
            Err(_) => {
                return err_code(
                    422,
                    "upload_invalid",
                    "Form unggahan tidak valid. Kirim multipart file (maks 5 MB) dan purpose.",
                );
            }
        };
        let purpose = form
            .purpose
            .as_deref()
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .unwrap_or("attachment")
            .to_string();
        let bytes = match form.file.bytes().await {
            Ok(bytes) => bytes,
            Err(_) => {
                return err_code(422, "upload_invalid", "Berkas unggahan tidak terbaca.");
            }
        };
        (
            bytes,
            form.file.client_name().to_string(),
            form.file.client_content_type().map(str::to_string),
            purpose,
        )
    } else {
        let body = body_json(&request);
        let purpose = opt_str_field(&body, "purpose")
            .unwrap_or("attachment")
            .to_string();
        let Some(base64) = body["attachment_base64"]
            .as_str()
            .filter(|v| !v.trim().is_empty())
        else {
            return err_code(
                422,
                "upload_invalid",
                "Kirim multipart file + purpose, atau JSON attachment_base64 + purpose.",
            );
        };
        // Dekode tanpa batas jenis dulu; validasi jenis per
        // purpose dilakukan validate_upload_bytes di bawah.
        let Some(bytes) = files::base64_decode(base64) else {
            return err_code(422, "upload_invalid", "Berkas tidak valid (base64 rusak).");
        };
        (
            bytes,
            opt_str_field(&body, "attachment_name")
                .unwrap_or("lampiran")
                .to_string(),
            opt_str_field(&body, "attachment_mime").map(str::to_string),
            purpose,
        )
    };
    let Some(purpose) = normalize_purpose(&purpose).map(str::to_string) else {
        return validation(&format!(
            "Purpose unggahan harus salah satu dari: {}.",
            hr_contract::UPLOAD_PURPOSES.join(", ")
        ));
    };
    if !purpose_upload_allowed(&user, &purpose) {
        return forbidden("Kamu tidak boleh mengunggah lampiran untuk menu ini.");
    }
    let (ext, mime) = match validate_upload_bytes(&bytes, claimed_mime.as_deref(), &purpose) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let display_name = match files::sanitize_attachment_name(Some(&display_name), ext) {
        Ok(v) => v,
        Err(message) => return err_code(422, "upload_invalid", &message),
    };
    let Some(stored_path) = files::save_private_upload(
        "uploads",
        &format!("{}-user-{}", purpose, uid(&user)),
        &bytes,
        ext,
    ) else {
        return err_code(500, "server_error", "Berkas gagal disimpan di server.");
    };
    let size = bytes.len() as i64;
    let Some(id) = repo::insert_upload(
        uid(&user),
        &purpose,
        &display_name,
        &stored_path,
        mime,
        size,
    )
    .await
    else {
        files::delete_private_upload("uploads", &stored_path);
        return err_code(500, "server_error", "Unggahan gagal dicatat di server.");
    };
    // URL chat berumur lebih panjang karena tersimpan di riwayat
    // pesan; lampiran HR diterbitkan ulang tiap list/detail.
    let ttl = if purpose == "chat" {
        90 * 24 * 3600
    } else {
        7 * 24 * 3600
    };
    let url = files::signed_upload_url(id, ttl);
    let expires_at = clock::now_unix() + ttl;
    let data = json!({
        "id": id,
        "url": url,
        "name": display_name,
        "mime": mime,
        "size": size,
        "purpose": purpose,
        "expires_at": expires_at,
        "expires_at_utc": clock::format_unix_utc(expires_at),
    });
    secure_resp(
        &request,
        201,
        json!({
            "message": "Berkas terunggah.",
            "data": data.clone(),
            "id": data["id"],
            "url": data["url"],
            "name": data["name"],
            "mime": data["mime"],
            "size": data["size"],
            "purpose": data["purpose"],
            "expires_at": data["expires_at"],
            "expires_at_utc": data["expires_at_utc"],
        }),
    )
}

/// GET /api/uploads/{id}/download — bertanda tangan kedaluwarsa
/// (diterbitkan presenter resource yang sudah lolos RBAC /
/// respons unggahan / pesan chat), atau auth pemilik/owner/HR.
/// Tanpa tanda tangan tidak ada purpose bersama: audiens
/// pengumuman dan penerima chat hanya menerima URL bertanda
/// tangan dari respons yang memang berhak mereka lihat.
pub async fn uploads_download(request: Request) -> Response {
    let Some(id) = path_id(&request, 2) else {
        return not_found("Berkas tidak ditemukan.");
    };
    let upload = repo::upload_json(id).await;
    if upload.is_null() {
        return not_found("Berkas tidak ditemukan.");
    }
    let expires = query_param(&request, "expires")
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or(0);
    let signature = query_param(&request, "signature").unwrap_or_default();
    let signed_ok =
        !signature.is_empty() && files::verify_upload_signature(id, expires, &signature);
    if !signed_ok {
        let user = match require_auth(&request).await {
            Ok(user) => user,
            Err(r) => return r,
        };
        let owner_id = upload["user_id"].as_i64().unwrap_or_default();
        if owner_id != uid(&user) && !role_of(&user).is_admin_like() {
            return forbidden("Berkas ini hanya bisa diunduh pemiliknya atau owner/HR.");
        }
    }
    let Some(bytes) = files::read_private_upload(
        "uploads",
        upload["stored_path"].as_str().unwrap_or_default(),
    ) else {
        return not_found("Berkas tidak ada di server.");
    };
    let filename = upload["filename"]
        .as_str()
        .unwrap_or("lampiran")
        .replace('"', "");
    let response = Response::new(bytes)
        .with_header(
            "content-type",
            upload["mime"]
                .as_str()
                .unwrap_or("application/octet-stream"),
        )
        .with_header("cache-control", "private, no-store")
        .with_header("x-content-type-options", "nosniff")
        .with_header(
            "content-disposition",
            &format!("attachment; filename=\"{filename}\""),
        );
    crate::http::handlers::with_hsts(&request, response)
}
