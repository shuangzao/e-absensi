//! Handler v0.2.0 bagian utama: chat ejabberd (token + kontak +
//! grup divisi), divisi, WFH, tugas + laporan progress,
//! pengumuman, dan dokumen karyawan terproteksi.

use laravel::prelude::*;
use serde_json::{json, Value};

use super::v020_common::*;
use crate::domain::hr::{decision_label, task_transition_allowed};
use crate::http::handlers::{attachment_from_body, body_json, err_code, query_param, user_json};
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
        }),
    )
}

/// GET /api/chat/contacts — karyawan approved + grup divisi (MUC).
pub async fn chat_contacts(request: Request) -> Response {
    let user = match require_auth(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let contacts: Vec<Value> = repo::contacts()
        .await
        .into_iter()
        .map(|mut contact| {
            let id = contact["id"].as_i64().unwrap_or_default();
            contact["jid"] = json!(xmpp::jid_for(id));
            contact["is_self"] = json!(id == uid(&user));
            contact
        })
        .collect();
    let mut groups = vec![json!({
        "id": "all",
        "name": "Semua Karyawan",
        "jid": format!("perusahaan@{}", xmpp::muc_domain()),
        "type": "muc",
    })];
    for division in repo::divisions_list().await {
        let id = division["id"].as_i64().unwrap_or_default();
        groups.push(json!({
            "id": id,
            "name": division["name"],
            "jid": format!("division-{id}@{}", xmpp::muc_domain()),
            "type": "muc",
            "member_count": division["member_count"],
            "supervisor_id": division["supervisor_id"],
            "is_member": user["division_id"].as_i64() == Some(id),
        }));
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
) -> Result<(String, Option<String>, String, Option<i64>), Response> {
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
    Ok((name, code, description, supervisor_id))
}

pub async fn divisions_create(request: Request) -> Response {
    let user = match require_admin_like(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let body = body_json(&request);
    let (name, code, description, supervisor_id) = match division_input(&body, None).await {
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
            audit(
                &user,
                "division.create",
                "division",
                Some(id),
                "",
                "",
                json!({"name": name}),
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
    let (name, code, description, supervisor_id) = match division_input(&body, Some(&current)).await
    {
        Ok(v) => v,
        Err(r) => return r,
    };
    if repo::update_division(id, &name, code.as_deref(), &description, supervisor_id).await == 0 {
        return conflict("Divisi gagal diperbarui (nama/kode mungkin sudah dipakai).");
    }
    audit(
        &user,
        "division.update",
        "division",
        Some(id),
        "",
        "",
        json!({"name": name}),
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
    let start = str_field(&body, "start_date");
    let end = opt_str_field(&body, "end_date").unwrap_or(start);
    let reason = str_field(&body, "reason");
    let location_note = str_field(&body, "location_note");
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
    match repo::insert_wfh_checked(uid(&user), start, end, reason, location_note).await {
        repo::WfhInsert::Created(id) => {
            notify_infra::notify_approvers(
                uid(&user),
                "Pengajuan WFH menunggu persetujuan",
                &format!(
                    "{} mengajukan WFH {start} s.d. {end}: {reason}",
                    user["name"].as_str().unwrap_or("Karyawan")
                ),
                "approval",
                false,
            )
            .await;
            secure_resp(
                &request,
                201,
                json!({
                    "message": "Pengajuan WFH terkirim dan menunggu persetujuan atasan/admin.",
                    "wfh": repo::wfh_json(id).await,
                }),
            )
        }
        repo::WfhInsert::Overlap => {
            conflict("Sudah ada pengajuan WFH pending/disetujui pada tanggal tersebut.")
        }
        repo::WfhInsert::Failed => err_code(500, "server_error", "Pengajuan WFH gagal disimpan."),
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
    let user = match require_approver(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let items = repo::wfh_list_pending(uid(&user), role_of(&user).can_approve_any()).await;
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
    let user = match require_approver(request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let Some(id) = path_id(request, 2) else {
        return not_found("Pengajuan WFH tidak ditemukan.");
    };
    let Some((owner_id, status)) = repo::wfh_owner(id).await else {
        return not_found("Pengajuan WFH tidak ditemukan.");
    };
    if !can_decide_for(&user, owner_id).await {
        return forbidden("Kamu hanya boleh memutuskan WFH bawahan langsung/anggota divisimu.");
    }
    if status != "pending" {
        return err_code(
            409,
            "already_reviewed",
            "Pengajuan WFH ini sudah diputuskan sebelumnya.",
        );
    }
    let body = body_json(request);
    let note = str_field(&body, "note");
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
    let user = match require_approver(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let body = body_json(&request);
    let title = str_field(&body, "title");
    if title.is_empty() || title.chars().count() > 200 {
        return validation("Judul tugas wajib diisi (maks 200 karakter).");
    }
    // Form generik Android tidak memilih penerima: tugas menjadi
    // tugas diri sendiri pemberi (tetap tercatat + bisa dinilai).
    let division_id = body["division_id"].as_i64();
    let assignee_id = body["assignee_id"]
        .as_i64()
        .or_else(|| division_id.is_none().then(|| uid(&user)));
    if let Some(assignee_id) = assignee_id {
        if user_json(assignee_id).await.is_null() {
            return validation("Karyawan tujuan tugas tidak ditemukan.");
        }
        if !can_assign_to(&user, assignee_id).await {
            return forbidden(
                "Kamu hanya boleh memberi tugas ke bawahan langsung/anggota divisimu.",
            );
        }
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
    if !["low", "normal", "high", "urgent"].contains(&priority) {
        return validation("Prioritas harus low, normal, high, atau urgent.");
    }
    let deadline = opt_str_field(&body, "deadline")
        .or_else(|| opt_str_field(&body, "due_date"))
        .or_else(|| opt_str_field(&body, "due_at"));
    if let Some(deadline) = deadline {
        if !clock::valid_date(deadline) {
            return validation("Deadline tugas tidak valid (YYYY-MM-DD).");
        }
    }
    if str_field(&body, "description").chars().count() > 5000 {
        return validation("Deskripsi tugas maksimal 5000 karakter.");
    }
    match repo::insert_task(&repo::NewTask {
        title,
        description: str_field(&body, "description"),
        assigned_by: uid(&user),
        assignee_id,
        division_id,
        deadline,
        priority,
    })
    .await
    {
        Some(id) => {
            audit(
                &user,
                "task.create",
                "task",
                Some(id),
                "",
                "",
                json!({
                    "assignee_id": assignee_id, "division_id": division_id, "title": title,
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
        None => err_code(500, "server_error", "Tugas gagal disimpan."),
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
    let attachment = match attachment_from_body(&body, uid(&user)) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let (evidence_name, evidence_path, evidence_mime) = match &attachment {
        Some(a) => (
            Some(a.name.as_str()),
            Some(a.path.as_str()),
            Some(a.mime.as_str()),
        ),
        None => (
            task["evidence_name"].as_str(),
            task["evidence_path"].as_str(),
            task["evidence_mime"].as_str(),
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
    repo::update_task(
        id,
        &repo::TaskUpdate {
            status: to,
            progress_percent: if to == "done" {
                100
            } else {
                task["progress_percent"].as_i64().unwrap_or(0)
            },
            evidence_name: task["evidence_name"].as_str(),
            evidence_path: task["evidence_path"].as_str(),
            evidence_mime: task["evidence_mime"].as_str(),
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

/// POST /api/tasks/{id}/progress {progress_percent, note, attachment?}
pub async fn tasks_progress_create(request: Request) -> Response {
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
    if ["done", "cancelled"].contains(&task["status"].as_str().unwrap_or_default()) {
        return conflict("Tugas sudah selesai/dibatalkan, laporan progress ditutup.");
    }
    let body = body_json(&request);
    let Some(progress) = body["progress_percent"]
        .as_i64()
        .filter(|v| (0..=100).contains(v))
    else {
        return validation("progress_percent wajib 0 sampai 100.");
    };
    let note = match str_field(&body, "note") {
        "" => str_field(&body, "description"),
        other => other,
    };
    if note.is_empty() || note.chars().count() > 2000 {
        return validation("Catatan progress wajib diisi (maks 2000 karakter).");
    }
    let attachment = match attachment_from_body(&body, uid(&user)) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let report_id = repo::insert_progress(&repo::NewProgress {
        task_id: id,
        user_id: uid(&user),
        progress_percent: progress,
        note,
        evidence_name: attachment.as_ref().map(|a| a.name.as_str()),
        evidence_path: attachment.as_ref().map(|a| a.path.as_str()),
        evidence_mime: attachment.as_ref().map(|a| a.mime.as_str()),
    })
    .await;
    let Some(report_id) = report_id else {
        if let Some(a) = &attachment {
            files::delete_upload("attachments", &a.path);
        }
        return err_code(500, "server_error", "Laporan progress gagal disimpan.");
    };
    // Cerminkan ke tugas: progress terbaru + status berjalan.
    let from = task["status"].as_str().unwrap_or("todo");
    let to = if progress >= 100 {
        "submitted"
    } else if from == "todo" || from == "revision" {
        "in_progress"
    } else {
        from
    };
    repo::update_task(
        id,
        &repo::TaskUpdate {
            status: to,
            progress_percent: progress,
            evidence_name: attachment
                .as_ref()
                .map(|a| a.name.as_str())
                .or_else(|| task["evidence_name"].as_str()),
            evidence_path: attachment
                .as_ref()
                .map(|a| a.path.as_str())
                .or_else(|| task["evidence_path"].as_str()),
            evidence_mime: attachment
                .as_ref()
                .map(|a| a.mime.as_str())
                .or_else(|| task["evidence_mime"].as_str()),
            completed_at: task["completed_at"].as_str().map(str::to_string),
            reviewed_by: task["reviewed_by"].as_i64(),
            reviewed_at: task["reviewed_at"].as_str().map(str::to_string),
            review_note: task["review_note"].as_str(),
            rating: task["rating"].as_i64(),
        },
    )
    .await;
    if let Some(assigner) = task["assigned_by"].as_i64() {
        if assigner != uid(&user) {
            db::notify(
                assigner,
                "Laporan progress tugas",
                &format!(
                    "{} melaporkan progress {progress}%: {}",
                    user["name"].as_str().unwrap_or("Karyawan"),
                    task["title"].as_str().unwrap_or_default()
                ),
                "approval",
            )
            .await;
        }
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
    // Audiens eksplisit dihormati: all | division | office.
    // Tanpa audiens, division_id/office_id menentukan; audiens
    // kantor TIDAK lagi jatuh menjadi semua karyawan.
    let division_id = body["division_id"].as_i64();
    let office_id = body["office_id"].as_i64();
    let audience = match opt_str_field(&body, "audience") {
        Some("all") => "all",
        Some("division") => "division",
        Some("office") => "office",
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
    let expires_at = opt_str_field(&body, "expires_at");
    if let Some(expires_at) = expires_at {
        if !clock::valid_date(expires_at) {
            return validation("Tanggal kedaluwarsa pengumuman tidak valid (YYYY-MM-DD).");
        }
    }
    let status = opt_str_field(&body, "status").unwrap_or("published");
    if !["draft", "published", "archived"].contains(&status) {
        return validation("Status pengumuman harus draft, published, atau archived.");
    }
    match repo::insert_announcement(&repo::NewAnnouncement {
        title,
        body: text,
        audience,
        division_id,
        office_id,
        created_by: uid(&user),
        pinned: body["pinned"].as_bool().unwrap_or(false),
        status,
        expires_at,
    })
    .await
    {
        Some(id) => {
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
            if status == "published"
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
        None => err_code(500, "server_error", "Pengumuman gagal disimpan."),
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
            "documents": repo::documents_for_user(uid(&user)).await,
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
            "documents": repo::documents_for_user(employee_id).await,
        }),
    )
}

/// POST /api/documents {title, category, user_id?, attachment_*}
/// Tanpa user_id = dokumen sendiri; user_id lain hanya owner/HR.
/// Berkas disimpan privat, unduh wajib token + pemilik/admin.
pub async fn documents_create(request: Request) -> Response {
    let user = match require_auth(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let body = body_json(&request);
    let owner_id = body["user_id"].as_i64().unwrap_or_else(|| uid(&user));
    if owner_id != uid(&user) && !role_of(&user).can_manage_users() {
        return forbidden("Hanya owner/HR yang boleh mengunggah dokumen untuk karyawan lain.");
    }
    if user_json(owner_id).await.is_null() {
        return validation("Karyawan pemilik dokumen tidak ditemukan.");
    }
    let title = str_field(&body, "title");
    if title.is_empty() || title.chars().count() > 200 {
        return validation("Judul dokumen wajib diisi (maks 200 karakter).");
    }
    if opt_str_field(&body, "category").is_some_and(|v| v.chars().count() > 64) {
        return validation("Kategori dokumen maksimal 64 karakter.");
    }
    if let Some(expires_at) = opt_str_field(&body, "expires_at") {
        if !clock::valid_date(expires_at) {
            return validation("Tanggal kedaluwarsa dokumen tidak valid (YYYY-MM-DD).");
        }
    }
    // Lampiran berkas bila dikirim; form generik Android hanya
    // mengirim judul+keterangan, disimpan sebagai berkas teks
    // privat agar dokumen tetap punya isi yang bisa diunduh.
    let (bytes, ext, mime, display_name) = match body["attachment_base64"]
        .as_str()
        .filter(|v| !v.trim().is_empty())
    {
        Some(base64) => {
            let decoded = match files::decode_upload(
                base64,
                body["attachment_mime"].as_str(),
                files::MAX_ATTACHMENT_BYTES,
                &["pdf", "docx", "jpg", "png", "webp"],
            ) {
                Ok(v) => v,
                Err(message) => return err_code(422, "attachment_invalid", &message),
            };
            let display_name = match files::sanitize_attachment_name(
                body["attachment_name"].as_str(),
                decoded.ext,
            ) {
                Ok(v) => v,
                Err(message) => return err_code(422, "attachment_invalid", &message),
            };
            (decoded.bytes, decoded.ext, decoded.mime, display_name)
        }
        None => {
            let text = match str_field(&body, "description") {
                "" => str_field(&body, "note"),
                other => other,
            };
            if text.is_empty() {
                return validation(
                    "Berkas dokumen (attachment_base64) atau keterangan wajib dikirim.",
                );
            }
            (
                format!("{title}\n\n{text}\n").into_bytes(),
                "txt",
                "text/plain",
                format!("{}.txt", title.replace(['/', '\\'], "-")),
            )
        }
    };
    let Some(path) =
        files::save_private_upload("documents", &format!("user-{owner_id}"), &bytes, ext)
    else {
        return err_code(500, "server_error", "Dokumen gagal disimpan di server.");
    };
    match repo::insert_document(&repo::NewDocument {
        user_id: owner_id,
        title,
        category: opt_str_field(&body, "category").unwrap_or("umum"),
        filename: &display_name,
        file_path: &path,
        mime,
        size_bytes: bytes.len() as i64,
        uploaded_by: uid(&user),
        expires_at: opt_str_field(&body, "expires_at"),
    })
    .await
    {
        Some(id) => {
            audit(
                &user,
                "document.create",
                "document",
                Some(id),
                "",
                "",
                json!({
                    "owner_id": owner_id, "title": title,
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
    if owner_id != uid(&user) && !role_of(&user).can_manage_users() {
        return forbidden("Dokumen ini hanya bisa diunduh pemiliknya atau owner/HR.");
    }
    let Some(bytes) = files::read_private_upload(
        "documents",
        document["file_path"].as_str().unwrap_or_default(),
    ) else {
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
    repo::delete_document(id).await;
    files::delete_private_upload(
        "documents",
        document["file_path"].as_str().unwrap_or_default(),
    );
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

fn hr_resource(request: &Request) -> String {
    request
        .path()
        .split('/')
        .filter(|part| !part.is_empty())
        .nth(2)
        .unwrap_or_default()
        .to_string()
}

fn merge_items(mut mine: Vec<Value>, extra: Vec<Value>) -> Vec<Value> {
    for item in extra {
        let id = item["id"].as_i64();
        if !mine.iter().any(|v| v["id"].as_i64() == id) {
            mine.push(item);
        }
    }
    mine
}

async fn mark_can_approve(user: &Value, items: &mut [Value]) {
    for item in items.iter_mut() {
        let pending = matches!(
            item["status"].as_str(),
            Some("pending" | "menunggu" | "submitted")
        );
        let owner = item["user_id"]
            .as_i64()
            .or_else(|| item["assignee_id"].as_i64())
            .unwrap_or_default();
        item["can_approve"] = json!(pending && can_decide_for(user, owner).await);
    }
}

/// GET /api/hr/{resource} -> {resource, items}
pub async fn hr_list(request: Request) -> Response {
    let user = match require_auth(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let resource = hr_resource(&request);
    let role = role_of(&user);
    let division_id = user["division_id"].as_i64();
    let admin_like = role.is_admin_like();
    let mut items = match resource.as_str() {
        "audit" => {
            if !admin_like {
                return forbidden("Log audit hanya untuk owner/HR.");
            }
            repo::audit_list(300).await
        }
        "wfh" if admin_like => repo::wfh_list_all().await,
        "wfh" => merge_items(
            repo::wfh_list_mine(uid(&user)).await,
            if role.can_approve() {
                repo::wfh_list_pending(uid(&user), role.can_approve_any()).await
            } else {
                Vec::new()
            },
        ),
        // Manager/supervisor TIDAK melihat semua: hanya diri,
        // bawahan langsung, divisi yang dipimpin. Owner/HR semua.
        "tasks" => repo::tasks_visible(uid(&user), led_division_id(&user).await, admin_like).await,
        "progress" => {
            repo::progress_visible(uid(&user), led_division_id(&user).await, admin_like).await
        }
        "announcements" => {
            repo::announcements_for(
                division_id,
                user["office_id"].as_i64(),
                admin_like,
                &clock::now_wib().0,
            )
            .await
        }
        "documents" if admin_like => repo::documents_all().await,
        "documents" => repo::documents_for_user(uid(&user)).await,
        "reimbursements" if admin_like => repo::reimbursements_all().await,
        "reimbursements" => merge_items(
            repo::reimbursements_mine(uid(&user)).await,
            if role.can_approve() {
                repo::reimbursements_for_approver(uid(&user), role.can_approve_any()).await
            } else {
                Vec::new()
            },
        ),
        "assets" => repo::assets_list().await,
        "surveys" => repo::surveys_list(admin_like).await,
        "overtime-attendance" | "overtime-sessions" if admin_like => {
            repo::overtime_sessions_all().await
        }
        "overtime-attendance" | "overtime-sessions" => merge_items(
            repo::overtime_sessions_mine(uid(&user)).await,
            if role.can_approve() {
                repo::overtime_sessions_pending(uid(&user), role.can_approve_any()).await
            } else {
                Vec::new()
            },
        ),
        "divisions" => repo::divisions_list().await,
        "payslips" if admin_like => repo::payslips_admin(None).await,
        // Non-admin: metadata terkunci saja (patch audit v0.2.0);
        // nominal/komponen hanya lewat unlock wajah+PIN.
        "payslips" => repo::payslips_mine(uid(&user))
            .await
            .into_iter()
            .map(repo::payslip_locked_json)
            .collect(),
        _ => return not_found("Resource HR tidak dikenal."),
    };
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
                "payslips" => format!("Slip gaji {}", item["period"].as_str().unwrap_or_default()),
                "divisions" => item["name"].as_str().unwrap_or_default().to_string(),
                _ => String::new(),
            });
        }
    }
    mark_can_approve(&user, &mut items).await;
    if resource == "payslips" && admin_like {
        for item in items.iter_mut() {
            if item["status"].as_str() == Some("published") {
                item["status"] = json!("issued");
            }
        }
    }
    // Filter panel admin: search/status/action + pagination.
    if let Some(status) = query_param(&request, "status").filter(|v| !v.is_empty()) {
        items.retain(|item| item["status"].as_str() == Some(status.as_str()));
    }
    if let Some(action) = query_param(&request, "action").filter(|v| !v.is_empty()) {
        items.retain(|item| {
            item["action"]
                .as_str()
                .is_some_and(|v| v == action || v.starts_with(&format!("{action}.")))
        });
    }
    if let Some(search) = query_param(&request, "search").filter(|v| !v.is_empty()) {
        // Cari hanya field teks aman, bukan seluruh JSON (nominal
        // slip/field sensitif tidak boleh bisa ditebak lewat search).
        let needle = search.to_lowercase();
        items.retain(|item| {
            [
                "title",
                "name",
                "employee_name",
                "period",
                "status",
                "code",
                "category",
                "description",
                "reason",
                "action",
            ]
            .iter()
            .any(|key| {
                item[*key]
                    .as_str()
                    .is_some_and(|v| v.to_lowercase().contains(&needle))
            })
        });
    }
    let total = items.len();
    let page = query_param(&request, "page")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(1)
        .max(1);
    let per_page = query_param(&request, "per_page")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(50)
        .clamp(1, 200);
    let total_pages = total.div_ceil(per_page).max(1);
    let page_items: Vec<Value> = items
        .into_iter()
        .skip((page - 1) * per_page)
        .take(per_page)
        .collect();
    secure_resp(
        &request,
        200,
        json!({
            "resource": resource,
            "items": page_items,
            "data": page_items,
            "meta": {
                "total": total, "page": page, "per_page": per_page,
                "total_pages": total_pages,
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
        "overtime-attendance" => super::handlers::create_overtime(request).await,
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
    let title = str_field(&body, "title");
    if title.is_empty() {
        return validation("Judul progress wajib diisi.");
    }
    let Some(task_id) = repo::insert_task(&repo::NewTask {
        title,
        description: str_field(&body, "description"),
        assigned_by: user["supervisor_id"].as_i64().unwrap_or_else(|| uid(&user)),
        assignee_id: Some(uid(&user)),
        division_id: user["division_id"].as_i64(),
        deadline: None,
        priority: "normal",
    })
    .await
    else {
        return err_code(500, "server_error", "Laporan progress gagal disimpan.");
    };
    // Teruskan ke handler kanonik dengan task_id disisipkan lewat
    // path tidak mungkin; catat langsung memakai repo yang sama.
    let progress = body["progress_percent"].as_i64().unwrap_or(0).clamp(0, 100);
    let note = match str_field(&body, "note") {
        "" => str_field(&body, "description"),
        other => other,
    };
    let note = if note.is_empty() { title } else { note };
    let Some(report_id) = repo::insert_progress(&repo::NewProgress {
        task_id,
        user_id: uid(&user),
        progress_percent: progress,
        note,
        evidence_name: None,
        evidence_path: None,
        evidence_mime: None,
    })
    .await
    else {
        return err_code(500, "server_error", "Laporan progress gagal disimpan.");
    };
    repo::update_task(
        task_id,
        &repo::TaskUpdate {
            status: if progress >= 100 {
                "submitted"
            } else {
                "in_progress"
            },
            progress_percent: progress,
            evidence_name: None,
            evidence_path: None,
            evidence_mime: None,
            completed_at: None,
            reviewed_by: None,
            reviewed_at: None,
            review_note: None,
            rating: None,
        },
    )
    .await;
    if let Some(supervisor) = user["supervisor_id"].as_i64() {
        db::notify(
            supervisor,
            "Laporan progress pekerjaan",
            &format!(
                "{} melaporkan progress {progress}%: {title}",
                user["name"].as_str().unwrap_or("Karyawan")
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
            "progress": repo::progress_json(report_id).await,
            "task": repo::task_json(task_id).await,
        }),
    )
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
        ("announcements" | "documents" | "assets" | "surveys" | "divisions" | "payslips", _) => {
            validation("Resource ini tidak memakai persetujuan.")
        }
        _ => not_found("Resource HR tidak dikenal."),
    }
}

/// POST /api/hr/{resource}/{id} — ubah (panel admin).
/// RBAC per resource: pengumuman/aset/survei hanya owner/HR
/// (manager tidak lagi mengedit semua data HR); tugas hanya
/// pemberi tugas/atasan penerima/owner/HR; slip by id owner/HR.
pub async fn hr_update(request: Request) -> Response {
    let resource = hr_resource(&request);
    let Some(id) = path_id(&request, 2) else {
        return not_found("Data tidak ditemukan.");
    };
    match resource.as_str() {
        "divisions" => return divisions_update(request).await,
        "payslips" => return super::v020_hr::payslips_admin_update(request, id).await,
        _ => {}
    }
    let user = match require_manager(&request).await {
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
    let updated = match resource.as_str() {
        "announcements" => {
            if !admin_like {
                return forbidden("Pengumuman hanya boleh diubah owner/HR.");
            }
            let current = repo::announcement_json(id).await;
            if current.is_null() {
                return not_found("Pengumuman tidak ditemukan.");
            }
            let title = pick("title", &current);
            let text = pick("body", &current);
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
            let audience = opt_str_field(&body, "audience")
                .unwrap_or_else(|| current["audience"].as_str().unwrap_or("all"));
            if !["all", "division", "office"].contains(&audience) {
                return validation("Audiens harus all, division, atau office.");
            }
            let division_id = if audience == "division" {
                match body["division_id"]
                    .as_i64()
                    .or_else(|| current["division_id"].as_i64())
                {
                    Some(division_id) if repo::division_exists(division_id).await => {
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
                    .or_else(|| current["office_id"].as_i64())
                {
                    Some(office_id)
                        if crate::repositories::offices::office_exists(office_id).await =>
                    {
                        Some(office_id)
                    }
                    _ => return validation("Pengumuman kantor wajib memilih kantor yang ada."),
                }
            } else {
                None
            };
            let expires_at =
                opt_str_field(&body, "expires_at").or_else(|| current["expires_at"].as_str());
            if expires_at.is_some_and(|v| !clock::valid_date(v)) {
                return validation("Tanggal kedaluwarsa pengumuman tidak valid.");
            }
            repo::update_announcement(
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
                    expires_at,
                },
            )
            .await
        }
        "assets" => {
            if !admin_like {
                return forbidden("Aset hanya boleh diubah owner/HR.");
            }
            let current = repo::asset_json(id).await;
            if current.is_null() {
                return not_found("Aset tidak ditemukan.");
            }
            let code = pick("code", &current);
            let name = pick("name", &current);
            let category = pick("category", &current);
            let serial = pick("serial_number", &current);
            let condition = pick("condition", &current);
            let status = pick("status", &current);
            let notes = pick("notes", &current);
            if code.is_empty()
                || too_long(&code, 64)
                || name.is_empty()
                || too_long(&name, 200)
                || too_long(&category, 100)
                || too_long(&serial, 128)
                || too_long(&notes, 1000)
            {
                return validation("Data aset tidak valid.");
            }
            if !["baik", "rusak_ringan", "rusak_berat", "hilang"].contains(&condition.as_str()) {
                return validation("Kondisi aset tidak dikenal.");
            }
            if !["available", "borrowed", "maintenance", "retired"].contains(&status.as_str()) {
                return validation("Status aset tidak dikenal.");
            }
            // Aset sedang dipinjam tidak boleh statusnya diubah
            // manual menjadi available/retired (loan aktif yatim).
            if current["status"].as_str() == Some("borrowed") && status != "borrowed" {
                return conflict("Aset sedang dipinjam; kembalikan dulu sebelum status diubah.");
            }
            repo::update_asset(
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
            .await
        }
        "surveys" => {
            if !admin_like {
                return forbidden("Survei hanya boleh diubah owner/HR.");
            }
            let current = repo::survey_json(id).await;
            if current.is_null() {
                return not_found("Survei tidak ditemukan.");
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
            let starts_at =
                opt_str_field(&body, "starts_at").or_else(|| current["starts_at"].as_str());
            let ends_at = opt_str_field(&body, "ends_at").or_else(|| current["ends_at"].as_str());
            if starts_at.is_some_and(|v| !clock::valid_date(v))
                || ends_at.is_some_and(|v| !clock::valid_date(v))
                || matches!((starts_at, ends_at), (Some(a), Some(b)) if b < a)
            {
                return validation("Rentang tanggal survei tidak valid.");
            }
            let questions_json = if body["questions"].is_array() {
                let questions = &body["questions"];
                if questions.as_array().is_some_and(|q| q.len() > 100) {
                    return validation("Pertanyaan survei maksimal 100.");
                }
                questions.to_string()
            } else if let Some(text) = body["questions"].as_str().filter(|v| !v.trim().is_empty()) {
                if text.chars().count() > 20000 {
                    return validation("Pertanyaan survei terlalu panjang.");
                }
                json!(text
                    .lines()
                    .map(str::trim)
                    .filter(|v| !v.is_empty())
                    .map(|line| json!({"text": line, "type": "text"}))
                    .collect::<Vec<_>>())
                .to_string()
            } else {
                current["questions"].to_string()
            };
            repo::update_survey(
                id,
                &repo::SurveyUpdate {
                    title: &title,
                    description: &description,
                    questions_json,
                    anonymous: body["anonymous"]
                        .as_bool()
                        .unwrap_or_else(|| current["anonymous"].as_bool().unwrap_or(false)),
                    status: &status,
                    starts_at,
                    ends_at,
                },
            )
            .await
        }
        "tasks" => {
            let current = repo::task_json(id).await;
            if current.is_null() {
                return not_found("Tugas tidak ditemukan.");
            }
            // Hanya pemberi tugas, atasan penerima, owner/HR.
            let is_assigner = current["assigned_by"].as_i64() == Some(uid(&user));
            let assignee_ok = match current["assignee_id"].as_i64() {
                Some(assignee_id) => can_decide_for(&user, assignee_id).await,
                None => admin_like,
            };
            if !is_assigner && !assignee_ok {
                return forbidden("Kamu hanya boleh mengubah tugas yang kamu berikan/awasi.");
            }
            let title = pick("title", &current);
            let description = pick("description", &current);
            let priority = pick("priority", &current);
            if title.is_empty() || too_long(&title, 200) || too_long(&description, 5000) {
                return validation("Judul/deskripsi tugas tidak valid.");
            }
            if !["low", "normal", "high", "urgent"].contains(&priority.as_str()) {
                return validation("Prioritas harus low, normal, high, atau urgent.");
            }
            let status = match pick("status", &current).as_str() {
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
            // Selesai/revisi hanya lewat review, bukan edit generik,
            // kecuali owner/HR mengoreksi data.
            if ["done", "revision"].contains(&status.as_str())
                && current["status"].as_str() != Some(status.as_str())
                && !admin_like
            {
                return forbidden("Status selesai/revisi ditentukan lewat review tugas.");
            }
            let assignee_id = body["assignee_id"]
                .as_i64()
                .or_else(|| current["assignee_id"].as_i64());
            if let Some(assignee_id) = assignee_id {
                if user_json(assignee_id).await.is_null() {
                    return validation("Karyawan tujuan tugas tidak ditemukan.");
                }
                if !can_assign_to(&user, assignee_id).await {
                    return forbidden("Kamu hanya boleh menugaskan bawahan/anggota divisimu.");
                }
            }
            let division_id = body["division_id"]
                .as_i64()
                .or_else(|| current["division_id"].as_i64());
            if let Some(division_id) = division_id {
                if !repo::division_exists(division_id).await {
                    return validation("Divisi tujuan tugas tidak ditemukan.");
                }
            }
            let deadline = opt_str_field(&body, "due_at")
                .or_else(|| opt_str_field(&body, "deadline"))
                .or_else(|| current["deadline"].as_str());
            if deadline.is_some_and(|v| !clock::valid_date(v)) {
                return validation("Deadline tugas tidak valid (YYYY-MM-DD).");
            }
            repo::update_task_fields(
                id,
                &repo::TaskFieldsUpdate {
                    title: &title,
                    description: &description,
                    assignee_id,
                    division_id,
                    deadline,
                    priority: &priority,
                    status: &status,
                    progress_percent: body["progress_percent"]
                        .as_i64()
                        .unwrap_or_else(|| current["progress_percent"].as_i64().unwrap_or(0))
                        .clamp(0, 100),
                },
            )
            .await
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
        json!({}),
    )
    .await;
    secure_resp(&request, 200, json!({"message": "Data diperbarui."}))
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
    let done = match (resource.as_str(), action.as_str()) {
        ("announcements", "publish" | "archive" | "pin" | "unpin") => {
            if let Some(r) = require_admin("Pengumuman") {
                return r;
            }
            match action.as_str() {
                "publish" => repo::set_announcement_status(id, "published").await,
                "archive" => repo::set_announcement_status(id, "archived").await,
                "pin" => repo::set_announcement_pinned(id, true).await,
                _ => repo::set_announcement_pinned(id, false).await,
            }
        }
        ("assets", "maintenance") => {
            if let Some(r) = require_admin("Aset") {
                return r;
            }
            let asset = repo::asset_json(id).await;
            if asset.is_null() {
                return not_found("Aset tidak ditemukan.");
            }
            if asset["status"].as_str() == Some("borrowed") {
                return conflict("Aset sedang dipinjam, tidak bisa masuk perawatan.");
            }
            repo::update_asset_status(
                id,
                "maintenance",
                asset["condition"].as_str().unwrap_or("baik"),
            )
            .await
        }
        ("assets", "return") => {
            if let Some(r) = require_admin("Pengembalian aset") {
                return r;
            }
            let Some(loan_id) = repo::active_loan_id_for_asset(id).await else {
                return conflict("Aset ini tidak sedang dipinjam.");
            };
            let asset = repo::asset_json(id).await;
            repo::return_asset_loan_atomic(loan_id, asset["condition"].as_str().unwrap_or("baik"))
                .await
        }
        ("surveys", "activate" | "close") => {
            if let Some(r) = require_admin("Survei") {
                return r;
            }
            repo::update_survey_status(
                id,
                if action == "activate" {
                    "active"
                } else {
                    "closed"
                },
            )
            .await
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
                    repo::set_payslip_status(id, "published").await
                }
                "pay" => {
                    if !matches!(slip["status"].as_str(), Some("published" | "paid")) {
                        return conflict("Slip harus diterbitkan dulu sebelum dibayar.");
                    }
                    repo::set_payslip_status(id, "paid").await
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
        "",
        json!({}),
    )
    .await;
    secure_resp(&request, 200, json!({"message": "Berhasil."}))
}
