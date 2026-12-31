//! Helper bersama handler v0.2.0: guard RBAC, lingkup keputusan
//! atasan (bawahan langsung + anggota divisi yang dipimpin),
//! audit + log terstruktur, dan validasi field sederhana.

use laravel::prelude::*;
use serde_json::{Value, json};

use crate::domain::rbac::Role;
use crate::http::handlers::{auth, err_code, resp, unauthorized, user_json, with_hsts};
use crate::repositories::v020 as repo;
use crate::services::ops_log;

pub fn role_of(user: &Value) -> Role {
    Role::parse(user["role"].as_str().unwrap_or_default())
}

pub fn uid(user: &Value) -> i64 {
    user["id"].as_i64().unwrap_or_default()
}

pub async fn require_auth(request: &Request) -> Result<Value, Response> {
    if let Some(user) = auth(request).await {
        return Ok(user);
    }
    // Panel admin Inertia memakai cookie sesi HttpOnly
    // SameSite=Lax dengan token yang sama; terima hanya untuk
    // akun admin-like agar halaman HR admin bisa memanggil API.
    if let Some(token) = request.cookie("eabsensi_admin") {
        if let Some(user) = crate::repositories::users::user_by_token(token.trim()).await {
            if role_of(&user).is_admin_like() {
                return Ok(user);
            }
        }
    }
    Err(unauthorized())
}

pub async fn require_admin_like(request: &Request) -> Result<Value, Response> {
    let user = require_auth(request).await?;
    if role_of(&user).is_admin_like() {
        Ok(user)
    } else {
        Err(err_code(
            403,
            "admin_only",
            "Hanya owner/HR yang boleh mengakses ini.",
        ))
    }
}

pub async fn require_manager(request: &Request) -> Result<Value, Response> {
    let user = require_auth(request).await?;
    if role_of(&user).can_manage_content() {
        Ok(user)
    } else {
        Err(err_code(
            403,
            "manager_only",
            "Hanya manager/HR/owner yang boleh mengelola ini.",
        ))
    }
}

pub async fn require_approver(request: &Request) -> Result<Value, Response> {
    let user = require_auth(request).await?;
    if role_of(&user).can_approve() || user["is_supervisor"].as_bool() == Some(true) {
        Ok(user)
    } else {
        Err(err_code(
            403,
            "approver_only",
            "Hanya atasan/HR/owner yang boleh memutuskan pengajuan.",
        ))
    }
}

pub async fn require_owner(request: &Request) -> Result<Value, Response> {
    let user = require_auth(request).await?;
    if role_of(&user).can_operate_system() {
        Ok(user)
    } else {
        Err(err_code(
            403,
            "owner_only",
            "Hanya owner yang boleh melakukan operasi sistem ini.",
        ))
    }
}

/// Bolehkan aktor memutuskan pengajuan milik `owner_id`?
/// Owner/HR: semua. Manager/supervisor: bawahan langsung atau
/// anggota divisi yang ia pimpin. Tidak pernah untuk diri sendiri
/// kecuali owner/HR (pengajuan sendiri tetap butuh orang lain
/// bila aktor bukan owner/HR).
pub async fn can_decide_for(actor: &Value, owner_id: i64) -> bool {
    let role = role_of(actor);
    if role.can_approve_any() {
        return true;
    }
    if !role.can_approve() && actor["is_supervisor"].as_bool() != Some(true) {
        return false;
    }
    if uid(actor) == owner_id {
        return false;
    }
    let owner = user_json(owner_id).await;
    if owner["supervisor_id"].as_i64() == Some(uid(actor)) {
        return true;
    }
    match owner["division_id"].as_i64() {
        Some(division_id) => repo::division_supervisor_id(division_id).await == Some(uid(actor)),
        None => false,
    }
}

/// Bolehkan aktor memberi tugas/menilai `target_id`? Sama seperti
/// can_decide_for, ditambah memberi tugas ke diri sendiri boleh
/// untuk atasan (tugas pribadi yang tercatat).
pub async fn can_assign_to(actor: &Value, target_id: i64) -> bool {
    if uid(actor) == target_id {
        return role_of(actor).can_assign_tasks();
    }
    can_decide_for(actor, target_id).await
}

pub fn path_id(request: &Request, segment: usize) -> Option<i64> {
    let parts: Vec<&str> = request
        .path()
        .split('/')
        .filter(|part| !part.is_empty())
        .collect();
    parts
        .get(segment)
        .and_then(|part| part.parse::<i64>().ok())
        // Rute generik Android api/hr/{resource}/{id}/approve: id
        // bukan di segmen yang sama dengan rute kanonik.
        .or_else(|| {
            parts
                .iter()
                .skip(2)
                .find_map(|part| part.parse::<i64>().ok())
        })
}

pub fn str_field<'a>(body: &'a Value, key: &str) -> &'a str {
    body[key].as_str().unwrap_or_default().trim()
}

pub fn opt_str_field<'a>(body: &'a Value, key: &str) -> Option<&'a str> {
    body[key].as_str().map(str::trim).filter(|v| !v.is_empty())
}

pub fn validation(message: &str) -> Response {
    err_code(422, "validation", message)
}

pub fn not_found(message: &str) -> Response {
    err_code(404, "not_found", message)
}

pub fn forbidden(message: &str) -> Response {
    err_code(403, "forbidden", message)
}

pub fn conflict(message: &str) -> Response {
    err_code(409, "conflict", message)
}

/// Respons JSON + HSTS bila di belakang proxy HTTPS.
pub fn secure_resp(request: &Request, status: u16, body: Value) -> Response {
    with_hsts(request, resp(status, body))
}

/// Audit DB + log terstruktur stdout dalam satu panggilan.
pub async fn audit(
    actor: &Value,
    action: &str,
    entity_type: &str,
    entity_id: Option<i64>,
    decision: &str,
    note: &str,
    metadata: Value,
) {
    repo::audit(
        actor,
        action,
        entity_type,
        entity_id,
        decision,
        note,
        metadata.clone(),
    )
    .await;
    ops_log::log_event(
        "info",
        action,
        json!({
            "actor_id": actor["id"],
            "entity_type": entity_type,
            "entity_id": entity_id,
            "decision": decision,
            "metadata": metadata,
        }),
    );
}
