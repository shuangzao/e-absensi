//! Handler v0.2.0 bagian utama: chat ejabberd (token + kontak +
//! grup divisi), divisi, WFH, tugas + laporan progress,
//! pengumuman, dan dokumen karyawan terproteksi.

use laravel::prelude::*;
use serde_json::{Value, json};

use super::v020_common::*;
use super::v023::{
    apply_attachment_update, attachment_clear_requested, category_input, condition_input,
    datetime_alias_input, discard_resolved, ensure_approved_user, payment_method_input,
    resolve_attachment, resolve_owner_id, store_resolved, visibility_input,
};
use crate::domain::hr::{decision_label, task_transition_allowed};
use crate::domain::hr_contract::{
    clean_item, combine_date_time, normalize_survey_questions, valid_audience, valid_priority,
};
use crate::http::handlers::{body_json, err_code, query_param, user_json};
use crate::infrastructure::notifications as notify_infra;
use crate::repositories::{notifications as notif_repo, users, v020 as repo};
use crate::services::{clock, db, files, push, xmpp};

// ---------- Chat ejabberd ----------

/// GET /api/chat/token — JWT HS256 1 jam untuk ejabberd
/// (mod_auth_jwt). 503 bila XMPP_JWT_SECRET/APP_KEY belum diisi.
pub async fn chat_token(request: Request) -> Response {
    let user = match require_auth(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let user_id = uid(&user);
    let Some((token, exp)) = xmpp::issue_token(
        user_id,
        user["name"].as_str().unwrap_or_default(),
        role_of(&user).as_str(),
    ) else {
        return err_code(
            503,
            "xmpp_not_configured",
            "Chat belum dikonfigurasi di server (XMPP_JWT_SECRET belum diisi).",
        );
    };
    secure_resp(
        &request,
        200,
        json!({
            "token": token,
            "jid": xmpp::jid_for(user_id),
            "username": format!("user-{user_id}"),
            "domain": xmpp::domain(),
            "websocket_url": xmpp::websocket_url(),
            "muc_domain": xmpp::muc_domain(),
            "auth": "jwt",
            "expires_at": exp,
            "expires_at_utc": clock::format_unix_utc(exp),
            // Lampiran chat lewat unggahan terproteksi backend;
            // kirim URL hasilnya sebagai isi/attachment stanza.
            "upload_url": "/api/uploads",
            "upload_purpose": "chat",
            "upload_max_bytes": files::MAX_ATTACHMENT_BYTES,
            // Dedup echo: klien wajib mengirim stanza id /
            // origin-id unik per pesan dan mengabaikan echo
            // dengan id yang sama dari MAM/karbon; backend
            // token/kontak tidak meng-echo pesan.
            "dedup": {
                "stanza_id_required": true,
                "origin_id_recommended": true,
            },
        }),
    )
}

/// GET /api/chat/contacts — karyawan approved + grup divisi (MUC).
pub async fn chat_contacts(request: Request) -> Response {
    let user = match require_auth(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    // Kontak tidak termasuk diri sendiri (diri ada di `me`);
    // grup divisi hanya divisi sendiri / yang dipimpin, kecuali
    // owner/HR melihat semua grup divisi.
    let contacts: Vec<Value> = repo::contacts()
        .await
        .into_iter()
        .filter(|contact| contact["id"].as_i64() != Some(uid(&user)))
        .map(|mut contact| {
            let id = contact["id"].as_i64().unwrap_or_default();
            contact["jid"] = json!(xmpp::jid_for(id));
            contact["is_self"] = json!(false);
            contact
        })
        .collect();
    let mut groups = vec![clean_item(json!({
        "id": "all",
        "name": "Semua Karyawan",
        "jid": format!("perusahaan@{}", xmpp::muc_domain()),
        "type": "muc",
        "is_member": true,
    }))];
    for division in repo::divisions_list().await {
        let id = division["id"].as_i64().unwrap_or_default();
        let is_member = user["division_id"].as_i64() == Some(id);
        let leads = division["supervisor_id"].as_i64() == Some(uid(&user));
        if !role_of(&user).is_admin_like() && !is_member && !leads {
            continue;
        }
        groups.push(clean_item(json!({
            "id": id,
            "name": division["name"],
            "jid": format!("division-{id}@{}", xmpp::muc_domain()),
            "type": "muc",
            "division_id": id,
            "member_count": division["member_count"],
            "supervisor_id": division["supervisor_id"],
            "supervisor_name": division["supervisor_name"],
            "is_member": is_member || leads,
        })));
    }
    secure_resp(
        &request,
        200,
        json!({
            "me": {"id": uid(&user), "jid": xmpp::jid_for(uid(&user))},
            "contacts": contacts,
            "rooms": groups.clone(),
            "groups": groups,
            "domain": xmpp::domain(),
            "websocket_url": xmpp::websocket_url(),
        }),
    )
}

// ---------- Divisi ----------

pub async fn divisions_list(request: Request) -> Response {
    if let Err(r) = require_auth(&request).await {
        return r;
    }
    secure_resp(
        &request,
        200,
        json!({"divisions": repo::divisions_list().await}),
    )
}

async fn division_input(
    body: &Value,
    current: Option<&Value>,
) -> Result<(String, Option<String>, String, Option<i64>, String), Response> {
    let name = opt_str_field(body, "name")
        .map(str::to_string)
        .or_else(|| current.and_then(|c| c["name"].as_str().map(str::to_string)))
        .filter(|v| !v.is_empty() && v.chars().count() <= 100)
        .ok_or_else(|| validation("Nama divisi wajib diisi (maks 100 karakter)."))?;
    let code = if body.get("code").is_some() {
        match opt_str_field(body, "code") {
            Some(v) if v.chars().count() > 32 => {
                return Err(validation("Kode divisi maksimal 32 karakter."));
            }
            other => other.map(|v| v.to_uppercase()),
        }
    } else {
        current.and_then(|c| c["code"].as_str().map(str::to_string))
    };
    let description = if body.get("description").is_some() {
        let value = str_field(body, "description");
        if value.chars().count() > 1000 {
            return Err(validation("Deskripsi divisi maksimal 1000 karakter."));
        }
        value.to_string()
    } else {
        current
            .and_then(|c| c["description"].as_str().map(str::to_string))
            .unwrap_or_default()
    };
    let supervisor_id = if body.get("supervisor_id").is_some() || body.get("head_id").is_some() {
        match body["supervisor_id"]
            .as_i64()
            .or_else(|| body["head_id"].as_i64())
        {
            Some(id) => {
                if !users::user_exists(id).await {
                    return Err(validation("Atasan divisi tidak ditemukan."));
                }
                Some(id)
            }
            None => None,
        }
    } else {
        current.and_then(|c| c["supervisor_id"].as_i64())
    };
    // Status divisi: eksplisit wajib active/inactive, absen
    // mempertahankan nilai lama (default active saat create).
    let status = match opt_str_field(body, "status") {
        Some("active") => "active".to_string(),
        Some("inactive") => "inactive".to_string(),
        Some(_) => return Err(validation("Status divisi harus active atau inactive.")),
        None => current
            .and_then(|c| c["status"].as_str().map(str::to_string))
            .unwrap_or_else(|| "active".to_string()),
    };
    Ok((name, code, description, supervisor_id, status))
}

pub async fn divisions_create(request: Request) -> Response {
    let user = match require_admin_like(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let body = body_json(&request);
    let (name, code, description, supervisor_id, status) = match division_input(&body, None).await {
        Ok(v) => v,
        Err(r) => return r,
    };
    match repo::insert_division(
        &name,
        code.as_deref(),
        &description,
        supervisor_id,
        uid(&user),
    )
    .await
    {
        Some(id) => {
            repo::set_division_status(id, &status).await;
            audit(
                &user,
                "division.create",
                "division",
                Some(id),
                "",
                "",
                json!({"name": name, "status": status}),
            )
            .await;
            secure_resp(
                &request,
                201,
                json!({
                    "message": "Divisi ditambahkan.",
                    "division": repo::division_json(id).await,
                }),
            )
        }
        None => conflict("Nama/kode divisi sudah dipakai."),
    }
}

pub async fn divisions_update(request: Request) -> Response {
    let user = match require_admin_like(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let Some(id) = path_id(&request, 2) else {
        return not_found("Divisi tidak ditemukan.");
    };
    let current = repo::division_json(id).await;
    if current.is_null() {
        return not_found("Divisi tidak ditemukan.");
    }
    let body = body_json(&request);
    let (name, code, description, supervisor_id, status) =
        match division_input(&body, Some(&current)).await {
            Ok(v) => v,
            Err(r) => return r,
        };
    if repo::update_division(id, &name, code.as_deref(), &description, supervisor_id).await == 0 {
        return conflict("Divisi gagal diperbarui (nama/kode mungkin sudah dipakai).");
    }
    repo::set_division_status(id, &status).await;
    audit(
        &user,
        "division.update",
        "division",
        Some(id),
        "",
        "",
        json!({"name": name, "status": status}),
    )
    .await;
    secure_resp(
        &request,
        200,
        json!({
            "message": "Divisi diperbarui.",
            "division": repo::division_json(id).await,
        }),
    )
}

pub async fn divisions_delete(request: Request) -> Response {
    let user = match require_admin_like(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let Some(id) = path_id(&request, 2) else {
        return not_found("Divisi tidak ditemukan.");
    };
    if repo::division_json(id).await.is_null() {
        return not_found("Divisi tidak ditemukan.");
    }
    repo::delete_division(id).await;
    audit(
        &user,
        "division.delete",
        "division",
        Some(id),
        "",
        "",
        json!({}),
    )
    .await;
    secure_resp(
        &request,
        200,
        json!({"message": "Divisi dihapus; anggota dilepas dari divisi."}),
    )
}

/// POST /api/admin/employees/{id}/division {division_id|null}
pub async fn assign_employee_division(request: Request) -> Response {
    let user = match require_admin_like(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let Some(employee_id) = path_id(&request, 3) else {
        return not_found("Karyawan tidak ditemukan.");
    };
    if user_json(employee_id).await.is_null() {
        return not_found("Karyawan tidak ditemukan.");
    }
    let body = body_json(&request);
    let division_id = body["division_id"].as_i64();
    if let Some(division_id) = division_id {
        if !repo::division_exists(division_id).await {
            return validation("Divisi tidak ditemukan.");
        }
    }
    repo::assign_user_division(employee_id, division_id).await;
    audit(
        &user,
        "employee.division",
        "user",
        Some(employee_id),
        "",
        "",
        json!({"division_id": division_id}),
    )
    .await;
    secure_resp(
        &request,
        200,
        json!({
            "message": "Divisi karyawan diperbarui.",
            "user": user_json(employee_id).await,
        }),
    )
}

// ---------- WFH ----------

pub async fn wfh_create(request: Request) -> Response {
    let user = match require_auth(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let body = body_json(&request);
    // Karyawan untuk diri sendiri; owner/HR boleh membuatkan
    // untuk karyawan approved terpilih (picker dashboard).
    let owner_id = match resolve_owner_id(&body, &user) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let owner = match ensure_approved_user(owner_id, "Karyawan pengajuan WFH").await {
        Ok(v) => v,
        Err(r) => return r,
    };
    // Status awal tidak bisa dilompati: pengajuan selalu
    // pending, keputusan lewat approve/reject tercatat.
    if let Some(status) = opt_str_field(&body, "status") {
        if status != "pending" {
            return validation(
                "Pengajuan WFH baru selalu pending; status diputuskan lewat persetujuan.",
            );
        }
    }
    let start = str_field(&body, "start_date");
    let start = if start.is_empty() {
        str_field(&body, "date")
    } else {
        start
    };
    let end = opt_str_field(&body, "end_date").unwrap_or(start);
    let reason = str_field(&body, "reason");
    let location_note = match str_field(&body, "location_note") {
        "" => str_field(&body, "location"),
        other => other,
    };
    if !clock::valid_date(start) || !clock::valid_date(end) || end < start {
        return validation("Tanggal WFH tidak valid.");
    }
    // Rentang maks 31 hari agar persetujuan tidak menggantung lama.
    let span_ok = crate::domain::calendar::parse_date(start)
        .zip(crate::domain::calendar::parse_date(end))
        .is_some_and(|(a, b)| b.3 - a.3 <= 31);
    if !span_ok {
        return validation("Pengajuan WFH maksimal 31 hari per pengajuan.");
    }
    if reason.is_empty() || reason.chars().count() > 1000 {
        return validation("Alasan WFH wajib diisi (maks 1000 karakter).");
    }
    if location_note.chars().count() > 500 {
        return validation("Catatan lokasi WFH maksimal 500 karakter.");
    }
    // Kantor asal opsional; bila dipilih wajib kantor nyata.
    let office_id = body["office_id"].as_i64();
    if body.get("office_id").is_some_and(|v| !v.is_null()) && office_id.is_none() {
        return validation("Kantor asal WFH tidak valid.");
    }
    if let Some(office_id) = office_id {
        if !crate::repositories::offices::office_exists(office_id).await {
            return validation("Kantor asal WFH tidak ditemukan.");
        }
    }
    let attachment = match resolve_attachment(&body, &user, "wfh").await {
        Ok(v) => v,
        Err(r) => return r,
    };
    match repo::insert_wfh_checked(owner_id, start, end, reason, location_note).await {
        repo::WfhInsert::Created(id) => {
            repo::set_wfh_office(id, office_id).await;
            store_resolved("wfh_requests", id, &attachment).await;
            audit(
                &user,
                "wfh.create",
                "wfh",
                Some(id),
                "",
                "",
                json!({"owner_id": owner_id, "office_id": office_id}),
            )
            .await;
            let days = crate::domain::calendar::parse_date(start)
                .zip(crate::domain::calendar::parse_date(end))
                .map(|(a, b)| b.3 - a.3 + 1);
            let workflow =
                crate::application::workflow::start("wfh", id, uid(&user), None, days).await;
            notify_infra::notify_approvers(
                owner_id,
                "Pengajuan WFH menunggu persetujuan",
                &format!(
                    "{} mengajukan WFH {start} s.d. {end}: {reason}",
                    owner["name"].as_str().unwrap_or("Karyawan")
                ),
                "approval",
                false,
            )
            .await;
            if owner_id != uid(&user) {
                db::notify(
                    owner_id,
                    "Pengajuan WFH dibuatkan untukmu",
                    &format!(
                        "WFH {start} s.d. {end} diajukan atas namamu dan menunggu persetujuan."
                    ),
                    "approval",
                )
                .await;
            }
            secure_resp(
                &request,
                201,
                json!({
                    "message": "Pengajuan WFH terkirim dan menunggu persetujuan atasan/admin.",
                    "workflow": workflow,
                    "wfh": repo::wfh_json(id).await,
                }),
            )
        }
        repo::WfhInsert::Overlap => {
            discard_resolved(&attachment);
            conflict("Sudah ada pengajuan WFH pending/disetujui pada tanggal tersebut.")
        }
        repo::WfhInsert::Failed => {
            discard_resolved(&attachment);
            err_code(500, "server_error", "Pengajuan WFH gagal disimpan.")
        }
    }
}

pub async fn wfh_list(request: Request) -> Response {
    let user = match require_auth(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let (today, _, _) = clock::now_wib();
    let approved_today = repo::approved_wfh_on(uid(&user), &today).await;
    secure_resp(
        &request,
        200,
        json!({
            "wfh_requests": repo::wfh_list_mine(uid(&user)).await,
            "wfh_approved_today": approved_today.is_some(),
            "wfh_request_id": approved_today,
            "date": today,
        }),
    )
}

pub async fn wfh_approvals(request: Request) -> Response {
    let user = match require_approver_or_delegate(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let mut items = repo::wfh_list_pending(uid(&user), role_of(&user).can_approve_any()).await;
    crate::application::workflow::enrich_items("wfh", &user, &mut items).await;
    items.retain(|item| {
        item["workflow"].is_null() || item["workflow"]["can_decide"].as_bool() == Some(true)
    });
    for subject_id in crate::application::workflow::my_task_subjects(&user, "wfh").await {
        if !items.iter().any(|item| item["id"].as_i64() == Some(subject_id)) {
            let mut item = repo::wfh_json(subject_id).await;
            if item.is_object() {
                item["workflow"] =
                    crate::application::workflow::workflow_for("wfh", subject_id, Some(&user))
                        .await;
                item["workflow_label"] = item["workflow"]["workflow_label"].clone();
                items.push(item);
            }
        }
    }
    secure_resp(
        &request,
        200,
        json!({
            "approvals": items.clone(),
            "wfh_requests": items,
            "pending_count": items.len(),
        }),
    )
}

async fn wfh_decide(request: &Request, approve: bool) -> Response {
    let user = match require_approver_or_delegate(request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let Some(id) = path_id(request, 2) else {
        return not_found("Pengajuan WFH tidak ditemukan.");
    };
    let Some((owner_id, status)) = repo::wfh_owner(id).await else {
        return not_found("Pengajuan WFH tidak ditemukan.");
    };
    if status != "pending" {
        return err_code(
            409,
            "already_reviewed",
            "Pengajuan WFH ini sudah diputuskan sebelumnya.",
        );
    }
    let body = body_json(request);
    let note = str_field(&body, "note");
    // Gerbang workflow bertingkat (giliran peninjau/delegasi).
    let mut workflow_final = false;
    match crate::application::workflow::gate(&user, "wfh", id, approve, note).await {
        Ok(crate::application::workflow::Gate::Advanced(workflow)) => {
            return secure_resp(
                request,
                200,
                json!({
                    "message": format!(
                        "Tahap ini disetujui. {}.",
                        workflow["workflow_label"].as_str().unwrap_or_default()
                    ),
                    "workflow": workflow,
                    "wfh": repo::wfh_json(id).await,
                }),
            );
        }
        Ok(crate::application::workflow::Gate::Final(_)) => workflow_final = true,
        Ok(crate::application::workflow::Gate::Legacy) => {}
        Err((status, body)) => return secure_resp(request, status, body),
    }
    if !workflow_final && !can_decide_for(&user, owner_id).await {
        return forbidden("Kamu hanya boleh memutuskan WFH bawahan langsung/anggota divisimu.");
    }
    if note.chars().count() > 1000 {
        return validation("Catatan keputusan maksimal 1000 karakter.");
    }
    let new_status = if approve { "disetujui" } else { "ditolak" };
    if repo::decide_wfh(id, new_status, uid(&user), note).await == 0 {
        return err_code(
            409,
            "already_reviewed",
            "Pengajuan WFH ini sudah diputuskan sebelumnya.",
        );
    }
    audit(
        &user,
        "approval.wfh",
        "wfh",
        Some(id),
        new_status,
        note,
        json!({"owner_id": owner_id}),
    )
    .await;
    let label = decision_label(
        new_status,
        user["name"].as_str().unwrap_or_default(),
        user["position"].as_str().unwrap_or_default(),
    );
    db::notify(
        owner_id,
        &format!("Pengajuan WFH {new_status}"),
        &format!(
            "{label}.{}",
            if note.is_empty() {
                String::new()
            } else {
                format!(" Catatan: {note}")
            }
        ),
        "approval",
    )
    .await;
    secure_resp(
        request,
        200,
        json!({
            "message": format!("Pengajuan WFH {new_status}. {label}."),
            "wfh": repo::wfh_json(id).await,
        }),
    )
}

pub async fn wfh_approve(request: Request) -> Response {
    wfh_decide(&request, true).await
}

pub async fn wfh_reject(request: Request) -> Response {
    wfh_decide(&request, false).await
}

// ---------- Tugas ----------

fn task_visible_to(actor: &Value, task: &Value) -> bool {
    // Anggota divisi biasa TIDAK otomatis melihat semua tugas
    // divisinya; hanya penerima, pemberi, owner/HR. Atasan
    // divisi/bawahan dicek async di task_visible_async.
    role_of(actor).can_approve_any()
        || task["assignee_id"].as_i64() == Some(uid(actor))
        || task["assigned_by"].as_i64() == Some(uid(actor))
}

async fn task_visible_async(actor: &Value, task: &Value) -> bool {
    if task_visible_to(actor, task) {
        return true;
    }
    if let Some(assignee_id) = task["assignee_id"].as_i64() {
        if can_decide_for(actor, assignee_id).await {
            return true;
        }
    }
    match task["division_id"].as_i64() {
        Some(division_id) => repo::division_supervisor_id(division_id).await == Some(uid(actor)),
        None => false,
    }
}

/// Divisi yang boleh dilihat aktor sebagai atasan divisi (untuk
/// daftar tugas/progress): hanya bila ia memimpin divisinya.
async fn led_division_id(user: &Value) -> Option<i64> {
    let division_id = user["division_id"].as_i64()?;
    (repo::division_supervisor_id(division_id).await == Some(uid(user))).then_some(division_id)
}

pub async fn tasks_create(request: Request) -> Response {
    // Atasan memberi tugas ke bawahan/divisi; karyawan biasa
    // hanya tugas pribadi untuk diri sendiri.
    let user = match require_auth(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let body = body_json(&request);
    let title = str_field(&body, "title");
    if title.is_empty() || title.chars().count() > 200 {
        return validation("Judul tugas wajib diisi (maks 200 karakter).");
    }
    // target_type eksplisit wajib konsisten dengan relasi yang
    // dipilih; tanpa target_type (klien lama) relasi menentukan.
    let target_type = opt_str_field(&body, "target_type");
    if let Some(target_type) = target_type {
        if !["self", "employee", "subordinate", "division"].contains(&target_type) {
            return validation("target_type harus self, employee, subordinate, atau division.");
        }
    }
    let mut division_id = body["division_id"].as_i64();
    let mut assignee_id = body["assignee_id"].as_i64();
    match target_type {
        Some("division") => {
            if division_id.is_none() {
                return validation("Tugas divisi wajib memilih division_id.");
            }
            if assignee_id.is_some() {
                return validation(
                    "Tugas divisi tidak memakai assignee_id; kosongkan penerima karyawan.",
                );
            }
        }
        Some("employee" | "subordinate") => {
            if assignee_id.is_none() {
                return validation("Tugas karyawan wajib memilih assignee_id.");
            }
            if division_id.is_some() {
                return validation(
                    "Tugas karyawan tidak memakai division_id; kosongkan divisi tujuan.",
                );
            }
        }
        Some("self") => {
            if division_id.is_some() || assignee_id.is_some_and(|id| id != uid(&user)) {
                return validation("Tugas pribadi (self) hanya untuk diri sendiri.");
            }
            assignee_id = Some(uid(&user));
            division_id = None;
        }
        _ => {
            // Form generik Android tidak memilih penerima: tugas
            // menjadi tugas diri sendiri pemberi.
            if assignee_id.is_none() && division_id.is_none() {
                assignee_id = Some(uid(&user));
            }
        }
    }
    if let Some(assignee_id) = assignee_id {
        if let Err(r) = ensure_approved_user(assignee_id, "Karyawan tujuan tugas").await {
            return r;
        }
        let allowed = if assignee_id == uid(&user) {
            true
        } else {
            can_assign_to(&user, assignee_id).await
        };
        if !allowed {
            return forbidden(
                "Kamu hanya boleh memberi tugas ke diri sendiri, bawahan langsung, atau anggota divisimu.",
            );
        }
    }
    if division_id.is_some() && !role_of(&user).can_approve() {
        return forbidden("Tugas divisi hanya boleh dibuat atasan/HR/owner.");
    }
    if let Some(division_id) = division_id {
        if !repo::division_exists(division_id).await {
            return validation("Divisi tujuan tugas tidak ditemukan.");
        }
        let leads_division = repo::division_supervisor_id(division_id).await == Some(uid(&user));
        // Manager pun hanya divisi yang ia pimpin / divisinya
        // sendiri; owner/HR bebas. Bukan semua divisi.
        let own_division = user["division_id"].as_i64() == Some(division_id);
        if !role_of(&user).can_approve_any() && !leads_division && !own_division {
            return forbidden(
                "Tugas divisi hanya boleh dibuat owner/HR atau atasan/anggota divisi itu.",
            );
        }
    }
    let priority = opt_str_field(&body, "priority").unwrap_or("normal");
    if !valid_priority(priority) {
        return validation("Prioritas harus low, normal, high, atau urgent.");
    }
    // Status awal: todo/in_progress saja (submitted/done/
    // revision lewat alur progress+review, cancelled lewat
    // edit). Progress awal slider dashboard dihormati:
    // >0 menaikkan todo menjadi in_progress, 100 menjadi
    // submitted (menunggu review), tidak diabaikan.
    let initial_status = opt_str_field(&body, "status").unwrap_or("todo");
    if !["todo", "in_progress"].contains(&initial_status) {
        return validation(
            "Status awal tugas harus todo atau in_progress; submitted/done lewat progress dan review.",
        );
    }
    let initial_progress = match body["progress_percent"]
        .as_i64()
        .or_else(|| body["percent"].as_i64())
    {
        Some(value) if (0..=100).contains(&value) => value,
        Some(_) => return validation("Progress tugas wajib 0 sampai 100."),
        None => 0,
    };
    let initial_status = if initial_progress >= 100 {
        "submitted"
    } else if initial_progress > 0 {
        "in_progress"
    } else {
        initial_status
    };
    // Deadline tanggal + jam terpisah (Android) maupun
    // datetime utuh (dashboard) sama-sama dipertahankan.
    let deadline =
        match datetime_alias_input(&body, &["deadline", "due_date", "due_at"], "Deadline tugas") {
            Ok(Some(Some(value))) => {
                let time = opt_str_field(&body, "deadline_time")
                    .or_else(|| opt_str_field(&body, "due_time"));
                match combine_date_time(&value, time) {
                    Some(combined) => Some(combined),
                    None => {
                        return validation(
                            "Deadline tugas tidak valid atau jamnya tidak konsisten (HH:MM).",
                        );
                    }
                }
            }
            Ok(_) => {
                if opt_str_field(&body, "deadline_time").is_some()
                    || opt_str_field(&body, "due_time").is_some()
                {
                    return validation("deadline_time wajib disertai tanggal deadline.");
                }
                None
            }
            Err(r) => return r,
        };
    if str_field(&body, "description").chars().count() > 5000 {
        return validation("Deskripsi tugas maksimal 5000 karakter.");
    }
    let attachment = match resolve_attachment(&body, &user, "task").await {
        Ok(v) => v,
        Err(r) => return r,
    };
    match repo::insert_task(&repo::NewTask {
        title,
        description: str_field(&body, "description"),
        assigned_by: uid(&user),
        assignee_id,
        division_id,
        deadline: deadline.as_deref(),
        priority,
    })
    .await
    {
        Some(id) => {
            store_resolved("tasks", id, &attachment).await;
            if initial_status != "todo" || initial_progress > 0 {
                repo::update_task_fields(
                    id,
                    &repo::TaskFieldsUpdate {
                        title,
                        description: str_field(&body, "description"),
                        assignee_id,
                        division_id,
                        deadline: deadline.as_deref(),
                        priority,
                        status: initial_status,
                        progress_percent: initial_progress,
                    },
                )
                .await;
            }
            audit(
                &user,
                "task.create",
                "task",
                Some(id),
                "",
                "",
                json!({
                    "assignee_id": assignee_id, "division_id": division_id, "title": title,
                    "status": initial_status, "progress_percent": initial_progress,
                    "deadline": deadline,
                }),
            )
            .await;
            let mut recipients: Vec<i64> = Vec::new();
            if let Some(assignee_id) = assignee_id {
                recipients.push(assignee_id);
            }
            if let Some(division_id) = division_id {
                recipients.extend(repo::division_member_ids(division_id).await);
            }
            recipients.retain(|id| *id != uid(&user));
            recipients.sort_unstable();
            recipients.dedup();
            for recipient in recipients {
                db::notify(
                    recipient,
                    "Tugas baru",
                    &format!(
                        "{} memberi tugas: {title}",
                        user["name"].as_str().unwrap_or("Atasan")
                    ),
                    "approval",
                )
                .await;
            }
            secure_resp(
                &request,
                201,
                json!({
                    "message": "Tugas dibuat.",
                    "task": repo::task_json(id).await,
                }),
            )
        }
        None => {
            discard_resolved(&attachment);
            err_code(500, "server_error", "Tugas gagal disimpan.")
        }
    }
}

pub async fn tasks_list(request: Request) -> Response {
    let user = match require_auth(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let mut tasks = repo::tasks_visible(
        uid(&user),
        led_division_id(&user).await,
        role_of(&user).can_approve_any(),
    )
    .await;
    if let Some(status) = query_param(&request, "status") {
        tasks.retain(|task| task["status"].as_str() == Some(status.as_str()));
    }
    secure_resp(&request, 200, json!({"tasks": tasks}))
}

pub async fn tasks_get(request: Request) -> Response {
    let user = match require_auth(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let body_early = body_json(&request);
    let Some(id) = path_id(&request, 2).or_else(|| body_early["task_id"].as_i64()) else {
        return not_found("Tugas tidak ditemukan.");
    };
    let task = repo::task_json(id).await;
    if task.is_null() || !task_visible_async(&user, &task).await {
        return not_found("Tugas tidak ditemukan.");
    }
    secure_resp(
        &request,
        200,
        json!({
            "task": task,
            "progress_reports": repo::progress_list(id).await,
        }),
    )
}

/// POST /api/tasks/{id}/status {status, progress_percent?, attachment?}
pub async fn tasks_status(request: Request) -> Response {
    let user = match require_auth(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let Some(id) = path_id(&request, 2) else {
        return not_found("Tugas tidak ditemukan.");
    };
    let task = repo::task_json(id).await;
    if task.is_null() || !task_visible_async(&user, &task).await {
        return not_found("Tugas tidak ditemukan.");
    }
    let body = body_json(&request);
    let to = str_field(&body, "status");
    let from = task["status"].as_str().unwrap_or_default();
    // done/revision hanya lewat review atasan.
    if ["done", "revision"].contains(&to) {
        return forbidden("Status selesai/revisi ditentukan atasan lewat review tugas.");
    }
    if !task_transition_allowed(from, to) {
        return conflict(&format!("Tugas tidak bisa berpindah dari {from} ke {to}."));
    }
    if to == "cancelled"
        && task["assigned_by"].as_i64() != Some(uid(&user))
        && !role_of(&user).can_approve_any()
    {
        return forbidden("Hanya pemberi tugas yang boleh membatalkan tugas.");
    }
    let progress = body["progress_percent"]
        .as_i64()
        .unwrap_or_else(|| task["progress_percent"].as_i64().unwrap_or(0))
        .clamp(0, 100);
    let progress = if to == "submitted" {
        progress.max(1)
    } else {
        progress
    };
    let attachment = match resolve_attachment(&body, &user, "task").await {
        Ok(v) => v,
        Err(r) => return r,
    };
    let (old_name, old_path, old_mime, old_size) = repo::task_evidence(id).await;
    let (evidence_name, evidence_path, evidence_mime, evidence_size) = match &attachment {
        Some(a) => (
            Some(a.name.as_str()),
            Some(a.path.as_str()),
            Some(a.mime.as_str()),
            Some(a.size),
        ),
        None => (
            old_name.as_deref(),
            old_path.as_deref(),
            old_mime.as_deref(),
            old_size,
        ),
    };
    repo::update_task(
        id,
        &repo::TaskUpdate {
            status: to,
            progress_percent: progress,
            evidence_name,
            evidence_path,
            evidence_mime,
            evidence_size,
            completed_at: task["completed_at"].as_str().map(str::to_string),
            reviewed_by: task["reviewed_by"].as_i64(),
            reviewed_at: task["reviewed_at"].as_str().map(str::to_string),
            review_note: task["review_note"].as_str(),
            rating: task["rating"].as_i64(),
        },
    )
    .await;
    if to == "submitted" {
        if let Some(assigner) = task["assigned_by"].as_i64() {
            if assigner != uid(&user) {
                db::notify(
                    assigner,
                    "Tugas dikumpulkan",
                    &format!(
                        "{} mengumpulkan tugas: {}",
                        user["name"].as_str().unwrap_or("Karyawan"),
                        task["title"].as_str().unwrap_or_default()
                    ),
                    "approval",
                )
                .await;
            }
        }
    }
    secure_resp(
        &request,
        200,
        json!({
            "message": "Status tugas diperbarui.",
            "task": repo::task_json(id).await,
        }),
    )
}

/// POST /api/tasks/{id}/review {decision: approve|revision, rating?, note?}
pub async fn tasks_review(request: Request) -> Response {
    let user = match require_approver(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let Some(id) = path_id(&request, 2) else {
        return not_found("Tugas tidak ditemukan.");
    };
    let task = repo::task_json(id).await;
    if task.is_null() {
        return not_found("Tugas tidak ditemukan.");
    }
    let is_assigner = task["assigned_by"].as_i64() == Some(uid(&user));
    let assignee_ok = match task["assignee_id"].as_i64() {
        Some(assignee_id) => can_decide_for(&user, assignee_id).await,
        None => role_of(&user).can_approve_any(),
    };
    if !is_assigner && !assignee_ok {
        return forbidden("Hanya pemberi tugas/atasan karyawan yang boleh menilai tugas ini.");
    }
    if task["status"].as_str() != Some("submitted") {
        return conflict("Tugas belum dikumpulkan (submitted), belum bisa dinilai.");
    }
    let body = body_json(&request);
    let decision = match str_field(&body, "decision") {
        "" if request.path().ends_with("/approve") => "approve",
        "" if request.path().ends_with("/reject") => "revision",
        other => other,
    };
    let (to, audit_decision) = match decision {
        "approve" | "approved" | "done" | "disetujui" => ("done", "disetujui"),
        "revision" | "revise" | "reject" | "ditolak" => ("revision", "ditolak"),
        _ => return validation("Keputusan harus approve atau revision."),
    };
    let rating = body["rating"].as_i64().filter(|v| (1..=5).contains(v));
    if body.get("rating").is_some() && rating.is_none() {
        return validation("Rating harus 1 sampai 5.");
    }
    let note = str_field(&body, "note");
    if note.chars().count() > 1000 {
        return validation("Catatan review maksimal 1000 karakter.");
    }
    let now = clock::now_utc_string();
    let (evidence_name, evidence_path, evidence_mime, evidence_size) =
        repo::task_evidence(id).await;
    repo::update_task(
        id,
        &repo::TaskUpdate {
            status: to,
            progress_percent: if to == "done" {
                100
            } else {
                task["progress_percent"].as_i64().unwrap_or(0)
            },
            evidence_name: evidence_name.as_deref(),
            evidence_path: evidence_path.as_deref(),
            evidence_mime: evidence_mime.as_deref(),
            evidence_size,
            completed_at: if to == "done" {
                Some(now.clone())
            } else {
                None
            },
            reviewed_by: Some(uid(&user)),
            reviewed_at: Some(now),
            review_note: Some(note),
            rating,
        },
    )
    .await;
    audit(
        &user,
        "task.review",
        "task",
        Some(id),
        audit_decision,
        note,
        json!({"rating": rating}),
    )
    .await;
    if let Some(assignee_id) = task["assignee_id"].as_i64() {
        let label = decision_label(
            audit_decision,
            user["name"].as_str().unwrap_or_default(),
            user["position"].as_str().unwrap_or_default(),
        );
        db::notify(
            assignee_id,
            if to == "done" {
                "Tugas selesai dinilai"
            } else {
                "Tugas perlu revisi"
            },
            &format!(
                "{label}. Tugas: {}",
                task["title"].as_str().unwrap_or_default()
            ),
            "approval",
        )
        .await;
    }
    secure_resp(
        &request,
        200,
        json!({
            "message": if to == "done" { "Tugas dinyatakan selesai." } else { "Tugas dikembalikan untuk revisi." },
            "task": repo::task_json(id).await,
        }),
    )
}

/// Status awal laporan progress: in_progress (berjalan, belum
/// minta review) atau submitted (menunggu review; alias
/// pending). Status dinilai tidak bisa dilompati saat create.
fn progress_initial_status(body: &Value) -> Result<&'static str, Response> {
    match opt_str_field(body, "status") {
        None | Some("submitted" | "pending") => Ok("submitted"),
        Some("in_progress") => Ok("in_progress"),
        Some(_) => Err(validation(
            "Status awal progress harus in_progress atau submitted; disetujui/ditolak lewat review.",
        )),
    }
}

/// Pelapor progress: diri sendiri, atau owner/HR mencatat atas
/// nama pelapor terpilih (audit membedakan aktor vs pelapor).
fn progress_reporter_id(body: &Value, user: &Value) -> Result<i64, Response> {
    let mut selected = None;
    for key in ["user_id", "reporter_id", "employee_id"] {
        if let Some(id) = body[key].as_i64() {
            if selected.is_some_and(|v| v != id) {
                return Err(validation("Pelapor progress tidak konsisten."));
            }
            selected = Some(id);
        }
    }
    match selected {
        None => Ok(uid(user)),
        Some(id) if id == uid(user) || role_of(user).is_admin_like() => Ok(id),
        Some(_) => Err(forbidden(
            "Hanya owner/HR yang boleh mencatat progress atas nama karyawan lain.",
        )),
    }
}

/// POST /api/tasks/{id}/progress {progress_percent, note, attachment?}
pub async fn tasks_progress_create(request: Request) -> Response {
    let user = match require_auth(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    // Rute kanonik /api/tasks/{id}/progress maupun generik
    // dashboard /api/hr/progress {task_id}.
    let body_early = body_json(&request);
    let Some(id) = path_id(&request, 2)
        .filter(|id| *id > 0)
        .or_else(|| body_early["task_id"].as_i64())
    else {
        return not_found("Tugas tidak ditemukan.");
    };
    let task = repo::task_json(id).await;
    if task.is_null() || !task_visible_async(&user, &task).await {
        // Owner/HR mencatat atas nama pelapor tetap boleh
        // walau tugas bukan miliknya (admin_like lolos
        // task_visible_to, jadi ini hanya non-admin).
        return not_found("Tugas tidak ditemukan.");
    }
    if ["done", "cancelled"].contains(&task["status"].as_str().unwrap_or_default()) {
        return conflict("Tugas sudah selesai/dibatalkan, laporan progress ditutup.");
    }
    let body = body_json(&request);
    // Pelapor = penerima tugas / anggota divisi tugas.
    // Owner/HR boleh mencatat atas nama pelapor valid itu;
    // atasan lain menilai, bukan membuatkan laporan.
    let reporter_id = match progress_reporter_id(&body, &user) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let reporter = match ensure_approved_user(reporter_id, "Pelapor progress").await {
        Ok(v) => v,
        Err(r) => return r,
    };
    let reporter_is_assignee = task["assignee_id"].as_i64() == Some(reporter_id);
    let reporter_is_division_member = task["division_id"].as_i64().is_some()
        && task["division_id"].as_i64() == reporter["division_id"].as_i64()
        && (task["assignee_id"].is_null() || reporter_is_assignee);
    if !reporter_is_assignee && !reporter_is_division_member {
        return forbidden("Pelapor progress harus penerima tugas atau anggota divisi tugas ini.");
    }
    if reporter_id == uid(&user)
        && !reporter_is_assignee
        && !reporter_is_division_member
        && !role_of(&user).can_approve_any()
    {
        return forbidden("Laporan progress hanya boleh dibuat penerima tugasnya.");
    }
    let report_status = match progress_initial_status(&body) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let Some(progress) = body["progress_percent"]
        .as_i64()
        .or_else(|| body["percent"].as_i64())
        .filter(|v| (0..=100).contains(v))
    else {
        return validation("progress_percent wajib 0 sampai 100.");
    };
    let note = match str_field(&body, "note") {
        "" => match str_field(&body, "description") {
            "" => str_field(&body, "result"),
            other => other,
        },
        other => other,
    };
    if note.is_empty() || note.chars().count() > 2000 {
        return validation("Catatan progress wajib diisi (maks 2000 karakter).");
    }
    let result = match str_field(&body, "result") {
        "" => note,
        other => other,
    };
    if result.chars().count() > 2000 {
        return validation("Hasil progress maksimal 2000 karakter.");
    }
    let report_date =
        match opt_str_field(&body, "date").or_else(|| opt_str_field(&body, "report_date")) {
            Some(value) if clock::valid_date(value) => Some(value.to_string()),
            Some(_) => return validation("Tanggal laporan progress tidak valid (YYYY-MM-DD)."),
            None => Some(clock::now_wib().0),
        };
    let attachment = match resolve_attachment(&body, &user, "progress").await {
        Ok(v) => v,
        Err(r) => return r,
    };
    let report_id = repo::insert_progress(&repo::NewProgress {
        task_id: id,
        user_id: reporter_id,
        progress_percent: progress,
        note,
        result,
        report_date: report_date.as_deref(),
        evidence_name: attachment.as_ref().map(|a| a.name.as_str()),
        evidence_path: attachment.as_ref().map(|a| a.path.as_str()),
        evidence_mime: attachment.as_ref().map(|a| a.mime.as_str()),
        evidence_size: attachment.as_ref().map(|a| a.size),
    })
    .await;
    let Some(report_id) = report_id else {
        return err_code(500, "server_error", "Laporan progress gagal disimpan.");
    };
    if report_status != "submitted" {
        repo::set_progress_status(report_id, report_status).await;
    }
    audit(
        &user,
        "progress.create",
        "task_progress",
        Some(report_id),
        report_status,
        "",
        json!({
            "task_id": id, "reporter_id": reporter_id,
            "actor_id": uid(&user), "progress_percent": progress,
        }),
    )
    .await;
    // Cerminkan ke tugas mengikuti status laporan eksplisit.
    let to = if progress >= 100 || report_status == "submitted" {
        "submitted"
    } else {
        "in_progress"
    };
    let (old_name, old_path, old_mime, old_size) = repo::task_evidence(id).await;
    repo::update_task(
        id,
        &repo::TaskUpdate {
            status: to,
            progress_percent: progress,
            evidence_name: attachment
                .as_ref()
                .map(|a| a.name.as_str())
                .or(old_name.as_deref()),
            evidence_path: attachment
                .as_ref()
                .map(|a| a.path.as_str())
                .or(old_path.as_deref()),
            evidence_mime: attachment
                .as_ref()
                .map(|a| a.mime.as_str())
                .or(old_mime.as_deref()),
            evidence_size: attachment.as_ref().map(|a| a.size).or(old_size),
            completed_at: task["completed_at"].as_str().map(str::to_string),
            reviewed_by: task["reviewed_by"].as_i64(),
            reviewed_at: task["reviewed_at"].as_str().map(str::to_string),
            review_note: task["review_note"].as_str(),
            rating: task["rating"].as_i64(),
        },
    )
    .await;
    if let Some(assigner) = task["assigned_by"].as_i64() {
        if assigner != uid(&user) && assigner != reporter_id {
            db::notify(
                assigner,
                "Laporan progress tugas",
                &format!(
                    "{} melaporkan progress {progress}%: {}",
                    reporter["name"].as_str().unwrap_or("Karyawan"),
                    task["title"].as_str().unwrap_or_default()
                ),
                "approval",
            )
            .await;
        }
    }
    if reporter_id != uid(&user) {
        db::notify(
            reporter_id,
            "Progress dicatat atas namamu",
            &format!(
                "Progress {progress}% tugas {} dicatat oleh {}.",
                task["title"].as_str().unwrap_or_default(),
                user["name"].as_str().unwrap_or("HR")
            ),
            "approval",
        )
        .await;
    }
    secure_resp(
        &request,
        201,
        json!({
            "message": "Laporan progress terkirim.",
            "progress_report": repo::progress_json(report_id).await,
            "task": repo::task_json(id).await,
        }),
    )
}

pub async fn tasks_progress_list(request: Request) -> Response {
    let user = match require_auth(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let Some(id) = path_id(&request, 2) else {
        return not_found("Tugas tidak ditemukan.");
    };
    let task = repo::task_json(id).await;
    if task.is_null() || !task_visible_async(&user, &task).await {
        return not_found("Tugas tidak ditemukan.");
    }
    secure_resp(
        &request,
        200,
        json!({
            "progress_reports": repo::progress_list(id).await,
        }),
    )
}

/// POST /api/task-progress/{id}/review {decision, rating?, note?}
pub async fn task_progress_review(request: Request) -> Response {
    let user = match require_approver(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let Some(id) = path_id(&request, 2) else {
        return not_found("Laporan progress tidak ditemukan.");
    };
    let report = repo::progress_json(id).await;
    if report.is_null() {
        return not_found("Laporan progress tidak ditemukan.");
    }
    let task = repo::task_json(report["task_id"].as_i64().unwrap_or_default()).await;
    let is_assigner = task["assigned_by"].as_i64() == Some(uid(&user));
    let owner_id = report["user_id"].as_i64().unwrap_or_default();
    if !is_assigner && !can_decide_for(&user, owner_id).await {
        return forbidden("Hanya pemberi tugas/atasan karyawan yang boleh menilai laporan ini.");
    }
    let body = body_json(&request);
    let decision = match str_field(&body, "decision") {
        "" if request.path().ends_with("/approve") => "approve",
        "" if request.path().ends_with("/reject") => "revision",
        other => other,
    };
    let (status, audit_decision) = match decision {
        "approve" | "approved" | "disetujui" => ("disetujui", "disetujui"),
        "revision" | "reject" | "ditolak" => ("ditolak", "ditolak"),
        _ => return validation("Keputusan harus approve atau revision."),
    };
    let rating = body["rating"].as_i64().filter(|v| (1..=5).contains(v));
    if body.get("rating").is_some() && rating.is_none() {
        return validation("Rating harus 1 sampai 5.");
    }
    let note = str_field(&body, "note");
    if note.chars().count() > 1000 {
        return validation("Catatan review maksimal 1000 karakter.");
    }
    if repo::review_progress(id, status, uid(&user), note, rating).await == 0 {
        return err_code(
            409,
            "already_reviewed",
            "Laporan progress ini sudah dinilai sebelumnya.",
        );
    }
    audit(
        &user,
        "task_progress.review",
        "task_progress",
        Some(id),
        audit_decision,
        note,
        json!({"task_id": report["task_id"], "rating": rating}),
    )
    .await;
    secure_resp(
        &request,
        200,
        json!({
            "message": "Laporan progress dinilai.",
            "progress_report": repo::progress_json(id).await,
        }),
    )
}

// ---------- Pengumuman ----------

pub async fn announcements_list(request: Request) -> Response {
    let user = match require_auth(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let (today, _, _) = clock::now_wib();
    secure_resp(
        &request,
        200,
        json!({
            "announcements": repo::announcements_for(
                user["division_id"].as_i64(),
                user["office_id"].as_i64(),
                role_of(&user).is_admin_like(),
                &today,
            )
            .await,
        }),
    )
}

/// Notifikasi audiens saat pengumuman benar-benar terbit dan
/// jadwalnya sudah tiba (pembuat tidak menotifikasi diri).
pub async fn notify_announcement_published(item: &Value, actor_id: i64) {
    if item["status"].as_str() != Some("published") {
        return;
    }
    let now = format!("{} 23:59:59", clock::now_wib().0);
    if item["published_at"]
        .as_str()
        .is_some_and(|value| value > now.as_str())
    {
        return;
    }
    if item["expires_at"]
        .as_str()
        .is_some_and(|value| &value[..10.min(value.len())] < clock::now_wib().0.as_str())
    {
        return;
    }
    let recipients = match (
        item["audience"].as_str().unwrap_or("all"),
        item["division_id"].as_i64(),
        item["office_id"].as_i64(),
    ) {
        ("division", Some(division_id), _) => repo::division_member_ids(division_id).await,
        ("office", _, Some(office_id)) => {
            crate::repositories::offices::office_member_ids(office_id).await
        }
        _ => users::all_user_ids().await,
    };
    let recipients: Vec<i64> = recipients
        .into_iter()
        .filter(|id| *id != actor_id)
        .collect();
    let title = item["title"].as_str().unwrap_or("Pengumuman baru");
    let text = item["body"].as_str().unwrap_or_default();
    if notif_repo::insert_notifications(&recipients, title, text, "system").await {
        push::dispatch(recipients, title, text, "system");
    }
}

pub async fn announcements_create(request: Request) -> Response {
    let user = match require_manager(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let body = body_json(&request);
    let title = str_field(&body, "title");
    let text = match str_field(&body, "body") {
        "" => str_field(&body, "description"),
        other => other,
    };
    if title.is_empty()
        || title.chars().count() > 200
        || text.is_empty()
        || text.chars().count() > 10000
    {
        return validation(
            "Judul (maks 200) dan isi pengumuman (maks 10000 karakter) wajib diisi.",
        );
    }
    // Audiens eksplisit dihormati: all | division | office,
    // alias kontrak audience_type + audience_id. Tanpa audiens,
    // division_id/office_id menentukan; audiens kantor TIDAK
    // lagi jatuh menjadi semua karyawan.
    let audience_type =
        opt_str_field(&body, "audience_type").or_else(|| opt_str_field(&body, "audience"));
    let audience_id = body["audience_id"].as_i64();
    let division_id = body["division_id"].as_i64().or_else(|| {
        (audience_type == Some("division"))
            .then_some(audience_id)
            .flatten()
    });
    let office_id = body["office_id"].as_i64().or_else(|| {
        (audience_type == Some("office"))
            .then_some(audience_id)
            .flatten()
    });
    let audience = match audience_type {
        Some(value) if valid_audience(value) => value,
        Some(_) => return validation("Audiens harus all, division, atau office."),
        None if division_id.is_some() => "division",
        None if office_id.is_some() => "office",
        None => "all",
    };
    let (division_id, office_id) = match audience {
        "division" => {
            let Some(division_id) = division_id else {
                return validation("Pengumuman divisi wajib memilih division_id.");
            };
            if !repo::division_exists(division_id).await {
                return validation("Divisi tujuan pengumuman tidak ditemukan.");
            }
            // Manager hanya divisinya/divisi yang ia pimpin.
            let leads = repo::division_supervisor_id(division_id).await == Some(uid(&user));
            if !role_of(&user).is_admin_like()
                && !leads
                && user["division_id"].as_i64() != Some(division_id)
            {
                return forbidden("Kamu hanya boleh mengumumkan ke divisimu sendiri.");
            }
            (Some(division_id), None)
        }
        "office" => {
            let Some(office_id) = office_id else {
                return validation("Pengumuman kantor wajib memilih office_id.");
            };
            if !crate::repositories::offices::office_exists(office_id).await {
                return validation("Kantor tujuan pengumuman tidak ditemukan.");
            }
            if !role_of(&user).is_admin_like() && user["office_id"].as_i64() != Some(office_id) {
                return forbidden("Kamu hanya boleh mengumumkan ke kantormu sendiri.");
            }
            (None, Some(office_id))
        }
        _ => {
            if !role_of(&user).is_admin_like() {
                return forbidden("Pengumuman semua karyawan hanya owner/HR.");
            }
            (None, None)
        }
    };
    // Jadwal terbit: publish_at/published_at/scheduled_at
    // (Android) konsisten; kedaluwarsa tanggal atau datetime
    // dashboard dinormalisasi (tanggal saja = akhir hari itu
    // secara semantik presenter membandingkan tanggal).
    let publish_at = match datetime_alias_input(
        &body,
        &["publish_at", "published_at", "scheduled_at"],
        "Tanggal terbit pengumuman",
    ) {
        Ok(Some(value)) => value,
        Ok(None) => None,
        Err(r) => return r,
    };
    let expires_at = match datetime_alias_input(
        &body,
        &["expires_at", "expiry_at", "valid_until"],
        "Tanggal kedaluwarsa pengumuman",
    ) {
        Ok(Some(value)) => value,
        Ok(None) => None,
        Err(r) => return r,
    };
    if let (Some(publish_at), Some(expires_at)) = (&publish_at, &expires_at) {
        // Bandingkan datetime penuh; tanggal saja kedaluwarsa
        // berarti berlaku sampai akhir tanggal itu.
        let expiry_cmp = if expires_at.len() == 10 {
            format!("{expires_at} 23:59:59")
        } else {
            expires_at.clone()
        };
        let publish_cmp = if publish_at.len() == 10 {
            format!("{publish_at} 00:00:00")
        } else {
            publish_at.clone()
        };
        if expiry_cmp < publish_cmp {
            return validation("Tanggal kedaluwarsa tidak boleh sebelum tanggal terbit.");
        }
    }
    let priority = opt_str_field(&body, "priority").unwrap_or("normal");
    if !valid_priority(priority) {
        return validation("Prioritas harus low, normal, high, atau urgent.");
    }
    let status = opt_str_field(&body, "status").unwrap_or("published");
    if !["draft", "published", "archived"].contains(&status) {
        return validation("Status pengumuman harus draft, published, atau archived.");
    }
    let attachment = match resolve_attachment(&body, &user, "announcement").await {
        Ok(v) => v,
        Err(r) => return r,
    };
    match repo::insert_announcement(&repo::NewAnnouncement {
        title,
        body: text,
        audience,
        division_id,
        office_id,
        created_by: uid(&user),
        pinned: body["pinned"].as_bool().unwrap_or(false),
        status,
        priority,
        publish_at: publish_at.as_deref(),
        expires_at: expires_at.as_deref(),
    })
    .await
    {
        Some(id) => {
            store_resolved("announcements", id, &attachment).await;
            audit(
                &user,
                "announcement.create",
                "announcement",
                Some(id),
                "",
                "",
                json!({
                    "audience": audience, "division_id": division_id,
                    "office_id": office_id, "title": title,
                }),
            )
            .await;
            // Notifikasi hanya ke audiens yang benar.
            let recipients = match (audience, division_id, office_id) {
                ("division", Some(division_id), _) => repo::division_member_ids(division_id).await,
                ("office", _, Some(office_id)) => {
                    crate::repositories::offices::office_member_ids(office_id).await
                }
                _ => users::all_user_ids().await,
            };
            let recipients: Vec<i64> = recipients
                .into_iter()
                .filter(|id| *id != uid(&user))
                .collect();
            let already_published = publish_at
                .as_deref()
                .is_none_or(|value| value <= format!("{} 23:59:59", clock::now_wib().0).as_str());
            if status == "published"
                && already_published
                && notif_repo::insert_notifications(&recipients, title, text, "system").await
            {
                push::dispatch(recipients, title, text, "system");
            }
            secure_resp(
                &request,
                201,
                json!({
                    "message": if status == "published" {
                        "Pengumuman diterbitkan."
                    } else {
                        "Pengumuman disimpan sebagai draf/arsip."
                    },
                    "announcement": repo::announcement_json(id).await,
                }),
            )
        }
        None => {
            discard_resolved(&attachment);
            err_code(500, "server_error", "Pengumuman gagal disimpan.")
        }
    }
}

pub async fn announcements_delete(request: Request) -> Response {
    let user = match require_manager(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let Some(id) = path_id(&request, 2) else {
        return not_found("Pengumuman tidak ditemukan.");
    };
    let current = repo::announcement_json(id).await;
    if current.is_null() {
        return not_found("Pengumuman tidak ditemukan.");
    }
    if !role_of(&user).is_admin_like() && current["created_by"].as_i64() != Some(uid(&user)) {
        return forbidden("Hanya pembuat atau owner/HR yang boleh menghapus pengumuman ini.");
    }
    if repo::delete_announcement(id).await == 0 {
        return not_found("Pengumuman tidak ditemukan.");
    }
    audit(
        &user,
        "announcement.delete",
        "announcement",
        Some(id),
        "",
        "",
        json!({}),
    )
    .await;
    secure_resp(&request, 200, json!({"message": "Pengumuman dihapus."}))
}

// ---------- Dokumen karyawan ----------

pub async fn documents_list(request: Request) -> Response {
    let user = match require_auth(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    secure_resp(
        &request,
        200,
        json!({
            "documents": repo::documents_for_user(uid(&user), true).await,
        }),
    )
}

/// GET /api/admin/employees/{id}/documents (owner/HR)
pub async fn documents_admin_list(request: Request) -> Response {
    if let Err(r) = require_admin_like(&request).await {
        return r;
    }
    let Some(employee_id) = path_id(&request, 3) else {
        return not_found("Karyawan tidak ditemukan.");
    };
    secure_resp(
        &request,
        200,
        json!({
            "documents": repo::documents_for_user(employee_id, false).await,
        }),
    )
}

/// POST /api/documents {title, category, owner_id?/user_id?,
/// description?, effective_at?, expires_at?, visibility?,
/// attachment_url|attachment_base64}
/// Tanpa owner = dokumen sendiri; owner lain hanya owner/HR.
/// Berkas disimpan privat, unduh wajib token + pemilik/admin
/// (atau visibilitas company untuk semua karyawan).
pub async fn documents_create(request: Request) -> Response {
    let user = match require_auth(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let body = body_json(&request);
    // Pemilik: diri sendiri, atau owner/HR untuk karyawan
    // approved terpilih. ID pemilik asing ditolak, bukan
    // diabaikan.
    let owner_id = match resolve_owner_id(&body, &user) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let owner = match ensure_approved_user(owner_id, "Karyawan pemilik dokumen").await {
        Ok(v) => v,
        Err(r) => return r,
    };
    let title = str_field(&body, "title");
    if title.is_empty() || title.chars().count() > 200 {
        return validation("Judul dokumen wajib diisi (maks 200 karakter).");
    }
    let category = match category_input(&body, "documents", None) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let description = str_field(&body, "description");
    if description.chars().count() > 5000 {
        return validation("Deskripsi dokumen maksimal 5000 karakter.");
    }
    // Masa berlaku granularitas tanggal: alias valid_from /
    // effective_date / effective_at / issued_at dan
    // expires_at / valid_until wajib konsisten bila bersamaan.
    let effective_at = match datetime_alias_input(
        &body,
        &["valid_from", "effective_date", "effective_at", "issued_at"],
        "Tanggal berlaku dokumen",
    ) {
        Ok(Some(value)) => value.map(|v| v[..10].to_string()),
        Ok(None) => None,
        Err(r) => return r,
    };
    let expires_at = match datetime_alias_input(
        &body,
        &["expires_at", "valid_until", "valid_to"],
        "Tanggal kedaluwarsa dokumen",
    ) {
        Ok(Some(value)) => value.map(|v| v[..10].to_string()),
        Ok(None) => None,
        Err(r) => return r,
    };
    if matches!((&effective_at, &expires_at), (Some(a), Some(b)) if b < a) {
        return validation("Tanggal kedaluwarsa dokumen tidak boleh sebelum tanggal berlaku.");
    }
    let visibility = match visibility_input(&body, None) {
        Ok(v) => v,
        Err(r) => return r,
    };
    if visibility == "company" && !role_of(&user).can_manage_users() {
        return forbidden("Dokumen perusahaan hanya boleh diterbitkan owner/HR.");
    }
    // Snapshot divisi: pilihan eksplisit dashboard, atau divisi
    // pemilik saat dibuat. Dokumen tidak ikut berpindah divisi
    // saat pemilik pindah; visibilitas lain tidak menyimpan
    // divisi (division_id asing ditolak, bukan diabaikan).
    let explicit_division = body["division_id"].as_i64();
    if body.get("division_id").is_some_and(|v| !v.is_null()) && explicit_division.is_none() {
        return validation("Divisi dokumen tidak valid.");
    }
    let division_id = if visibility == "division" {
        let division_id = explicit_division.or_else(|| owner["division_id"].as_i64());
        let Some(division_id) = division_id else {
            return validation("Dokumen divisi wajib memilih divisi (pemilik belum punya divisi).");
        };
        if !repo::division_exists(division_id).await {
            return validation("Divisi dokumen tidak ditemukan.");
        }
        if !role_of(&user).is_admin_like() && owner["division_id"].as_i64() != Some(division_id) {
            return forbidden("Dokumen divisi hanya untuk divisi pemilik dokumen.");
        }
        Some(division_id)
    } else {
        if explicit_division.is_some() {
            return validation(
                "division_id hanya untuk visibilitas division; kosongkan untuk private/company.",
            );
        }
        None
    };
    // Berkas wajib: dokumen teks-saja tanpa berkas ditolak
    // jelas, tidak dibuatkan berkas teks diam-diam.
    let attachment = match resolve_attachment(&body, &user, "document").await {
        Ok(v) => v,
        Err(r) => return r,
    };
    let Some(attachment) = attachment else {
        return validation(
            "Berkas dokumen wajib diunggah (attachment_url hasil POST /api/uploads atau attachment_base64).",
        );
    };
    let bytes = if let Some(upload_id) = files::parse_upload_marker(&attachment.path) {
        let upload = repo::upload_json(upload_id).await;
        files::read_private_upload(
            "uploads",
            upload["stored_path"].as_str().unwrap_or_default(),
        )
    } else {
        files::read_upload("attachments", &attachment.path)
    };
    let Some(bytes) = bytes else {
        discard_resolved(&Some(attachment));
        return err_code(
            422,
            "attachment_invalid",
            "Berkas lampiran tidak ada di server.",
        );
    };
    let ext = attachment
        .name
        .rsplit('.')
        .next()
        .unwrap_or("bin")
        .to_lowercase();
    let mime = attachment.mime.clone();
    let display_name = attachment.name.clone();
    let Some(path) =
        files::save_private_upload("documents", &format!("user-{owner_id}"), &bytes, &ext)
    else {
        discard_resolved(&Some(attachment));
        return err_code(500, "server_error", "Dokumen gagal disimpan di server.");
    };
    match repo::insert_document(&repo::NewDocument {
        user_id: owner_id,
        title,
        category: &category,
        description,
        filename: &display_name,
        file_path: &path,
        mime: &mime,
        size_bytes: bytes.len() as i64,
        uploaded_by: uid(&user),
        effective_at: effective_at.as_deref(),
        expires_at: expires_at.as_deref(),
        visibility: &visibility,
    })
    .await
    {
        Some(id) => {
            repo::set_document_division(id, division_id).await;
            // Salinan publik base64 lama tidak dipertahankan
            // sesudah dokumen tersimpan privat.
            discard_resolved(&Some(attachment));
            audit(
                &user,
                "document.create",
                "document",
                Some(id),
                "",
                "",
                json!({
                    "owner_id": owner_id, "title": title,
                    "visibility": visibility, "division_id": division_id,
                }),
            )
            .await;
            secure_resp(
                &request,
                201,
                json!({
                    "message": "Dokumen tersimpan.",
                    "document": repo::document_json(id).await,
                }),
            )
        }
        None => {
            files::delete_private_upload("documents", &path);
            discard_resolved(&Some(attachment));
            err_code(500, "server_error", "Dokumen gagal disimpan.")
        }
    }
}

/// GET /api/documents/{id}/download — token + pemilik/owner/HR.
pub async fn documents_download(request: Request) -> Response {
    let user = match require_auth(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let Some(id) = path_id(&request, 2) else {
        return not_found("Dokumen tidak ditemukan.");
    };
    let document = repo::document_json(id).await;
    if document.is_null() {
        return not_found("Dokumen tidak ditemukan.");
    }
    let owner_id = document["user_id"].as_i64().unwrap_or_default();
    let company_visible = document["visibility"].as_str() == Some("company");
    let division_visible = document["visibility"].as_str() == Some("division")
        && document["division_id"].as_i64().is_some()
        && document["division_id"].as_i64() == user["division_id"].as_i64();
    if owner_id != uid(&user)
        && !role_of(&user).can_manage_users()
        && !company_visible
        && !division_visible
    {
        return forbidden(
            "Dokumen ini hanya bisa diunduh pemiliknya, anggota divisinya, atau owner/HR.",
        );
    }
    let file_path = repo::document_file_path(id).await.unwrap_or_default();
    let Some(bytes) = files::read_private_upload("documents", &file_path) else {
        return not_found("Berkas dokumen tidak ada di server.");
    };
    audit(
        &user,
        "document.download",
        "document",
        Some(id),
        "",
        "",
        json!({
            "owner_id": owner_id,
        }),
    )
    .await;
    let filename = document["filename"]
        .as_str()
        .unwrap_or("dokumen")
        .replace('"', "");
    let response = Response::new(bytes)
        .with_header(
            "content-type",
            document["mime"]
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

pub async fn documents_delete(request: Request) -> Response {
    let user = match require_auth(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let Some(id) = path_id(&request, 2) else {
        return not_found("Dokumen tidak ditemukan.");
    };
    let document = repo::document_json(id).await;
    if document.is_null() {
        return not_found("Dokumen tidak ditemukan.");
    }
    let owner_id = document["user_id"].as_i64().unwrap_or_default();
    if owner_id != uid(&user) && !role_of(&user).can_manage_users() {
        return forbidden("Dokumen ini hanya bisa dihapus pemiliknya atau owner/HR.");
    }
    let file_path = repo::document_file_path(id).await.unwrap_or_default();
    repo::delete_document(id).await;
    files::delete_private_upload("documents", &file_path);
    audit(
        &user,
        "document.delete",
        "document",
        Some(id),
        "",
        "",
        json!({
            "owner_id": owner_id,
        }),
    )
    .await;
    secure_resp(&request, 200, json!({"message": "Dokumen dihapus."}))
}

// ---------- Rute generik HR Android: /api/hr/{resource} ----------
// Android v0.2.0 memakai satu pola generik untuk semua menu HR.
// Dispatcher ini memetakan resource ke handler/repo kanonik yang
// sama (bukan data mock): daftar digabung milik sendiri + antrean
// persetujuan atasan, dengan flag can_approve per item.

/// Resource dari path generik `/api/hr/{resource}/...` maupun
/// kanonik `/api/{resource}/{id}` (detail/update v0.2.3).
/// Nama kanonik dipetakan ke resource generiknya.
fn hr_resource(request: &Request) -> String {
    let parts: Vec<&str> = request
        .path()
        .split('/')
        .filter(|part| !part.is_empty())
        .collect();
    let raw = if parts.get(1) == Some(&"hr") {
        parts.get(2).copied().unwrap_or_default()
    } else {
        parts.get(1).copied().unwrap_or_default()
    };
    match raw {
        "task-progress" => "progress".to_string(),
        "loans" => "asset-loans".to_string(),
        other => other.to_string(),
    }
}

/// Id dari path generik/kanonik: segmen numerik pertama sesudah
/// resource.
fn hr_path_id(request: &Request) -> Option<i64> {
    let parts: Vec<&str> = request
        .path()
        .split('/')
        .filter(|part| !part.is_empty())
        .collect();
    let start = if parts.get(1) == Some(&"hr") { 3 } else { 2 };
    parts
        .iter()
        .skip(start)
        .find_map(|part| part.parse::<i64>().ok())
}

async fn mark_can_approve(user: &Value, items: &mut [Value]) {
    for item in items.iter_mut() {
        let pending = matches!(
            item["status"].as_str(),
            Some("pending" | "menunggu" | "submitted")
        );
        let owner = item["user_id"]
            .as_i64()
            .or_else(|| item["owner_id"].as_i64())
            .or_else(|| item["assignee_id"].as_i64())
            .or_else(|| item["borrower_id"].as_i64())
            .unwrap_or_default();
        item["can_approve"] = json!(pending && can_decide_for(user, owner).await);
    }
}

/// GET /api/hr/{resource} -> {resource, items, meta}
/// Pagination sejati di repository (`repo::hr_list_page`):
/// visibilitas, filter status/action/search, COUNT total, dan
/// LIMIT/OFFSET semuanya di SQL — bukan potong di memori.
pub async fn hr_list(request: Request) -> Response {
    let user = match require_auth(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let resource = hr_resource(&request);
    let role = role_of(&user);
    let admin_like = role.is_admin_like();
    if resource == "audit" && !admin_like {
        return forbidden("Log audit hanya untuk owner/HR.");
    }
    let page = query_param(&request, "page")
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(1)
        .clamp(1, 1_000_000);
    let per_page = query_param(&request, "per_page")
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(50)
        .clamp(1, 200);
    let extra = [
        "actor_id",
        "entity_type",
        "date_from",
        "date_to",
        "user_id",
        "assignee_id",
        "division_id",
        "office_id",
        "priority",
        "task_id",
        "category",
        "borrower_id",
        "period",
    ]
    .into_iter()
    .filter_map(|param| {
        query_param(&request, param)
            .filter(|v| !v.is_empty())
            .map(|v| (param.to_string(), v))
    })
    .collect();
    let filter = repo::HrListFilter {
        resource: resource.clone(),
        status: query_param(&request, "status").filter(|v| !v.is_empty()),
        action: query_param(&request, "action").filter(|v| !v.is_empty()),
        search: query_param(&request, "search").filter(|v| !v.is_empty()),
        extra,
        page,
        per_page,
    };
    let scope = repo::HrListScope {
        user_id: uid(&user),
        division_id: user["division_id"].as_i64(),
        office_id: user["office_id"].as_i64(),
        // Manager/supervisor TIDAK melihat semua tugas/progress:
        // hanya diri, bawahan langsung, divisi yang dipimpin.
        led_division_id: if matches!(resource.as_str(), "tasks" | "progress") {
            led_division_id(&user).await
        } else {
            None
        },
        admin_like,
        can_approve: role.can_approve(),
        approve_any: role.can_approve_any(),
        is_manager: role == crate::domain::rbac::Role::Manager,
        today: clock::now_wib().0,
    };
    let Some(result) = repo::hr_list_page(&resource, &scope, &filter).await else {
        return not_found("Resource HR tidak dikenal.");
    };
    let total = result.total;
    let mut items = result.items;
    for item in items.iter_mut() {
        if item["title"].is_null() {
            item["title"] = json!(match resource.as_str() {
                "wfh" => format!(
                    "WFH {} s.d. {}",
                    item["start_date"].as_str().unwrap_or_default(),
                    item["end_date"].as_str().unwrap_or_default()
                ),
                "overtime-attendance" | "overtime-sessions" =>
                    format!("Absen lembur {}", item["date"].as_str().unwrap_or_default()),
                "overtime" => format!("Lembur {}", item["date"].as_str().unwrap_or_default()),
                "leave" => format!(
                    "{} {} s.d. {}",
                    item["type"].as_str().unwrap_or("Izin"),
                    item["start_date"].as_str().unwrap_or_default(),
                    item["end_date"].as_str().unwrap_or_default()
                ),
                "payslips" => format!("Slip gaji {}", item["period"].as_str().unwrap_or_default()),
                "divisions" | "assets" => {
                    item["name"].as_str().unwrap_or_default().to_string()
                }
                "asset-loans" => format!(
                    "Pinjaman {}",
                    item["asset_name"].as_str().unwrap_or_default()
                ),
                _ => item["name"].as_str().unwrap_or_default().to_string(),
            });
            if item["title"].as_str() == Some("") {
                if let Some(map) = item.as_object_mut() {
                    map.remove("title");
                }
            }
        }
    }
    mark_can_approve(&user, &mut items).await;
    // Workflow bertingkat: tahap alur + can_approve mengikuti giliran.
    let workflow_kind = match resource.as_str() {
        "wfh" => Some("wfh"),
        "reimbursements" => Some("reimbursement"),
        "overtime-attendance" | "overtime-sessions" => Some("overtime-session"),
        _ => None,
    };
    if let Some(kind) = workflow_kind {
        crate::application::workflow::enrich_items(kind, &user, &mut items).await;
    }
    if resource == "payslips" && admin_like {
        for item in items.iter_mut() {
            if item["status"].as_str() == Some("published") {
                item["status"] = json!("issued");
            }
        }
    }
    secure_resp(
        &request,
        200,
        json!({
            "resource": resource,
            "items": items,
            "data": items,
            "meta": {
                "total": total, "page": page, "per_page": per_page,
                "total_pages": repo::total_pages(total, per_page),
            },
        }),
    )
}

/// POST /api/hr/{resource} -> handler kanonik resource tersebut.
pub async fn hr_create(request: Request) -> Response {
    let resource = hr_resource(&request);
    match resource.as_str() {
        "wfh" => wfh_create(request).await,
        "tasks" => tasks_create(request).await,
        "progress" => hr_progress_create(request).await,
        "announcements" => announcements_create(request).await,
        "documents" => documents_create(request).await,
        "reimbursements" => super::v020_hr::reimbursements_create(request).await,
        "assets" => super::v020_hr::assets_create(request).await,
        "surveys" => super::v020_hr::surveys_create(request).await,
        "survey-responses" => super::v020_hr::surveys_respond(request).await,
        "overtime-attendance" | "overtime" => super::handlers::create_overtime(request).await,
        "leave" => super::handlers::create_leave(request).await,
        "overtime-sessions" => super::v020_hr::overtime_session_start(request).await,
        "asset-loans" => super::v020_hr::assets_borrow(request).await,
        "divisions" => divisions_create(request).await,
        "payslips" => super::v020_hr::payslips_admin_create(request).await,
        _ => not_found("Resource HR tidak dikenal."),
    }
}

/// Progress generik tanpa task_id: buat tugas diri sendiri dari
/// judul laporan lalu catat progressnya, agar laporan tetap
/// terhubung tugas nyata dan bisa dinilai atasan.
async fn hr_progress_create(request: Request) -> Response {
    let body = body_json(&request);
    if body["task_id"].as_i64().is_some() {
        return tasks_progress_create(request).await;
    }
    let user = match require_auth(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let reporter_id = match progress_reporter_id(&body, &user) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let reporter = match ensure_approved_user(reporter_id, "Pelapor progress").await {
        Ok(v) => v,
        Err(r) => return r,
    };
    let report_status = match progress_initial_status(&body) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let title = str_field(&body, "title");
    if title.is_empty() || title.chars().count() > 200 {
        return validation("Judul progress wajib diisi (maks 200 karakter).");
    }
    let Some(progress) = body["progress_percent"]
        .as_i64()
        .or_else(|| body["percent"].as_i64())
        .filter(|v| (0..=100).contains(v))
    else {
        return validation("progress_percent wajib 0 sampai 100.");
    };
    let note = match str_field(&body, "note") {
        "" => match str_field(&body, "description") {
            "" => str_field(&body, "result"),
            other => other,
        },
        other => other,
    };
    let note = if note.is_empty() { title } else { note };
    if note.chars().count() > 2000 {
        return validation("Catatan progress maksimal 2000 karakter.");
    }
    let result = match str_field(&body, "result") {
        "" => note,
        other => other,
    };
    let report_date =
        match opt_str_field(&body, "date").or_else(|| opt_str_field(&body, "report_date")) {
            Some(value) if clock::valid_date(value) => Some(value.to_string()),
            Some(_) => return validation("Tanggal laporan progress tidak valid (YYYY-MM-DD)."),
            None => Some(clock::now_wib().0),
        };
    let attachment = match resolve_attachment(&body, &user, "progress").await {
        Ok(v) => v,
        Err(r) => return r,
    };
    let Some(task_id) = repo::insert_task(&repo::NewTask {
        title,
        description: str_field(&body, "description"),
        assigned_by: reporter["supervisor_id"]
            .as_i64()
            .unwrap_or_else(|| uid(&user)),
        assignee_id: Some(reporter_id),
        division_id: None,
        deadline: None,
        priority: "normal",
    })
    .await
    else {
        discard_resolved(&attachment);
        return err_code(500, "server_error", "Laporan progress gagal disimpan.");
    };
    let Some(report_id) = repo::insert_progress(&repo::NewProgress {
        task_id,
        user_id: reporter_id,
        progress_percent: progress,
        note,
        result,
        report_date: report_date.as_deref(),
        evidence_name: attachment.as_ref().map(|a| a.name.as_str()),
        evidence_path: attachment.as_ref().map(|a| a.path.as_str()),
        evidence_mime: attachment.as_ref().map(|a| a.mime.as_str()),
        evidence_size: attachment.as_ref().map(|a| a.size),
    })
    .await
    else {
        discard_resolved(&attachment);
        return err_code(500, "server_error", "Laporan progress gagal disimpan.");
    };
    if report_status != "submitted" {
        repo::set_progress_status(report_id, report_status).await;
    }
    audit(
        &user,
        "progress.create",
        "task_progress",
        Some(report_id),
        report_status,
        "",
        json!({
            "task_id": task_id, "reporter_id": reporter_id,
            "actor_id": uid(&user), "progress_percent": progress,
        }),
    )
    .await;
    repo::update_task(
        task_id,
        &repo::TaskUpdate {
            status: if progress >= 100 || report_status == "submitted" {
                "submitted"
            } else {
                "in_progress"
            },
            progress_percent: progress,
            evidence_name: attachment.as_ref().map(|a| a.name.as_str()),
            evidence_path: attachment.as_ref().map(|a| a.path.as_str()),
            evidence_mime: attachment.as_ref().map(|a| a.mime.as_str()),
            evidence_size: attachment.as_ref().map(|a| a.size),
            completed_at: None,
            reviewed_by: None,
            reviewed_at: None,
            review_note: None,
            rating: None,
        },
    )
    .await;
    if let Some(supervisor) = reporter["supervisor_id"].as_i64() {
        if supervisor != uid(&user) && supervisor != reporter_id {
            db::notify(
                supervisor,
                "Laporan progress pekerjaan",
                &format!(
                    "{} melaporkan progress {progress}%: {title}",
                    reporter["name"].as_str().unwrap_or("Karyawan")
                ),
                "approval",
            )
            .await;
        }
    }
    if reporter_id != uid(&user) {
        db::notify(
            reporter_id,
            "Progress dicatat atas namamu",
            &format!("Progress {progress}% {title} dicatat oleh HR/owner."),
            "approval",
        )
        .await;
    }
    secure_resp(
        &request,
        201,
        json!({
            "message": "Laporan progress terkirim.",
            "progress": repo::progress_json(report_id).await,
            "task": repo::task_json(task_id).await,
        }),
    )
}

/// GET /api/hr/{resource}/{id} dan detail kanonik
/// /api/{resource}/{id}: satu item dengan visibilitas sama
/// seperti daftar resource tersebut. Item presenter sudah
/// bersih (tanpa null/metadata mentah/path internal).
pub async fn hr_detail(request: Request) -> Response {
    let user = match require_auth(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let resource = hr_resource(&request);
    let Some(id) = hr_path_id(&request) else {
        return not_found("Data tidak ditemukan.");
    };
    let role = role_of(&user);
    let admin_like = role.is_admin_like();
    let (singular, item): (&str, Value) = match resource.as_str() {
        "tasks" => ("task", repo::task_json(id).await),
        "progress" => ("progress", repo::progress_json(id).await),
        "announcements" => ("announcement", repo::announcement_json(id).await),
        "documents" => ("document", repo::document_json(id).await),
        "reimbursements" => ("reimbursement", repo::reimbursement_json(id).await),
        "assets" => ("asset", repo::asset_json(id).await),
        "asset-loans" => (
            "asset_loan",
            repo::asset_loan_json(id, &clock::now_wib().0).await,
        ),
        "surveys" => ("survey", repo::survey_json(id).await),
        "wfh" => ("wfh", repo::wfh_json(id).await),
        "overtime-sessions" | "overtime-attendance" => {
            ("overtime_session", repo::overtime_session_json(id).await)
        }
        "leave" => (
            "leave",
            crate::repositories::leave_overtime::leave_json(id).await,
        ),
        "overtime" => {
            let item = crate::repositories::leave_overtime::overtime_json(id).await;
            (
                "overtime",
                if admin_like {
                    item
                } else {
                    crate::repositories::leave_overtime::strip_salary_snapshot(item)
                },
            )
        }
        "divisions" => ("division", repo::division_json(id).await),
        "payslips" => ("payslip", repo::payslip_json(id).await),
        _ => return not_found("Resource HR tidak dikenal."),
    };
    if item.is_null() {
        return not_found("Data tidak ditemukan.");
    }
    let owner_id = item["user_id"]
        .as_i64()
        .or_else(|| item["owner_id"].as_i64())
        .or_else(|| item["borrower_id"].as_i64())
        .unwrap_or_default();
    let allowed = match resource.as_str() {
        "tasks" => task_visible_async(&user, &item).await,
        "progress" => owner_id == uid(&user)
            || admin_like
            || can_decide_for(&user, owner_id).await
            || repo::task_json(item["task_id"].as_i64().unwrap_or_default()).await["assigned_by"]
                .as_i64()
                == Some(uid(&user)),
        "announcements" => {
            admin_like
                || (role.can_manage_content() && item["created_by"].as_i64() == Some(uid(&user)))
                || (item["status"].as_str() == Some("published")
                    && item["published_at"]
                        .as_str()
                        .is_none_or(|v| &v[..10.min(v.len())] <= clock::now_wib().0.as_str())
                    && item["expires_at"]
                        .as_str()
                        .is_none_or(|v| &v[..10.min(v.len())] >= clock::now_wib().0.as_str())
                    && match item["audience"].as_str().unwrap_or("all") {
                        "division" => item["division_id"].as_i64() == user["division_id"].as_i64(),
                        "office" => item["office_id"].as_i64() == user["office_id"].as_i64(),
                        _ => true,
                    })
        }
        "documents" => {
            owner_id == uid(&user)
                || admin_like
                || item["visibility"].as_str() == Some("company")
                || (item["visibility"].as_str() == Some("division")
                    && item["division_id"].as_i64().is_some()
                    && item["division_id"].as_i64() == user["division_id"].as_i64())
        }
        "assets" | "divisions" => true,
        "surveys" => {
            admin_like
                || (role.can_manage_content() && item["created_by"].as_i64() == Some(uid(&user)))
                || (item["status"].as_str() == Some("active")
                    && item["starts_at"]
                        .as_str()
                        .is_none_or(|v| v <= clock::now_wib().0.as_str())
                    && item["ends_at"]
                        .as_str()
                        .is_none_or(|v| v >= clock::now_wib().0.as_str()))
        }
        "payslips" => owner_id == uid(&user) || admin_like,
        _ => owner_id == uid(&user) || admin_like || can_decide_for(&user, owner_id).await,
    };
    if !allowed {
        return forbidden("Kamu tidak berhak melihat data ini.");
    }
    // Slip milik karyawan tetap terkunci di detail (wajah+PIN
    // lewat endpoint unlock); admin melihat penuh.
    let mut item = if resource == "payslips" && !admin_like {
        repo::payslip_locked_json(item.clone())
    } else {
        item
    };
    // Label nama+jabatan+NIK untuk owner/reviewer/assignee dll,
    // bukan ID mentah saja.
    repo::enrich_person_labels(std::slice::from_mut(&mut item)).await;
    let mut body = json!({
        "resource": resource,
        "item": item,
        "data": item,
    });
    body[singular] = item;
    secure_resp(&request, 200, body)
}

/// Keputusan lembur manual generik: RBAC sama can_decide_for
/// (supervisor bawahan langsung, manager divisi, owner/HR),
/// penjaga absensi terkait dan tulis pending-only sama seperti
/// approval kanonik.
async fn approval_manual_decide(request: Request, approve: bool) -> Response {
    let resource = hr_resource(&request);
    let is_leave = resource == "leave";
    let user = match require_approver(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let Some(id) = hr_path_id(&request) else {
        return not_found(if is_leave {
            "Pengajuan izin tidak ditemukan."
        } else {
            "Pengajuan lembur tidak ditemukan."
        });
    };
    let item = if is_leave {
        crate::repositories::leave_overtime::leave_json(id).await
    } else {
        crate::repositories::leave_overtime::overtime_json(id).await
    };
    if item.is_null() {
        return not_found(if is_leave {
            "Pengajuan izin tidak ditemukan."
        } else {
            "Pengajuan lembur tidak ditemukan."
        });
    }
    let owner_id = item["user_id"].as_i64().unwrap_or_default();
    if !can_decide_for(&user, owner_id).await {
        return forbidden(if is_leave {
            "Kamu hanya boleh memutuskan izin bawahan langsung/anggota divisimu."
        } else {
            "Kamu hanya boleh memutuskan lembur bawahan langsung/anggota divisimu."
        });
    }
    if item["status"].as_str() != Some("pending") {
        return err_code(
            409,
            "already_reviewed",
            "Pengajuan ini sudah diputuskan sebelumnya.",
        );
    }
    match if is_leave {
        None
    } else {
        crate::repositories::approvals::overtime_attendance_status(id).await
    }
    .as_deref()
    {
        Some("pending") => {
            return err_code(
                409,
                "attendance_pending",
                "Absensi luar jam terkait masih menunggu persetujuan. Putuskan absensinya dulu.",
            );
        }
        Some("rejected") => {
            return err_code(
                409,
                "attendance_rejected",
                "Absensi terkait sudah ditolak, lemburnya tidak bisa diputuskan.",
            );
        }
        _ => {}
    }
    let body = body_json(&request);
    let note = str_field(&body, "note");
    if note.chars().count() > 1000 {
        return validation("Catatan keputusan maksimal 1000 karakter.");
    }
    let status = if approve { "disetujui" } else { "ditolak" };
    if crate::repositories::approvals::apply_review(
        if is_leave {
            crate::domain::approval::ApprovalKind::Leave
        } else {
            crate::domain::approval::ApprovalKind::Overtime
        },
        id,
        status,
        uid(&user),
        note,
    )
    .await
        == 0
    {
        return err_code(
            409,
            "already_reviewed",
            "Pengajuan ini sudah diputuskan sebelumnya.",
        );
    }
    audit(
        &user,
        if is_leave {
            "approval.leave"
        } else {
            "approval.overtime"
        },
        if is_leave { "leave" } else { "overtime" },
        Some(id),
        status,
        note,
        json!({"owner_id": owner_id, "status": status}),
    )
    .await;
    let label = decision_label(
        status,
        user["name"].as_str().unwrap_or_default(),
        user["position"].as_str().unwrap_or_default(),
    );
    db::notify(
        owner_id,
        &format!("{} {status}", if is_leave { "Izin/cuti" } else { "Lembur" }),
        &format!(
            "{label}. Pengajuan {} kamu {status}.",
            if is_leave { "izin/cuti" } else { "lembur" }
        ),
        if is_leave { "leave" } else { "overtime" },
    )
    .await;
    let item = if is_leave {
        crate::repositories::leave_overtime::leave_json(id).await
    } else {
        let item = crate::repositories::leave_overtime::overtime_json(id).await;
        if role_of(&user).is_admin_like() {
            item
        } else {
            crate::repositories::leave_overtime::strip_salary_snapshot(item)
        }
    };
    let mut response = json!({
        "message": format!(
            "{} {status}. {label}.",
            if is_leave { "Izin/cuti" } else { "Lembur" }
        ),
        "item": item,
    });
    response[if is_leave { "leave" } else { "overtime" }] = item;
    secure_resp(&request, 200, response)
}

/// POST /api/hr/{resource}/{id}/approve|reject
pub async fn hr_decide(request: Request) -> Response {
    let resource = hr_resource(&request);
    let approve = request.path().ends_with("/approve");
    match (resource.as_str(), approve) {
        ("wfh", true) => wfh_approve(request).await,
        ("wfh", false) => wfh_reject(request).await,
        ("tasks", _) => tasks_review(request).await,
        ("progress", _) => task_progress_review(request).await,
        ("reimbursements", true) => super::v020_hr::reimbursements_approve(request).await,
        ("reimbursements", false) => super::v020_hr::reimbursements_reject(request).await,
        ("overtime-attendance" | "overtime-sessions", true) => {
            super::v020_hr::overtime_session_approve(request).await
        }
        ("overtime-attendance" | "overtime-sessions", false) => {
            super::v020_hr::overtime_session_reject(request).await
        }
        ("overtime" | "leave", approve) => approval_manual_decide(request, approve).await,
        (
            "announcements" | "documents" | "assets" | "asset-loans" | "surveys" | "divisions"
            | "payslips",
            _,
        ) => validation("Resource ini tidak memakai persetujuan."),
        _ => not_found("Resource HR tidak dikenal."),
    }
}

/// POST /api/hr/{resource}/{id} dan update kanonik
/// /api/{resource}/{id}: ubah field + lampiran dengan RBAC per
/// resource. Pemilik boleh mengubah pengajuan pending miliknya;
/// pengumuman/aset/survei pengelola berhak; slip by id owner/HR.
/// Respons memuat item presenter bersih untuk round-trip.
pub async fn hr_update(request: Request) -> Response {
    let resource = hr_resource(&request);
    let Some(id) = hr_path_id(&request) else {
        return not_found("Data tidak ditemukan.");
    };
    match resource.as_str() {
        "divisions" => return divisions_update(request).await,
        "payslips" => return super::v020_hr::payslips_admin_update(request, id).await,
        _ => {}
    }
    let user = match require_auth(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let admin_like = role_of(&user).is_admin_like();
    let body = body_json(&request);
    let pick = |key: &str, current: &Value| -> String {
        match str_field(&body, key) {
            "" => current[key].as_str().unwrap_or_default().to_string(),
            other => other.to_string(),
        }
    };
    let too_long = |value: &str, max: usize| value.chars().count() > max;
    let mut audit_meta = json!({});
    let updated = match resource.as_str() {
        "announcements" => {
            let current = repo::announcement_json(id).await;
            if current.is_null() {
                return not_found("Pengumuman tidak ditemukan.");
            }
            let is_creator = current["created_by"].as_i64() == Some(uid(&user));
            if !admin_like && !(role_of(&user).can_manage_content() && is_creator) {
                return forbidden("Pengumuman hanya boleh diubah pembuat pengelola atau owner/HR.");
            }
            let title = pick("title", &current);
            let text = match str_field(&body, "body") {
                "" => pick("description", &current),
                other => other.to_string(),
            };
            let status = pick("status", &current);
            if title.is_empty()
                || too_long(&title, 200)
                || text.is_empty()
                || too_long(&text, 10000)
            {
                return validation("Judul/isi pengumuman tidak valid.");
            }
            if !["draft", "published", "archived"].contains(&status.as_str()) {
                return validation("Status pengumuman harus draft, published, atau archived.");
            }
            let audience = opt_str_field(&body, "audience_type")
                .or_else(|| opt_str_field(&body, "audience"))
                .unwrap_or_else(|| current["audience"].as_str().unwrap_or("all"));
            if !valid_audience(audience) {
                return validation("Audiens harus all, division, atau office.");
            }
            let audience_id = body["audience_id"].as_i64();
            let division_id = if audience == "division" {
                match body["division_id"]
                    .as_i64()
                    .or(audience_id)
                    .or_else(|| current["division_id"].as_i64())
                {
                    Some(division_id) if repo::division_exists(division_id).await => {
                        let leads =
                            repo::division_supervisor_id(division_id).await == Some(uid(&user));
                        if !admin_like
                            && !leads
                            && user["division_id"].as_i64() != Some(division_id)
                        {
                            return forbidden("Kamu hanya boleh mengumumkan ke divisimu sendiri.");
                        }
                        Some(division_id)
                    }
                    _ => return validation("Pengumuman divisi wajib memilih divisi yang ada."),
                }
            } else {
                None
            };
            let office_id = if audience == "office" {
                match body["office_id"]
                    .as_i64()
                    .or(audience_id)
                    .or_else(|| current["office_id"].as_i64())
                {
                    Some(office_id)
                        if crate::repositories::offices::office_exists(office_id).await =>
                    {
                        if !admin_like && user["office_id"].as_i64() != Some(office_id) {
                            return forbidden("Kamu hanya boleh mengumumkan ke kantormu sendiri.");
                        }
                        Some(office_id)
                    }
                    _ => return validation("Pengumuman kantor wajib memilih kantor yang ada."),
                }
            } else {
                None
            };
            if audience == "all" && !admin_like {
                return forbidden("Pengumuman semua karyawan hanya owner/HR.");
            }
            let priority = opt_str_field(&body, "priority")
                .unwrap_or_else(|| current["priority"].as_str().unwrap_or("normal"));
            if !valid_priority(priority) {
                return validation("Prioritas harus low, normal, high, atau urgent.");
            }
            // Alias jadwal konsisten; kunci absen preserve,
            // null/kosong eksplisit mengosongkan jadwal.
            let publish_at = match datetime_alias_input(
                &body,
                &["publish_at", "published_at", "scheduled_at"],
                "Tanggal terbit pengumuman",
            ) {
                Ok(Some(value)) => value,
                Ok(None) => current["published_at"].as_str().map(str::to_string),
                Err(r) => return r,
            };
            let expires_at = match datetime_alias_input(
                &body,
                &["expires_at", "expiry_at", "valid_until"],
                "Tanggal kedaluwarsa pengumuman",
            ) {
                Ok(Some(value)) => value,
                Ok(None) => current["expires_at"].as_str().map(str::to_string),
                Err(r) => return r,
            };
            if let (Some(publish_at), Some(expires_at)) = (&publish_at, &expires_at) {
                let expiry_cmp = if expires_at.len() == 10 {
                    format!("{expires_at} 23:59:59")
                } else {
                    expires_at.clone()
                };
                let publish_cmp = if publish_at.len() == 10 {
                    format!("{publish_at} 00:00:00")
                } else {
                    publish_at.clone()
                };
                if expiry_cmp < publish_cmp {
                    return validation("Tanggal kedaluwarsa tidak boleh sebelum tanggal terbit.");
                }
            }
            // Baru diterbitkan tanpa jadwal: terbit sekarang.
            let publish_at = if status == "published"
                && current["status"].as_str() != Some("published")
                && publish_at.is_none()
            {
                Some(clock::now_utc_string())
            } else {
                publish_at
            };
            audit_meta = json!({
                "status": status, "audience": audience,
                "division_id": division_id, "office_id": office_id,
                "publish_at": publish_at, "expires_at": expires_at,
            });
            let updated = repo::update_announcement(
                id,
                &repo::AnnouncementUpdate {
                    title: &title,
                    body: &text,
                    audience,
                    division_id,
                    office_id,
                    pinned: body["pinned"]
                        .as_bool()
                        .unwrap_or_else(|| current["pinned"].as_bool().unwrap_or(false)),
                    status: &status,
                    priority,
                    publish_at: publish_at.as_deref(),
                    expires_at: expires_at.as_deref(),
                },
            )
            .await;
            if updated > 0 {
                if status == "published" && current["status"].as_str() != Some("published") {
                    let published = repo::announcement_json(id).await;
                    notify_announcement_published(&published, uid(&user)).await;
                }
                if let Err(r) =
                    apply_attachment_update("announcements", id, &body, &user, "announcement").await
                {
                    return r;
                }
            }
            updated
        }
        "assets" => {
            if !role_of(&user).can_manage_content() {
                return forbidden("Aset hanya boleh diubah manager/HR/owner.");
            }
            let current = repo::asset_json(id).await;
            if current.is_null() {
                return not_found("Aset tidak ditemukan.");
            }
            let code = pick("code", &current);
            let name = match str_field(&body, "name") {
                "" => pick("title", &current),
                other => other.to_string(),
            };
            let category = match category_input(&body, "assets", current["category"].as_str()) {
                Ok(v) => v,
                Err(r) => return r,
            };
            let serial = match opt_str_field(&body, "serial_number")
                .or_else(|| opt_str_field(&body, "serial"))
            {
                Some(value) => value.to_string(),
                None => current["serial_number"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string(),
            };
            let condition =
                match condition_input(&body, &["condition"], current["condition"].as_str()) {
                    Ok(v) => v,
                    Err(r) => return r,
                };
            let location = if body.get("location").is_some() {
                str_field(&body, "location").to_string()
            } else {
                current["location"].as_str().unwrap_or_default().to_string()
            };
            if too_long(&location, 500) {
                return validation("Lokasi aset maksimal 500 karakter.");
            }
            let status = pick("status", &current);
            let notes = match str_field(&body, "notes") {
                "" => pick("description", &current),
                other => other.to_string(),
            };
            if code.is_empty()
                || too_long(&code, 64)
                || name.is_empty()
                || too_long(&name, 200)
                || too_long(&serial, 128)
                || too_long(&notes, 1000)
            {
                return validation("Data aset tidak valid.");
            }
            if !["available", "borrowed", "maintenance", "retired"].contains(&status.as_str()) {
                return validation("Status aset tidak dikenal.");
            }
            if current["status"].as_str() == Some("borrowed") && status != "borrowed" {
                return conflict("Aset sedang dipinjam; kembalikan dulu sebelum status diubah.");
            }
            if current["status"].as_str() != Some("borrowed") && status == "borrowed" {
                return conflict("Status dipinjam hanya lewat peminjaman aset.");
            }
            let updated = repo::update_asset(
                id,
                &repo::AssetUpdate {
                    code: &code,
                    name: &name,
                    category: &category,
                    serial_number: &serial,
                    condition: &condition,
                    status: &status,
                    notes: &notes,
                },
            )
            .await;
            if updated > 0 {
                repo::set_asset_location(id, &location).await;
                audit_meta = json!({"status": status, "location": location});
                if let Err(r) = apply_attachment_update("assets", id, &body, &user, "asset").await {
                    return r;
                }
            }
            updated
        }
        "surveys" => {
            let current = repo::survey_json(id).await;
            if current.is_null() {
                return not_found("Survei tidak ditemukan.");
            }
            if !admin_like
                && !(role_of(&user).can_manage_content()
                    && current["created_by"].as_i64() == Some(uid(&user)))
            {
                return forbidden("Survei hanya boleh diubah pembuat manager atau owner/HR.");
            }
            let title = pick("title", &current);
            let description = pick("description", &current);
            let status = pick("status", &current);
            if title.is_empty() || too_long(&title, 200) || too_long(&description, 5000) {
                return validation("Judul/deskripsi survei tidak valid.");
            }
            if !["draft", "active", "closed"].contains(&status.as_str()) {
                return validation("Status survei harus draft, active, atau closed.");
            }
            let starts_at = match datetime_alias_input(
                &body,
                &["starts_at", "start_at", "start_date"],
                "Tanggal mulai survei",
            ) {
                Ok(Some(value)) => value.map(|v| v[..10].to_string()),
                Ok(None) => current["starts_at"].as_str().map(str::to_string),
                Err(r) => return r,
            };
            let ends_at = match datetime_alias_input(
                &body,
                &["ends_at", "end_at", "end_date"],
                "Tanggal berakhir survei",
            ) {
                Ok(Some(value)) => value.map(|v| v[..10].to_string()),
                Ok(None) => current["ends_at"].as_str().map(str::to_string),
                Err(r) => return r,
            };
            if matches!((&starts_at, &ends_at), (Some(a), Some(b)) if b < a) {
                return validation("Rentang tanggal survei tidak valid.");
            }
            let questions = if body["questions"].is_array() {
                body["questions"].clone()
            } else if let Some(text) = body["questions"].as_str().filter(|v| !v.trim().is_empty()) {
                if text.chars().count() > 20000 {
                    return validation("Pertanyaan survei terlalu panjang.");
                }
                json!(
                    text.lines()
                        .map(str::trim)
                        .filter(|v| !v.is_empty())
                        .map(|line| json!({"text": line, "type": "text"}))
                        .collect::<Vec<_>>()
                )
            } else {
                current["questions"].clone()
            };
            let questions = match normalize_survey_questions(&questions) {
                Ok(v) => v,
                Err(message) => return validation(&message),
            };
            audit_meta = json!({"status": status});
            let updated = repo::update_survey(
                id,
                &repo::SurveyUpdate {
                    title: &title,
                    description: &description,
                    questions_json: questions.to_string(),
                    anonymous: body["is_anonymous"]
                        .as_bool()
                        .or_else(|| body["anonymous"].as_bool())
                        .unwrap_or_else(|| current["anonymous"].as_bool().unwrap_or(false)),
                    status: &status,
                    starts_at: starts_at.as_deref(),
                    ends_at: ends_at.as_deref(),
                },
            )
            .await;
            if updated > 0 {
                if let Err(r) = apply_attachment_update("surveys", id, &body, &user, "survey").await
                {
                    return r;
                }
            }
            updated
        }
        "tasks" => {
            let current = repo::task_json(id).await;
            if current.is_null() {
                return not_found("Tugas tidak ditemukan.");
            }
            let is_assigner = current["assigned_by"].as_i64() == Some(uid(&user));
            let is_assignee = current["assignee_id"].as_i64() == Some(uid(&user));
            let assignee_ok = match current["assignee_id"].as_i64() {
                Some(assignee_id) => can_decide_for(&user, assignee_id).await,
                None => {
                    admin_like
                        || current["division_id"].as_i64() == user["division_id"].as_i64()
                            && role_of(&user).can_approve()
                }
            };
            if !is_assigner && !is_assignee && !assignee_ok {
                return forbidden(
                    "Kamu hanya boleh mengubah tugasmu/tugas yang kamu berikan/awasi.",
                );
            }
            let title = pick("title", &current);
            let description = pick("description", &current);
            let priority = pick("priority", &current);
            if title.is_empty() || too_long(&title, 200) || too_long(&description, 5000) {
                return validation("Judul/deskripsi tugas tidak valid.");
            }
            if !valid_priority(&priority) {
                return validation("Prioritas harus low, normal, high, atau urgent.");
            }
            let mut status = match pick("status", &current).as_str() {
                "review" => "submitted".to_string(),
                other => other.to_string(),
            };
            if ![
                "todo",
                "in_progress",
                "submitted",
                "done",
                "revision",
                "cancelled",
            ]
            .contains(&status.as_str())
            {
                return validation("Status tugas tidak dikenal.");
            }
            let current_status = current["status"].as_str().unwrap_or("todo");
            if status != current_status {
                if ["done", "revision"].contains(&status.as_str()) {
                    // Review: hanya dari submitted oleh pemberi/
                    // atasan penerima/owner/HR.
                    let reviewer_ok = admin_like
                        || is_assigner
                        || match current["assignee_id"].as_i64() {
                            Some(assignee_id) => can_decide_for(&user, assignee_id).await,
                            None => false,
                        };
                    if current_status != "submitted" || !reviewer_ok {
                        return forbidden(
                            "Status selesai/revisi hanya dari submitted lewat review pemberi/atasan tugas.",
                        );
                    }
                } else if status == "cancelled" {
                    if !admin_like && !is_assigner {
                        return forbidden("Hanya pemberi tugas yang boleh membatalkan tugas.");
                    }
                    if current_status == "done" {
                        return conflict("Tugas selesai tidak bisa dibatalkan.");
                    }
                } else if !task_transition_allowed(current_status, &status) {
                    return conflict(&format!(
                        "Tugas tidak bisa berpindah dari {current_status} ke {status}."
                    ));
                }
            }
            let assignee_id = if body.get("assignee_id").is_some() {
                body["assignee_id"].as_i64()
            } else {
                current["assignee_id"].as_i64()
            };
            if let Some(assignee_id) = assignee_id {
                if let Err(r) = ensure_approved_user(assignee_id, "Karyawan tujuan tugas").await {
                    return r;
                }
                if assignee_id != uid(&user) && !can_assign_to(&user, assignee_id).await {
                    return forbidden("Kamu hanya boleh menugaskan bawahan/anggota divisimu.");
                }
            }
            let division_id = if body.get("division_id").is_some() {
                body["division_id"].as_i64()
            } else {
                current["division_id"].as_i64()
            };
            if let Some(division_id) = division_id {
                if !repo::division_exists(division_id).await {
                    return validation("Divisi tujuan tugas tidak ditemukan.");
                }
                if !admin_like && !role_of(&user).can_approve() {
                    return forbidden("Tugas divisi hanya boleh diatur atasan/owner/HR.");
                }
            }
            // target_type eksplisit konsisten dengan relasi
            // hasil edit (dashboard mengirim relasi tersembunyi
            // sebagai null eksplisit).
            if let Some(target_type) = opt_str_field(&body, "target_type") {
                let consistent = match target_type {
                    "division" => division_id.is_some() && assignee_id.is_none(),
                    "employee" | "subordinate" => assignee_id.is_some() && division_id.is_none(),
                    "self" => {
                        division_id.is_none() && assignee_id.is_some_and(|id| id == uid(&user))
                    }
                    _ => {
                        return validation(
                            "target_type harus self, employee, subordinate, atau division.",
                        );
                    }
                };
                if !consistent {
                    return validation(
                        "target_type tidak konsisten dengan assignee_id/division_id.",
                    );
                }
            }
            // Deadline datetime dashboard dipertahankan utuh;
            // tanggal + deadline_time Android digabung; kunci
            // absen preserve, null eksplisit mengosongkan.
            let deadline = match datetime_alias_input(
                &body,
                &["deadline", "due_date", "due_at"],
                "Deadline tugas",
            ) {
                Ok(Some(Some(value))) => {
                    let time = opt_str_field(&body, "deadline_time")
                        .or_else(|| opt_str_field(&body, "due_time"));
                    match combine_date_time(&value, time) {
                        Some(combined) => Some(combined),
                        None => {
                            return validation(
                                "Deadline tugas tidak valid atau jamnya tidak konsisten (HH:MM).",
                            );
                        }
                    }
                }
                Ok(Some(None)) => None,
                Ok(None) => {
                    // Hanya jam yang diubah: gabung ke tanggal
                    // deadline lama.
                    match opt_str_field(&body, "deadline_time")
                        .or_else(|| opt_str_field(&body, "due_time"))
                    {
                        Some(time) => match current["deadline"].as_str() {
                            Some(existing) => {
                                let date = &existing[..10.min(existing.len())];
                                match combine_date_time(date, Some(time)) {
                                    Some(combined) => Some(combined),
                                    None => {
                                        return validation("deadline_time tidak valid (HH:MM).");
                                    }
                                }
                            }
                            None => {
                                return validation(
                                    "deadline_time wajib disertai tanggal deadline.",
                                );
                            }
                        },
                        None => current["deadline"].as_str().map(str::to_string),
                    }
                }
                Err(r) => return r,
            };
            let explicit_progress = body["progress_percent"]
                .as_i64()
                .or_else(|| body["percent"].as_i64());
            let mut progress_percent = match explicit_progress {
                Some(value) if (0..=100).contains(&value) => value,
                Some(_) => return validation("Progress tugas wajib 0 sampai 100."),
                None => current["progress_percent"].as_i64().unwrap_or(0),
            };
            // Konsistensi slider/status sama seperti create,
            // kecuali status akhir review.
            if status == "done" {
                if explicit_progress.is_some_and(|v| v < 100) {
                    return validation("Tugas selesai wajib progress 100%.");
                }
                progress_percent = 100;
            } else if status == "todo" && progress_percent > 0 {
                status = if progress_percent >= 100 {
                    "submitted".to_string()
                } else {
                    "in_progress".to_string()
                };
            } else if status == "in_progress" && progress_percent >= 100 {
                status = "submitted".to_string();
            } else if status == "submitted" && progress_percent == 0 {
                progress_percent = 1;
            }
            audit_meta = json!({
                "status": status, "progress_percent": progress_percent,
                "assignee_id": assignee_id, "division_id": division_id,
                "deadline": deadline,
            });
            let updated = repo::update_task_fields(
                id,
                &repo::TaskFieldsUpdate {
                    title: &title,
                    description: &description,
                    assignee_id,
                    division_id,
                    deadline: deadline.as_deref(),
                    priority: &priority,
                    status: &status,
                    progress_percent,
                },
            )
            .await;
            if updated > 0 {
                if let Err(r) = apply_attachment_update("tasks", id, &body, &user, "task").await {
                    return r;
                }
            }
            updated
        }
        "wfh" => {
            let current = repo::wfh_json(id).await;
            if current.is_null() {
                return not_found("Pengajuan WFH tidak ditemukan.");
            }
            let owner_id = current["user_id"].as_i64().unwrap_or_default();
            let current_status = current["status"].as_str().unwrap_or("pending");
            let pending = current_status == "pending";
            if !admin_like
                && !((owner_id == uid(&user) && pending)
                    || (pending && can_decide_for(&user, owner_id).await))
            {
                return forbidden(
                    "WFH hanya boleh diubah pemilik saat pending, atasan penilai, atau owner/HR.",
                );
            }
            // Ganti pemilik hanya owner/HR saat pending, target
            // approved; selain itu ditolak jelas.
            let selected_owner = body["user_id"]
                .as_i64()
                .or_else(|| body["owner_id"].as_i64())
                .or_else(|| body["employee_id"].as_i64());
            let new_owner_id = match selected_owner {
                None => owner_id,
                Some(id) if id == owner_id => owner_id,
                Some(_) => match resolve_owner_id(&body, &user) {
                    Ok(v) => v,
                    Err(r) => return r,
                },
            };
            if new_owner_id != owner_id {
                if !admin_like || !pending {
                    return forbidden(
                        "Pemilik pengajuan WFH hanya bisa diganti owner/HR saat pending.",
                    );
                }
                if let Err(r) = ensure_approved_user(new_owner_id, "Karyawan pengajuan WFH").await {
                    return r;
                }
            }
            let start_date = opt_str_field(&body, "start_date")
                .or_else(|| opt_str_field(&body, "date"))
                .unwrap_or_else(|| current["start_date"].as_str().unwrap_or_default());
            let end_date = opt_str_field(&body, "end_date")
                .unwrap_or_else(|| current["end_date"].as_str().unwrap_or(start_date));
            let reason = pick("reason", &current);
            let location_note = match str_field(&body, "location_note") {
                "" => pick("location", &current),
                other => other.to_string(),
            };
            if !clock::valid_date(start_date)
                || !clock::valid_date(end_date)
                || end_date < start_date
                || reason.is_empty()
                || too_long(&reason, 1000)
                || too_long(&location_note, 500)
            {
                return validation("Rentang/alasan WFH tidak valid.");
            }
            // Span sama seperti create: maksimal 31 hari.
            let span_ok = crate::domain::calendar::parse_date(start_date)
                .zip(crate::domain::calendar::parse_date(end_date))
                .is_some_and(|(a, b)| b.3 - a.3 <= 31);
            if !span_ok {
                return validation("Pengajuan WFH maksimal 31 hari per pengajuan.");
            }
            // Kantor asal: absen preserve, null kosongkan,
            // id wajib kantor nyata.
            let office_id = if body.get("office_id").is_some() {
                match body["office_id"].as_i64() {
                    Some(office_id) => {
                        if !crate::repositories::offices::office_exists(office_id).await {
                            return validation("Kantor asal WFH tidak ditemukan.");
                        }
                        Some(office_id)
                    }
                    None if body["office_id"].is_null() => None,
                    None => return validation("Kantor asal WFH tidak valid."),
                }
            } else {
                current["office_id"].as_i64()
            };
            // Status edit: transisi sah + RBAC, tidak bypass
            // persetujuan. pending->disetujui/ditolak oleh
            // penilai; koreksi status akhir hanya owner/HR
            // (disetujui->pending/ditolak, ditolak->pending).
            let new_status = opt_str_field(&body, "status").unwrap_or(current_status);
            if !["pending", "disetujui", "ditolak"].contains(&new_status) {
                return validation("Status WFH harus pending, disetujui, atau ditolak.");
            }
            if new_status != current_status {
                let allowed = match (current_status, new_status) {
                    ("pending", "disetujui" | "ditolak") => {
                        admin_like || can_decide_for(&user, owner_id).await
                    }
                    ("disetujui", "pending" | "ditolak") | ("ditolak", "pending") => admin_like,
                    _ => false,
                };
                if !allowed {
                    return conflict(&format!(
                        "Status WFH tidak bisa berpindah dari {current_status} ke {new_status} oleh peranmu; gunakan persetujuan/koreksi owner/HR."
                    ));
                }
            }
            if repo::wfh_overlap_count_excluding(new_owner_id, start_date, end_date, id).await > 0
                && new_status != "ditolak"
            {
                return conflict("Sudah ada pengajuan WFH pada tanggal tersebut.");
            }
            let updated =
                repo::update_wfh_fields(id, start_date, end_date, &reason, &location_note).await;
            if updated > 0 {
                if new_owner_id != owner_id {
                    repo::set_wfh_owner(id, new_owner_id).await;
                }
                repo::set_wfh_office(id, office_id).await;
                if new_status != current_status {
                    let note = str_field(&body, "note");
                    if too_long(note, 1000) {
                        return validation("Catatan keputusan maksimal 1000 karakter.");
                    }
                    repo::set_wfh_status_reviewed(id, new_status, uid(&user), note).await;
                    if new_owner_id != uid(&user) {
                        db::notify(
                            new_owner_id,
                            &format!("Pengajuan WFH {new_status}"),
                            &format!(
                                "Status WFH {start_date} s.d. {end_date} menjadi {new_status}."
                            ),
                            "approval",
                        )
                        .await;
                    }
                }
                audit_meta = json!({
                    "owner_id": new_owner_id, "office_id": office_id,
                    "status": new_status, "previous_status": current_status,
                });
                if let Err(r) =
                    apply_attachment_update("wfh_requests", id, &body, &user, "wfh").await
                {
                    return r;
                }
            }
            updated
        }
        "reimbursements" => {
            let current = repo::reimbursement_json(id).await;
            if current.is_null() {
                return not_found("Reimbursement tidak ditemukan.");
            }
            let owner_id = current["user_id"].as_i64().unwrap_or_default();
            let current_status = current["status"].as_str().unwrap_or_default();
            if !((owner_id == uid(&user) && current_status == "pending")
                || (admin_like && current_status != "paid"))
            {
                return forbidden(
                    "Reimbursement hanya boleh diubah pemilik saat pending atau owner/HR sebelum dibayar.",
                );
            }
            if body.get("paid_at").is_some_and(|v| !v.is_null())
                || body.get("payment_proof_url").is_some_and(|v| !v.is_null())
                || body.get("pay_date").is_some_and(|v| !v.is_null())
            {
                return validation(
                    "Tanggal/bukti pembayaran dicatat lewat aksi Tandai dibayar (pay), bukan edit klaim.",
                );
            }
            // Ganti pemilik hanya owner/HR saat pending.
            let selected_owner = body["user_id"]
                .as_i64()
                .or_else(|| body["owner_id"].as_i64())
                .or_else(|| body["employee_id"].as_i64());
            let new_owner_id = match selected_owner {
                None => owner_id,
                Some(id) if id == owner_id => owner_id,
                Some(id) => {
                    if !admin_like || current_status != "pending" {
                        return forbidden(
                            "Pemilik klaim hanya bisa diganti owner/HR saat pending.",
                        );
                    }
                    if let Err(r) = ensure_approved_user(id, "Karyawan pemilik klaim").await {
                        return r;
                    }
                    id
                }
            };
            let title = pick("title", &current);
            let category =
                match category_input(&body, "reimbursements", current["category"].as_str()) {
                    Ok(v) => v,
                    Err(r) => return r,
                };
            let payment_method =
                match payment_method_input(&body, current["payment_method"].as_str()) {
                    Ok(v) => v,
                    Err(r) => return r,
                };
            let amount = body["amount"]
                .as_i64()
                .unwrap_or_else(|| current["amount"].as_i64().unwrap_or(0));
            let expense_date = opt_str_field(&body, "expense_date")
                .or_else(|| opt_str_field(&body, "date"))
                .unwrap_or_else(|| current["expense_date"].as_str().unwrap_or_default());
            let description = pick("description", &current);
            if title.is_empty()
                || too_long(&title, 200)
                || amount <= 0
                || amount > 1_000_000_000
                || !clock::valid_date(expense_date)
                || expense_date > clock::now_wib().0.as_str()
                || too_long(&description, 2000)
            {
                return validation("Data reimbursement tidak valid.");
            }
            // Status edit transisi sah owner/HR; paid hanya
            // lewat aksi pay (dengan tanggal + bukti).
            let new_status = opt_str_field(&body, "status").unwrap_or(current_status);
            if !["pending", "disetujui", "ditolak", "paid"].contains(&new_status) {
                return validation(
                    "Status reimbursement harus pending, disetujui, ditolak, atau paid.",
                );
            }
            if new_status != current_status {
                let allowed = admin_like
                    && matches!(
                        (current_status, new_status),
                        ("pending", "disetujui" | "ditolak")
                            | ("disetujui", "pending" | "ditolak")
                            | ("ditolak", "pending")
                    );
                if !allowed {
                    return conflict(&format!(
                        "Status reimbursement tidak bisa berpindah dari {current_status} ke {new_status} lewat edit; paid lewat aksi Tandai dibayar."
                    ));
                }
            }
            let updated = repo::update_reimbursement_fields(
                id,
                &title,
                &category,
                amount,
                expense_date,
                &description,
            )
            .await;
            if updated > 0 {
                if new_owner_id != owner_id {
                    repo::set_reimbursement_owner(id, new_owner_id).await;
                }
                repo::set_reimbursement_payment_method(id, &payment_method).await;
                if new_status != current_status {
                    let note = str_field(&body, "note");
                    if too_long(note, 1000) {
                        return validation("Catatan keputusan maksimal 1000 karakter.");
                    }
                    repo::set_reimbursement_status_reviewed(id, new_status, uid(&user), note).await;
                    if new_owner_id != uid(&user) {
                        db::notify(
                            new_owner_id,
                            &format!("Reimbursement {new_status}"),
                            &format!("Klaim {title} berstatus {new_status}."),
                            "approval",
                        )
                        .await;
                    }
                }
                audit_meta = json!({
                    "owner_id": new_owner_id, "status": new_status,
                    "previous_status": current_status,
                    "payment_method": payment_method, "amount": amount,
                });
                if let Err(r) =
                    apply_attachment_update("reimbursements", id, &body, &user, "reimbursement")
                        .await
                {
                    return r;
                }
            }
            updated
        }
        "documents" => {
            let current = repo::document_json(id).await;
            if current.is_null() {
                return not_found("Dokumen tidak ditemukan.");
            }
            let current_owner = current["user_id"].as_i64().unwrap_or_default();
            if current_owner != uid(&user) && !admin_like {
                return forbidden("Dokumen hanya boleh diubah pemiliknya atau owner/HR.");
            }
            let owner_id = body["owner_id"]
                .as_i64()
                .or_else(|| body["user_id"].as_i64())
                .or_else(|| body["employee_id"].as_i64())
                .unwrap_or(current_owner);
            if owner_id != current_owner && !admin_like {
                return forbidden("Hanya owner/HR yang boleh mengganti pemilik dokumen.");
            }
            let owner = match ensure_approved_user(owner_id, "Karyawan pemilik dokumen").await {
                Ok(v) => v,
                Err(r) => return r,
            };
            let title = pick("title", &current);
            let category = match category_input(&body, "documents", current["category"].as_str()) {
                Ok(v) => v,
                Err(r) => return r,
            };
            let description = if body.get("description").is_some() {
                str_field(&body, "description").to_string()
            } else {
                current["description"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string()
            };
            let effective_at = match datetime_alias_input(
                &body,
                &["valid_from", "effective_date", "effective_at", "issued_at"],
                "Tanggal berlaku dokumen",
            ) {
                Ok(Some(value)) => value.map(|v| v[..10].to_string()),
                Ok(None) => current["effective_at"].as_str().map(str::to_string),
                Err(r) => return r,
            };
            let expires_at = match datetime_alias_input(
                &body,
                &["expires_at", "valid_until", "valid_to"],
                "Tanggal kedaluwarsa dokumen",
            ) {
                Ok(Some(value)) => value.map(|v| v[..10].to_string()),
                Ok(None) => current["expires_at"].as_str().map(str::to_string),
                Err(r) => return r,
            };
            let visibility = match visibility_input(&body, current["visibility"].as_str()) {
                Ok(v) => v,
                Err(r) => return r,
            };
            if title.is_empty()
                || too_long(&title, 200)
                || too_long(&description, 5000)
                || matches!((&effective_at, &expires_at), (Some(a), Some(b)) if b < a)
            {
                return validation("Data dokumen tidak valid.");
            }
            if visibility == "company" && !admin_like {
                return forbidden("Dokumen perusahaan hanya boleh diterbitkan owner/HR.");
            }
            // Snapshot divisi: eksplisit > snapshot lama >
            // divisi pemilik; pindah ke private/company
            // mengosongkan snapshot. division_id eksplisit di
            // luar visibility division ditolak jelas.
            let explicit_division = body["division_id"].as_i64();
            if body.get("division_id").is_some_and(|v| !v.is_null()) && explicit_division.is_none()
            {
                return validation("Divisi dokumen tidak valid.");
            }
            let division_id = if visibility == "division" {
                let division_id = explicit_division
                    .or_else(|| current["division_id"].as_i64())
                    .or_else(|| owner["division_id"].as_i64());
                let Some(division_id) = division_id else {
                    return validation(
                        "Dokumen divisi wajib memilih divisi (pemilik belum punya divisi).",
                    );
                };
                if !repo::division_exists(division_id).await {
                    return validation("Divisi dokumen tidak ditemukan.");
                }
                if !admin_like && owner["division_id"].as_i64() != Some(division_id) {
                    return forbidden("Dokumen divisi hanya untuk divisi pemilik dokumen.");
                }
                Some(division_id)
            } else {
                if explicit_division.is_some() {
                    return validation(
                        "division_id hanya untuk visibilitas division; kosongkan untuk private/company.",
                    );
                }
                None
            };
            if attachment_clear_requested(&body) {
                return validation(
                    "Berkas dokumen tidak bisa dikosongkan; unggah berkas pengganti.",
                );
            }
            // Prefill dashboard mengirim URL unduh dokumen ini
            // sendiri sebagai lampiran existing: itu berarti
            // berkas tidak diganti, bukan unggahan baru.
            let mut attachment_body = body.clone();
            if attachment_body["attachment_url"].as_str() == current["download_url"].as_str() {
                if let Some(map) = attachment_body.as_object_mut() {
                    for key in [
                        "attachment_url",
                        "attachment_name",
                        "attachment_mime",
                        "attachment_size",
                        "attachment_base64",
                    ] {
                        map.remove(key);
                    }
                }
            }
            let attachment = match resolve_attachment(&attachment_body, &user, "document").await {
                Ok(v) => v,
                Err(r) => return r,
            };
            let updated = repo::update_document_fields(
                id,
                owner_id,
                &title,
                &category,
                &description,
                effective_at.as_deref(),
                expires_at.as_deref(),
                &visibility,
            )
            .await;
            if updated > 0 {
                repo::set_document_division(id, division_id).await;
                audit_meta = json!({
                    "owner_id": owner_id, "visibility": visibility,
                    "division_id": division_id,
                });
            }
            if updated == 0 {
                discard_resolved(&attachment);
                return not_found("Dokumen tidak ditemukan.");
            }
            if let Some(attachment) = &attachment {
                let bytes = if let Some(upload_id) = files::parse_upload_marker(&attachment.path) {
                    let upload = repo::upload_json(upload_id).await;
                    files::read_private_upload(
                        "uploads",
                        upload["stored_path"].as_str().unwrap_or_default(),
                    )
                } else {
                    files::read_upload("attachments", &attachment.path)
                };
                let Some(bytes) = bytes else {
                    if attachment.is_new_legacy {
                        files::delete_upload("attachments", &attachment.path);
                    }
                    return err_code(
                        422,
                        "attachment_invalid",
                        "Berkas lampiran tidak ada di server.",
                    );
                };
                let ext = attachment
                    .name
                    .rsplit('.')
                    .next()
                    .unwrap_or("bin")
                    .to_lowercase();
                let Some(new_path) = files::save_private_upload(
                    "documents",
                    &format!("user-{owner_id}"),
                    &bytes,
                    &ext,
                ) else {
                    if attachment.is_new_legacy {
                        files::delete_upload("attachments", &attachment.path);
                    }
                    return err_code(500, "server_error", "Dokumen gagal disimpan di server.");
                };
                let old_path = repo::document_file_path(id).await.unwrap_or_default();
                if repo::update_document_file(
                    id,
                    &attachment.name,
                    &new_path,
                    &attachment.mime,
                    bytes.len() as i64,
                )
                .await
                    == 0
                {
                    files::delete_private_upload("documents", &new_path);
                    if attachment.is_new_legacy {
                        files::delete_upload("attachments", &attachment.path);
                    }
                    return not_found("Dokumen tidak ditemukan.");
                }
                files::delete_private_upload("documents", &old_path);
                if attachment.is_new_legacy {
                    files::delete_upload("attachments", &attachment.path);
                }
            }
            updated
        }
        "progress" => {
            let current = repo::progress_json(id).await;
            if current.is_null() {
                return not_found("Laporan progress tidak ditemukan.");
            }
            let owner_id = current["user_id"].as_i64().unwrap_or_default();
            if owner_id != uid(&user) && !admin_like {
                return forbidden("Laporan progress hanya boleh diubah pelapornya atau owner/HR.");
            }
            // Pelapor/tugas tidak bisa diganti lewat edit
            // (dashboard mengirim nilai yang sama saat prefill).
            let selected_reporter = body["user_id"]
                .as_i64()
                .or_else(|| body["reporter_id"].as_i64())
                .or_else(|| body["employee_id"].as_i64());
            if selected_reporter.is_some_and(|id| id != owner_id) {
                return validation(
                    "Pelapor laporan progress tidak bisa diganti lewat edit; buat laporan baru atas nama pelapor itu.",
                );
            }
            if body["task_id"]
                .as_i64()
                .is_some_and(|task_id| task_id != current["task_id"].as_i64().unwrap_or_default())
            {
                return validation("Tugas laporan progress tidak bisa diganti lewat edit.");
            }
            let current_status = current["status"].as_str().unwrap_or("submitted");
            let percent = match body["percent"]
                .as_i64()
                .or_else(|| body["progress_percent"].as_i64())
            {
                Some(value) if (0..=100).contains(&value) => value,
                Some(_) => return validation("Progress wajib 0 sampai 100."),
                None => current["progress_percent"].as_i64().unwrap_or(0),
            };
            let note = match str_field(&body, "note") {
                "" => current["note"].as_str().unwrap_or_default().to_string(),
                other => other.to_string(),
            };
            let result = match str_field(&body, "result") {
                "" => current["result"].as_str().unwrap_or(&note).to_string(),
                other => other.to_string(),
            };
            if note.is_empty() || too_long(&note, 2000) || too_long(&result, 2000) {
                return validation("Catatan/hasil progress tidak valid.");
            }
            let report_date = opt_str_field(&body, "date")
                .or_else(|| opt_str_field(&body, "report_date"))
                .or_else(|| current["report_date"].as_str());
            if report_date.is_some_and(|v| !clock::valid_date(v)) {
                return validation("Tanggal laporan progress tidak valid (YYYY-MM-DD).");
            }
            // Status edit: in_progress<->submitted oleh
            // pelapor/owner/HR; disetujui/ditolak hanya
            // owner/HR dari submitted (review tercatat);
            // status dinilai tidak bisa dibuka lagi diam-diam.
            let new_status = match opt_str_field(&body, "status") {
                None => current_status.to_string(),
                Some("pending") => "submitted".to_string(),
                Some("done") => "disetujui".to_string(),
                Some(other) => other.to_string(),
            };
            if !["in_progress", "submitted", "disetujui", "ditolak"].contains(&new_status.as_str())
            {
                return validation(
                    "Status progress harus in_progress, submitted, disetujui, atau ditolak.",
                );
            }
            if new_status != current_status {
                let allowed = match (current_status, new_status.as_str()) {
                    ("in_progress", "submitted") | ("submitted", "in_progress") => true,
                    ("submitted", "disetujui" | "ditolak") => admin_like,
                    _ => false,
                };
                if !allowed {
                    return conflict(&format!(
                        "Status progress tidak bisa berpindah dari {current_status} ke {new_status} lewat edit."
                    ));
                }
            }
            let updated =
                repo::update_progress_fields(id, percent, &note, &result, report_date).await;
            if updated > 0 {
                if new_status != current_status {
                    if ["disetujui", "ditolak"].contains(&new_status.as_str()) {
                        repo::set_progress_status_reviewed(
                            id,
                            &new_status,
                            uid(&user),
                            str_field(&body, "review_note"),
                        )
                        .await;
                    } else {
                        repo::set_progress_status(id, &new_status).await;
                    }
                    // Cerminkan status tugas mengikuti laporan.
                    let task_id = current["task_id"].as_i64().unwrap_or_default();
                    let task = repo::task_json(task_id).await;
                    if !task.is_null()
                        && !["done", "cancelled"]
                            .contains(&task["status"].as_str().unwrap_or_default())
                    {
                        repo::update_task_fields(
                            task_id,
                            &repo::TaskFieldsUpdate {
                                title: task["title"].as_str().unwrap_or_default(),
                                description: task["description"].as_str().unwrap_or_default(),
                                assignee_id: task["assignee_id"].as_i64(),
                                division_id: task["division_id"].as_i64(),
                                deadline: task["deadline"].as_str(),
                                priority: task["priority"].as_str().unwrap_or("normal"),
                                status: if new_status == "submitted" {
                                    "submitted"
                                } else if new_status == "in_progress" {
                                    "in_progress"
                                } else {
                                    task["status"].as_str().unwrap_or("submitted")
                                },
                                progress_percent: percent,
                            },
                        )
                        .await;
                    }
                    if owner_id != uid(&user) {
                        db::notify(
                            owner_id,
                            &format!("Progress {new_status}"),
                            &format!("Laporan progress kamu berstatus {new_status}."),
                            "approval",
                        )
                        .await;
                    }
                }
                audit_meta = json!({
                    "reporter_id": owner_id, "actor_id": uid(&user),
                    "status": new_status, "previous_status": current_status,
                    "progress_percent": percent,
                });
                if let Err(r) =
                    apply_attachment_update("task_progress_reports", id, &body, &user, "progress")
                        .await
                {
                    return r;
                }
            }
            updated
        }
        "leave" => {
            let current = crate::repositories::leave_overtime::leave_json(id).await;
            if current.is_null() {
                return not_found("Pengajuan izin tidak ditemukan.");
            }
            let owner_id = current["user_id"].as_i64().unwrap_or_default();
            let status = current["status"].as_str().unwrap_or_default();
            if !((owner_id == uid(&user) && status == "pending") || admin_like) {
                return forbidden(
                    "Izin/cuti hanya boleh diubah pemilik saat pending atau owner/HR.",
                );
            }
            if body["user_id"].as_i64().is_some_and(|id| id != owner_id) {
                return validation("Pemilik pengajuan izin tidak bisa diganti lewat edit.");
            }
            if opt_str_field(&body, "status").is_some_and(|v| v != status) {
                return conflict("Status izin hanya berubah lewat persetujuan, bukan edit.");
            }
            let kind = opt_str_field(&body, "type")
                .unwrap_or_else(|| current["type"].as_str().unwrap_or("izin"))
                .to_lowercase();
            let start_date = opt_str_field(&body, "start_date")
                .unwrap_or_else(|| current["start_date"].as_str().unwrap_or_default());
            let end_date = opt_str_field(&body, "end_date")
                .unwrap_or_else(|| current["end_date"].as_str().unwrap_or(start_date));
            let reason = pick("reason", &current);
            if !["izin", "sakit", "cuti"].contains(&kind.as_str())
                || !clock::valid_date(start_date)
                || !clock::valid_date(end_date)
                || end_date < start_date
                || reason.is_empty()
                || too_long(&reason, 1000)
            {
                return validation("Data izin/cuti tidak valid.");
            }
            let span_ok = crate::domain::calendar::parse_date(start_date)
                .zip(crate::domain::calendar::parse_date(end_date))
                .is_some_and(|(a, b)| b.3 - a.3 <= 366);
            if !span_ok {
                return validation("Rentang izin/cuti maksimal 366 hari.");
            }
            if crate::repositories::leave_overtime::overlapping_leave_count_excluding(
                owner_id, start_date, end_date, id,
            )
            .await
                > 0
            {
                return conflict("Sudah ada pengajuan izin/cuti pada tanggal tersebut.");
            }
            let updated = crate::repositories::leave_overtime::update_leave_fields(
                id, &kind, start_date, end_date, &reason,
            )
            .await;
            if updated > 0 {
                if let Err(r) =
                    apply_attachment_update("leave_requests", id, &body, &user, "leave").await
                {
                    return r;
                }
            }
            updated
        }
        "asset-loans" => {
            let today = clock::now_wib().0;
            let current = repo::asset_loan_json(id, &today).await;
            if current.is_null() {
                return not_found("Peminjaman tidak ditemukan.");
            }
            let borrower_id = current["user_id"].as_i64().unwrap_or_default();
            if borrower_id != uid(&user)
                && !admin_like
                && !(role_of(&user).can_manage_content()
                    && can_decide_for(&user, borrower_id).await)
            {
                return forbidden(
                    "Peminjaman hanya boleh diubah peminjamnya, manager atasannya, atau owner/HR.",
                );
            }
            let new_borrower = body["borrower_id"]
                .as_i64()
                .or_else(|| body["user_id"].as_i64())
                .or_else(|| body["employee_id"].as_i64())
                .unwrap_or(borrower_id);
            if new_borrower != borrower_id && !admin_like {
                return forbidden("Hanya owner/HR yang boleh mengganti peminjam aset.");
            }
            if let Err(r) = ensure_approved_user(new_borrower, "Karyawan peminjam").await {
                return r;
            }
            let due_at = if body.get("due_at").is_some() || body.get("due_date").is_some() {
                opt_str_field(&body, "due_at").or_else(|| opt_str_field(&body, "due_date"))
            } else {
                current["due_at"].as_str()
            };
            if due_at.is_some_and(|v| !clock::valid_date(&v[..10.min(v.len())])) {
                return validation("Tanggal pengembalian aset tidak valid.");
            }
            if let (Some(due_at), Some(borrowed_at)) = (due_at, current["borrowed_at"].as_str()) {
                if &due_at[..10.min(due_at.len())] < &borrowed_at[..10.min(borrowed_at.len())] {
                    return validation("Tanggal pengembalian tidak boleh sebelum tanggal pinjam.");
                }
            }
            let notes = if body.get("notes").is_some() {
                str_field(&body, "notes").to_string()
            } else {
                current["notes"].as_str().unwrap_or_default().to_string()
            };
            if too_long(&notes, 1000) {
                return validation("Catatan peminjaman maksimal 1000 karakter.");
            }
            let condition = match condition_input(&body, &["condition"], None) {
                Ok(v) if opt_str_field(&body, "condition").is_some() => Some(v),
                Ok(_) => None,
                Err(r) => return r,
            };
            let returned = current["status"].as_str() == Some("returned");
            // Field pengembalian di edit peminjaman yang belum
            // kembali ditolak jelas: pakai aksi return agar
            // status aset + bukti tercatat atomik.
            if !returned
                && (body.get("returned_at").is_some_and(|v| !v.is_null())
                    || body.get("return_date").is_some_and(|v| !v.is_null())
                    || body
                        .get("return_attachment_url")
                        .is_some_and(|v| !v.is_null()))
            {
                return validation(
                    "Pengembalian aset dicatat lewat aksi Kembalikan (return), bukan edit peminjaman.",
                );
            }
            let condition_out_owned;
            let condition_in_owned;
            let condition_out = if returned {
                current["condition_out"].as_str()
            } else {
                condition_out_owned = condition.clone().unwrap_or_else(|| {
                    current["condition_out"]
                        .as_str()
                        .unwrap_or("baik")
                        .to_string()
                });
                Some(condition_out_owned.as_str())
            };
            let condition_in = if returned {
                condition_in_owned = condition.unwrap_or_else(|| {
                    current["condition_in"]
                        .as_str()
                        .unwrap_or("baik")
                        .to_string()
                });
                Some(condition_in_owned.as_str())
            } else {
                current["condition_in"].as_str()
            };
            let updated = repo::update_asset_loan_fields(
                id,
                new_borrower,
                due_at,
                &notes,
                condition_out,
                condition_in,
            )
            .await;
            if updated > 0 {
                if let Err(r) =
                    apply_attachment_update("asset_loans", id, &body, &user, "asset-loan").await
                {
                    return r;
                }
            }
            updated
        }
        _ => return validation("Resource ini tidak bisa diubah lewat rute generik."),
    };
    if updated == 0 {
        return not_found("Data tidak ditemukan.");
    }
    audit(
        &user,
        &format!("{resource}.update"),
        &resource,
        Some(id),
        "",
        "",
        audit_meta,
    )
    .await;
    let item = match resource.as_str() {
        "announcements" => repo::announcement_json(id).await,
        "assets" => repo::asset_json(id).await,
        "surveys" => repo::survey_json(id).await,
        "tasks" => repo::task_json(id).await,
        "wfh" => repo::wfh_json(id).await,
        "reimbursements" => repo::reimbursement_json(id).await,
        "documents" => repo::document_json(id).await,
        "progress" => repo::progress_json(id).await,
        "asset-loans" => repo::asset_loan_json(id, &clock::now_wib().0).await,
        "leave" => crate::repositories::leave_overtime::leave_json(id).await,
        _ => json!(null),
    };
    let mut response = json!({
        "message": "Data diperbarui.",
        "resource": resource,
        "item": item,
        "data": item,
    });
    response[match resource.as_str() {
        "announcements" => "announcement",
        "assets" => "asset",
        "surveys" => "survey",
        "tasks" => "task",
        "wfh" => "wfh",
        "reimbursements" => "reimbursement",
        "documents" => "document",
        "progress" => "progress",
        "asset-loans" => "asset_loan",
        "leave" => "leave",
        _ => "item",
    }] = item;
    secure_resp(&request, 200, response)
}

/// POST /api/hr/{resource}/{id}/{action} — hapus + aksi khusus
/// panel admin. RBAC: slip/pengumuman/aset/survei owner/HR;
/// manager tidak bisa issue/pay slip atau mengelola semua HR.
/// Delete generik menolak baris yang masih berrelasi/status
/// penting agar cascade tidak merusak data diam-diam.
pub async fn hr_action(request: Request) -> Response {
    let resource = hr_resource(&request);
    let action = request
        .path()
        .split('/')
        .filter(|part| !part.is_empty())
        .nth(4)
        .unwrap_or_default()
        .to_string();
    let Some(id) = path_id(&request, 2) else {
        return not_found("Data tidak ditemukan.");
    };
    // Aksi yang sudah punya handler kanonik (RBAC di handler itu).
    match (resource.as_str(), action.as_str()) {
        ("announcements", "delete") => return announcements_delete(request).await,
        ("documents", "delete") => return documents_delete(request).await,
        ("divisions", "delete") => return divisions_delete(request).await,
        ("assets", "loan" | "borrow") => {
            return super::v020_hr::assets_borrow(request).await;
        }
        ("asset-loans", "return") => {
            return super::v020_hr::asset_loans_return(request).await;
        }
        ("reimbursements", "pay") => {
            return super::v020_hr::reimbursements_pay(request).await;
        }
        _ => {}
    }
    let user = match require_manager(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let admin_like = role_of(&user).is_admin_like();
    let require_admin = |what: &str| -> Option<Response> {
        (!admin_like).then(|| forbidden(&format!("{what} hanya boleh owner/HR.")))
    };
    let body = body_json(&request);
    let mut audit_meta = json!({});
    let done = match (resource.as_str(), action.as_str()) {
        ("announcements", "publish" | "archive" | "pin" | "unpin") => {
            let item = repo::announcement_json(id).await;
            if item.is_null() {
                return not_found("Pengumuman tidak ditemukan.");
            }
            if !admin_like && item["created_by"].as_i64() != Some(uid(&user)) {
                return forbidden("Pengumuman hanya boleh dikelola pembuat manager atau owner/HR.");
            }
            let current_status = item["status"].as_str().unwrap_or_default();
            let result = match action.as_str() {
                "publish" => {
                    if item["expires_at"].as_str().is_some_and(|value| {
                        &value[..10.min(value.len())] < clock::now_wib().0.as_str()
                    }) {
                        return conflict(
                            "Pengumuman sudah kedaluwarsa; perpanjang tanggal kedaluwarsa dulu.",
                        );
                    }
                    let updated = repo::set_announcement_status(id, "published").await;
                    if updated > 0 && current_status != "published" {
                        let published = repo::announcement_json(id).await;
                        notify_announcement_published(&published, uid(&user)).await;
                    }
                    updated
                }
                "archive" => repo::set_announcement_status(id, "archived").await,
                "pin" => repo::set_announcement_pinned(id, true).await,
                _ => repo::set_announcement_pinned(id, false).await,
            };
            audit_meta = json!({"previous_status": current_status});
            result
        }
        ("assets", "maintenance") => {
            let asset = repo::asset_json(id).await;
            if asset.is_null() {
                return not_found("Aset tidak ditemukan.");
            }
            if asset["status"].as_str() == Some("borrowed") {
                return conflict("Aset sedang dipinjam, tidak bisa masuk perawatan.");
            }
            if asset["status"].as_str() == Some("retired") {
                return conflict("Aset sudah dipensiunkan.");
            }
            let condition =
                match condition_input(&body, &["condition"], asset["condition"].as_str()) {
                    Ok(v) => v,
                    Err(r) => return r,
                };
            audit_meta = json!({"condition": condition, "note": str_field(&body, "note")});
            repo::update_asset_status(id, "maintenance", &condition).await
        }
        ("assets", "return") => {
            // Delegasi handler bersama: body returned_at/
            // return_date/condition/note/bukti kembali sama
            // persis dengan /api/asset-loans/{id}/return.
            let Some(loan_id) = repo::active_loan_id_for_asset(id).await else {
                return conflict("Aset ini tidak sedang dipinjam.");
            };
            return super::v020_hr::asset_loan_return_for(request, loan_id).await;
        }
        ("surveys", "activate" | "close") => {
            let survey = repo::survey_json(id).await;
            if survey.is_null() {
                return not_found("Survei tidak ditemukan.");
            }
            if !admin_like && survey["created_by"].as_i64() != Some(uid(&user)) {
                return forbidden("Survei hanya boleh dikelola pembuat manager atau owner/HR.");
            }
            let current_status = survey["status"].as_str().unwrap_or_default();
            let target = if action == "activate" {
                "active"
            } else {
                "closed"
            };
            if current_status != target
                && !matches!(
                    (current_status, target),
                    ("draft", "active") | ("active", "closed") | ("closed", "active")
                )
            {
                return conflict(&format!(
                    "Survei tidak bisa berpindah dari {current_status} ke {target}."
                ));
            }
            audit_meta = json!({"previous_status": current_status, "status": target});
            repo::update_survey_status(id, target).await
        }
        ("payslips", "issue" | "publish" | "pay" | "pdf") => {
            if let Some(r) = require_admin("Slip gaji") {
                return r;
            }
            let slip = repo::payslip_json(id).await;
            if slip.is_null() {
                return not_found("Slip gaji tidak ditemukan.");
            }
            match action.as_str() {
                "issue" | "publish" => {
                    if slip["status"].as_str() == Some("paid") {
                        return conflict("Slip sudah dibayar, tidak bisa diterbitkan ulang.");
                    }
                    audit_meta = json!({"status": "published"});
                    repo::set_payslip_status(id, "published").await
                }
                "pay" => {
                    if !matches!(slip["status"].as_str(), Some("published" | "paid")) {
                        return conflict("Slip harus diterbitkan dulu sebelum dibayar.");
                    }
                    // pay_date dashboard disimpan; absen
                    // mempertahankan tanggal lama (setter repo).
                    let pay_date = match datetime_alias_input(
                        &body,
                        &["pay_date", "paid_at"],
                        "Tanggal bayar slip gaji",
                    ) {
                        Ok(Some(value)) => value.map(|v| v[..10].to_string()),
                        Ok(None) => None,
                        Err(r) => return r,
                    };
                    let effective = pay_date
                        .clone()
                        .or_else(|| slip["pay_date"].as_str().map(str::to_string));
                    audit_meta = json!({"status": "paid", "pay_date": effective});
                    let updated = repo::set_payslip_paid(id, pay_date.as_deref()).await;
                    if updated > 0 && slip["status"].as_str() != Some("paid") {
                        db::notify(
                            slip["user_id"].as_i64().unwrap_or_default(),
                            "Slip gaji dibayar",
                            &format!(
                                "Slip gaji periode {} sudah dibayar.",
                                slip["period"].as_str().unwrap_or_default()
                            ),
                            "system",
                        )
                        .await;
                    }
                    updated
                }
                _ => {
                    if slip["status"].as_str() == Some("draft") {
                        return conflict("Slip masih draf, terbitkan dulu sebelum PDF dibuat.");
                    }
                    1
                }
            }
        }
        ("tasks", "complete") => {
            let task = repo::task_json(id).await;
            if task.is_null() {
                return not_found("Tugas tidak ditemukan.");
            }
            let is_assigner = task["assigned_by"].as_i64() == Some(uid(&user));
            let assignee_ok = match task["assignee_id"].as_i64() {
                Some(assignee_id) => can_decide_for(&user, assignee_id).await,
                None => admin_like,
            };
            if !is_assigner && !assignee_ok {
                return forbidden(
                    "Hanya pemberi tugas/atasan karyawan yang boleh menyelesaikan tugas ini.",
                );
            }
            if task["status"].as_str() != Some("submitted") && !admin_like {
                return conflict("Tugas belum dikumpulkan, belum bisa dinyatakan selesai.");
            }
            if task["status"].as_str() == Some("cancelled") {
                return conflict("Tugas sudah dibatalkan.");
            }
            audit_meta = json!({"status": "done", "note": str_field(&body, "note")});
            repo::update_task_fields(
                id,
                &repo::TaskFieldsUpdate {
                    title: task["title"].as_str().unwrap_or_default(),
                    description: task["description"].as_str().unwrap_or_default(),
                    assignee_id: task["assignee_id"].as_i64(),
                    division_id: task["division_id"].as_i64(),
                    deadline: task["deadline"].as_str(),
                    priority: task["priority"].as_str().unwrap_or("normal"),
                    status: "done",
                    progress_percent: 100,
                },
            )
            .await
        }
        (_, "delete") => {
            if let Some(r) = require_admin("Penghapusan data HR") {
                return r;
            }
            // Guard relasi/status: jangan cascade data penting.
            let (table, blocked) = match resource.as_str() {
                "wfh" => (
                    "wfh_requests",
                    matches!(
                        repo::row_status("wfh_requests", id).await.as_deref(),
                        Some("disetujui")
                    )
                    .then_some("WFH yang sudah disetujui tidak boleh dihapus (jejak absensi)."),
                ),
                "tasks" => (
                    "tasks",
                    (repo::related_count("task_progress_reports", "task_id", id).await > 0)
                        .then_some("Tugas masih punya laporan progress; batalkan tugasnya, jangan dihapus."),
                ),
                "progress" => (
                    "task_progress_reports",
                    matches!(
                        repo::row_status("task_progress_reports", id).await.as_deref(),
                        Some("disetujui")
                    )
                    .then_some("Laporan progress yang sudah dinilai tidak boleh dihapus."),
                ),
                "reimbursements" => (
                    "reimbursements",
                    matches!(
                        repo::row_status("reimbursements", id).await.as_deref(),
                        Some("disetujui" | "paid")
                    )
                    .then_some("Reimbursement yang sudah disetujui/dibayar tidak boleh dihapus."),
                ),
                "assets" => (
                    "assets",
                    (repo::related_count("asset_loans", "asset_id", id).await > 0)
                        .then_some("Aset masih punya riwayat peminjaman; pensiunkan statusnya, jangan dihapus."),
                ),
                "surveys" => (
                    "surveys",
                    (repo::related_count("survey_responses", "survey_id", id).await > 0)
                        .then_some("Survei sudah punya respons; tutup surveinya, jangan dihapus."),
                ),
                "payslips" => (
                    "payslips",
                    matches!(
                        repo::row_status("payslips", id).await.as_deref(),
                        Some("published" | "paid")
                    )
                    .then_some("Slip yang sudah diterbitkan/dibayar tidak boleh dihapus."),
                ),
                "asset-loans" => (
                    "asset_loans",
                    (repo::row_status("asset_loans", id).await.as_deref() != Some("returned"))
                        .then_some("Peminjaman yang belum dikembalikan tidak boleh dihapus."),
                ),
                "overtime-attendance" | "overtime-sessions" => (
                    "overtime_sessions",
                    (repo::related_count("overtime_sessions", "overtime_id", id).await > 0
                        || repo::overtime_session_json(id).await["overtime_id"]
                            .as_i64()
                            .is_some())
                    .then_some("Sesi lembur sudah terhubung baris lembur resmi; tidak boleh dihapus."),
                ),
                _ => return validation("Resource ini tidak bisa dihapus."),
            };
            if let Some(message) = blocked {
                return conflict(message);
            }
            repo::delete_by_id(table, id).await
        }
        _ => return validation("Aksi tidak dikenal untuk resource ini."),
    };
    if done == 0 {
        return not_found("Data tidak ditemukan.");
    }
    audit(
        &user,
        &format!("{resource}.{action}"),
        &resource,
        Some(id),
        "",
        str_field(&body, "note"),
        audit_meta,
    )
    .await;
    // Item presenter terbaru untuk round-trip dashboard.
    let item = match resource.as_str() {
        "announcements" => repo::announcement_json(id).await,
        "assets" => repo::asset_json(id).await,
        "surveys" => repo::survey_json(id).await,
        "payslips" => repo::payslip_json(id).await,
        "tasks" => repo::task_json(id).await,
        _ => json!(null),
    };
    secure_resp(
        &request,
        200,
        json!({"message": "Berhasil.", "item": item, "data": item}),
    )
}
