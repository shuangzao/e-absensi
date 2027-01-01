//! Repository workflow persetujuan bertingkat: definisi, langkah,
//! instance, tugas peninjau, delegasi. Semua akses lewat query
//! builder bawaan Laravel-Rust (`db::table` + `col` + `values!`);
//! aturan alurnya di `domain::workflow`, orkestrasinya di
//! `application::workflow`.

use laravel::db::{self, col, values};

use super::now_string;

#[derive(db::FromRow, Clone)]
pub struct DefinitionRow {
    pub id: i64,
    pub kind: String,
    pub name: String,
    pub mode: String,
    pub is_active: bool,
}

#[derive(db::FromRow, Clone)]
pub struct StepRow {
    pub id: i64,
    pub definition_id: i64,
    pub position: i64,
    pub approver_type: String,
    pub approver_role: Option<String>,
    pub approver_user_id: Option<i64>,
    pub condition_min_amount: Option<i64>,
    pub condition_min_days: Option<i64>,
    pub sla_hours: Option<i64>,
    pub escalate_to_role: Option<String>,
    pub escalate_to_user_id: Option<i64>,
}

#[derive(db::FromRow, Clone)]
pub struct InstanceRow {
    pub id: i64,
    pub kind: String,
    pub subject_id: i64,
    pub requester_id: i64,
    pub definition_id: Option<i64>,
    pub mode: String,
    pub status: String,
    pub current_position: i64,
    pub total_steps: i64,
    pub amount: Option<i64>,
    pub days: Option<i64>,
    pub completed_at: Option<String>,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
}

#[derive(db::FromRow, Clone)]
pub struct TaskRow {
    pub id: i64,
    pub instance_id: i64,
    pub step_id: Option<i64>,
    pub position: i64,
    pub status: String,
    pub assignee_id: Option<i64>,
    pub assignee_role: Option<String>,
    pub due_at: Option<String>,
    pub sla_hours: Option<i64>,
    pub escalate_to_role: Option<String>,
    pub escalate_to_user_id: Option<i64>,
    pub escalated_at: Option<String>,
    pub escalated_to_id: Option<i64>,
    pub escalated_to_role: Option<String>,
    pub decided_by: Option<i64>,
    pub on_behalf_of_id: Option<i64>,
    pub decided_at: Option<String>,
    pub note: Option<String>,
    pub created_at: Option<String>,
}

#[derive(db::FromRow, Clone)]
pub struct DelegationRow {
    pub id: i64,
    pub delegator_id: i64,
    pub delegate_id: i64,
    pub starts_at: String,
    pub ends_at: String,
    pub reason: String,
    pub is_active: bool,
    pub created_by: Option<i64>,
    pub created_at: Option<String>,
}

#[derive(db::FromRow, Clone)]
pub struct PersonRow {
    pub id: i64,
    pub name: String,
    pub position: String,
    pub employee_number: Option<String>,
    pub role: String,
    pub supervisor_id: Option<i64>,
    pub division_id: Option<i64>,
}

const DEFINITION_COLUMNS: [&str; 5] = ["id", "kind", "name", "mode", "is_active"];
const STEP_COLUMNS: [&str; 11] = [
    "id",
    "definition_id",
    "position",
    "approver_type",
    "approver_role",
    "approver_user_id",
    "condition_min_amount",
    "condition_min_days",
    "sla_hours",
    "escalate_to_role",
    "escalate_to_user_id",
];
const INSTANCE_COLUMNS: [&str; 14] = [
    "id",
    "kind",
    "subject_id",
    "requester_id",
    "definition_id",
    "mode",
    "status",
    "current_position",
    "total_steps",
    "amount",
    "days",
    "completed_at",
    "created_at",
    "updated_at",
];
const TASK_COLUMNS: [&str; 19] = [
    "id",
    "instance_id",
    "step_id",
    "position",
    "status",
    "assignee_id",
    "assignee_role",
    "due_at",
    "sla_hours",
    "escalate_to_role",
    "escalate_to_user_id",
    "escalated_at",
    "escalated_to_id",
    "escalated_to_role",
    "decided_by",
    "on_behalf_of_id",
    "decided_at",
    "note",
    "created_at",
];
const DELEGATION_COLUMNS: [&str; 9] = [
    "id",
    "delegator_id",
    "delegate_id",
    "starts_at",
    "ends_at",
    "reason",
    "is_active",
    "created_by",
    "created_at",
];
const PERSON_COLUMNS: [&str; 7] = [
    "id",
    "name",
    "position",
    "employee_number",
    "role",
    "supervisor_id",
    "division_id",
];

/// Alias role tersimpan untuk satu role kanonik (data lama:
/// admin=owner, atasan=supervisor, karyawan=employee).
pub fn role_aliases(canonical: &str) -> Vec<&'static str> {
    match canonical {
        "owner" => vec!["owner", "admin"],
        "hr" => vec!["hr", "hrd", "human_resources"],
        "manager" => vec!["manager", "manajer"],
        "supervisor" => vec!["supervisor", "atasan"],
        _ => vec!["employee", "karyawan"],
    }
}

pub async fn person(id: i64) -> Option<PersonRow> {
    db::table("users")
        .select(PERSON_COLUMNS)
        .filter(col("id").eq(id))
        .first::<PersonRow>()
        .await
        .ok()
        .flatten()
}

pub async fn persons(ids: Vec<i64>) -> Vec<PersonRow> {
    if ids.is_empty() {
        return Vec::new();
    }
    db::table("users")
        .select(PERSON_COLUMNS)
        .filter(col("id").is_in(ids))
        .get::<PersonRow>()
        .await
        .unwrap_or_default()
}

/// Pemegang role kanonik yang akunnya approved (id saja).
pub async fn role_holder_ids(canonical_role: &str) -> Vec<i64> {
    #[derive(db::FromRow)]
    struct Row {
        id: i64,
    }
    db::table("users")
        .select(["id"])
        .filter(
            col("role").is_in(role_aliases(canonical_role))
                & col("account_status").eq("approved"),
        )
        .get::<Row>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|r| r.id)
        .collect()
}

pub async fn division_head_id(division_id: i64) -> Option<i64> {
    crate::repositories::v020::division_supervisor_id(division_id).await
}

// ---------- Definisi + langkah ----------

pub async fn definitions() -> Vec<DefinitionRow> {
    db::table("workflow_definitions")
        .select(DEFINITION_COLUMNS)
        .order_by(col("kind").asc())
        .get::<DefinitionRow>()
        .await
        .unwrap_or_default()
}

pub async fn definition_by_kind(kind: &str) -> Option<DefinitionRow> {
    db::table("workflow_definitions")
        .select(DEFINITION_COLUMNS)
        .filter(col("kind").eq(kind))
        .first::<DefinitionRow>()
        .await
        .ok()
        .flatten()
}

pub async fn steps_of(definition_id: i64) -> Vec<StepRow> {
    db::table("workflow_steps")
        .select(STEP_COLUMNS)
        .filter(col("definition_id").eq(definition_id))
        .order_by(col("position").asc())
        .get::<StepRow>()
        .await
        .unwrap_or_default()
}

pub struct StepInput {
    pub approver_type: String,
    pub approver_role: Option<String>,
    pub approver_user_id: Option<i64>,
    pub condition_min_amount: Option<i64>,
    pub condition_min_days: Option<i64>,
    pub sla_hours: Option<i64>,
    pub escalate_to_role: Option<String>,
    pub escalate_to_user_id: Option<i64>,
}

/// Simpan definisi satu jenis + ganti seluruh langkahnya.
/// Instance yang sedang berjalan tidak terpengaruh (tugasnya
/// sudah ter-snapshot saat alur dimulai).
pub async fn save_definition(
    kind: &str,
    name: &str,
    mode: &str,
    is_active: bool,
    steps: &[StepInput],
    actor_id: i64,
) -> Option<i64> {
    let now = now_string();
    let definition_id = match definition_by_kind(kind).await {
        Some(existing) => {
            db::table("workflow_definitions")
                .filter(col("id").eq(existing.id))
                .update(values! {
                    name: name,
                    mode: mode,
                    is_active: is_active,
                    updated_by: actor_id,
                    updated_at: now.clone(),
                })
                .await
                .ok()?;
            existing.id
        }
        None => db::table("workflow_definitions")
            .insert_get_id(
                values! {
                    kind: kind,
                    name: name,
                    mode: mode,
                    is_active: is_active,
                    created_by: actor_id,
                    updated_by: actor_id,
                    created_at: now.clone(),
                    updated_at: now.clone(),
                },
                "id",
            )
            .await
            .ok()?,
    };
    let _ = db::table("workflow_steps")
        .filter(col("definition_id").eq(definition_id))
        .delete()
        .await;
    for (index, step) in steps.iter().enumerate() {
        let _ = db::table("workflow_steps")
            .insert(values! {
                definition_id: definition_id,
                position: (index + 1) as i64,
                approver_type: step.approver_type.as_str(),
                approver_role: step.approver_role.clone(),
                approver_user_id: step.approver_user_id,
                condition_min_amount: step.condition_min_amount,
                condition_min_days: step.condition_min_days,
                sla_hours: step.sla_hours,
                escalate_to_role: step.escalate_to_role.clone(),
                escalate_to_user_id: step.escalate_to_user_id,
                created_at: now.clone(),
                updated_at: now.clone(),
            })
            .await;
    }
    Some(definition_id)
}

pub async fn definitions_count() -> u64 {
    db::table("workflow_definitions")
        .count()
        .await
        .unwrap_or(0)
}

// ---------- Instance + tugas ----------

pub async fn instance_by_subject(kind: &str, subject_id: i64) -> Option<InstanceRow> {
    db::table("workflow_instances")
        .select(INSTANCE_COLUMNS)
        .filter(col("kind").eq(kind) & col("subject_id").eq(subject_id))
        .first::<InstanceRow>()
        .await
        .ok()
        .flatten()
}

pub async fn instances_by_subjects(kind: &str, subject_ids: Vec<i64>) -> Vec<InstanceRow> {
    if subject_ids.is_empty() {
        return Vec::new();
    }
    db::table("workflow_instances")
        .select(INSTANCE_COLUMNS)
        .filter(col("kind").eq(kind.to_string()) & col("subject_id").is_in(subject_ids))
        .get::<InstanceRow>()
        .await
        .unwrap_or_default()
}

pub async fn instance_by_id(id: i64) -> Option<InstanceRow> {
    db::table("workflow_instances")
        .select(INSTANCE_COLUMNS)
        .filter(col("id").eq(id))
        .first::<InstanceRow>()
        .await
        .ok()
        .flatten()
}

pub async fn instances(status: Option<&str>, limit: u64) -> Vec<InstanceRow> {
    let mut query = db::table("workflow_instances")
        .select(INSTANCE_COLUMNS)
        .order_by(col("id").desc())
        .limit(limit);
    if let Some(status) = status.filter(|s| !s.is_empty()) {
        query = query.filter(col("status").eq(status.to_string()));
    }
    query.get::<InstanceRow>().await.unwrap_or_default()
}

pub async fn tasks_of(instance_id: i64) -> Vec<TaskRow> {
    db::table("workflow_tasks")
        .select(TASK_COLUMNS)
        .filter(col("instance_id").eq(instance_id))
        .order_by(col("position").asc())
        .get::<TaskRow>()
        .await
        .unwrap_or_default()
}

pub async fn tasks_of_instances(instance_ids: Vec<i64>) -> Vec<TaskRow> {
    if instance_ids.is_empty() {
        return Vec::new();
    }
    db::table("workflow_tasks")
        .select(TASK_COLUMNS)
        .filter(col("instance_id").is_in(instance_ids))
        .order_by(col("position").asc())
        .get::<TaskRow>()
        .await
        .unwrap_or_default()
}

pub struct NewTask {
    pub step_id: Option<i64>,
    pub position: i64,
    pub status: String,
    pub assignee_id: Option<i64>,
    pub assignee_role: Option<String>,
    pub due_at: Option<String>,
    pub sla_hours: Option<i64>,
    pub escalate_to_role: Option<String>,
    pub escalate_to_user_id: Option<i64>,
}

pub async fn insert_instance(
    kind: &str,
    subject_id: i64,
    requester_id: i64,
    definition_id: i64,
    mode: &str,
    total_steps: i64,
    amount: Option<i64>,
    days: Option<i64>,
    tasks: &[NewTask],
) -> Option<i64> {
    let now = now_string();
    let instance_id = db::table("workflow_instances")
        .insert_get_id(
            values! {
                kind: kind,
                subject_id: subject_id,
                requester_id: requester_id,
                definition_id: definition_id,
                mode: mode,
                status: "pending",
                current_position: 1,
                total_steps: total_steps,
                amount: amount,
                days: days,
                created_at: now.clone(),
                updated_at: now.clone(),
            },
            "id",
        )
        .await
        .ok()?;
    for task in tasks {
        let _ = db::table("workflow_tasks")
            .insert(values! {
                instance_id: instance_id,
                step_id: task.step_id,
                position: task.position,
                status: task.status.as_str(),
                assignee_id: task.assignee_id,
                assignee_role: task.assignee_role.clone(),
                due_at: task.due_at.clone(),
                sla_hours: task.sla_hours,
                escalate_to_role: task.escalate_to_role.clone(),
                escalate_to_user_id: task.escalate_to_user_id,
                created_at: now.clone(),
                updated_at: now.clone(),
            })
            .await;
    }
    Some(instance_id)
}

/// Catat keputusan satu tugas hanya bila masih pending (penjaga
/// balapan dua peninjau/delegasi). Mengembalikan baris berubah.
pub async fn decide_task(
    task_id: i64,
    approve: bool,
    actor_id: i64,
    on_behalf_of_id: Option<i64>,
    note: &str,
) -> u64 {
    let now = now_string();
    db::table("workflow_tasks")
        .filter(col("id").eq(task_id) & col("status").eq("pending"))
        .update(values! {
            status: if approve { "approved" } else { "rejected" },
            decided_by: actor_id,
            on_behalf_of_id: on_behalf_of_id,
            decided_at: now.clone(),
            note: note,
            updated_at: now,
        })
        .await
        .unwrap_or(0)
}

/// Aktifkan tugas berurutan berikutnya (waiting -> pending) dan
/// pasang jatuh temponya dari SLA langkah itu.
pub async fn activate_task(task_id: i64, due_at: Option<String>) {
    let now = now_string();
    let _ = db::table("workflow_tasks")
        .filter(col("id").eq(task_id) & col("status").eq("waiting"))
        .update(values! {
            status: "pending",
            due_at: due_at,
            updated_at: now,
        })
        .await;
}

/// Langkah yang belum diputuskan ditandai skipped saat alur final
/// (ditolak di tengah / paralel-satu sudah disetujui).
pub async fn skip_open_tasks(instance_id: i64) {
    let now = now_string();
    let _ = db::table("workflow_tasks")
        .filter(
            col("instance_id").eq(instance_id)
                & col("status").is_in(["pending", "waiting"]),
        )
        .update(values! {
            status: "skipped",
            updated_at: now,
        })
        .await;
}

pub async fn update_instance_progress(
    instance_id: i64,
    status: &str,
    current_position: i64,
    completed: bool,
) {
    let now = now_string();
    let _ = db::table("workflow_instances")
        .filter(col("id").eq(instance_id))
        .update(values! {
            status: status,
            current_position: current_position,
            completed_at: if completed { Some(now.clone()) } else { None },
            updated_at: now,
        })
        .await;
}

/// Tugas pending yang jatuh temponya sudah lewat dan punya tujuan
/// eskalasi, belum pernah dieskalasi.
pub async fn overdue_tasks(now_utc: &str, limit: u64) -> Vec<TaskRow> {
    db::table("workflow_tasks")
        .select(TASK_COLUMNS)
        .filter(
            col("status").eq("pending")
                & col("due_at").is_not_null()
                & col("due_at").lt(now_utc.to_string())
                & col("escalated_at").is_null(),
        )
        .order_by(col("due_at").asc())
        .limit(limit)
        .get::<TaskRow>()
        .await
        .unwrap_or_default()
}

pub async fn escalate_task(
    task_id: i64,
    to_user_id: Option<i64>,
    to_role: Option<String>,
    new_due_at: Option<String>,
) -> u64 {
    let now = now_string();
    db::table("workflow_tasks")
        .filter(col("id").eq(task_id) & col("status").eq("pending"))
        .update(values! {
            assignee_id: to_user_id,
            assignee_role: to_role.clone(),
            escalated_at: now.clone(),
            escalated_to_id: to_user_id,
            escalated_to_role: to_role,
            due_at: new_due_at,
            updated_at: now,
        })
        .await
        .unwrap_or(0)
}

// ---------- Delegasi ----------

pub async fn delegations() -> Vec<DelegationRow> {
    db::table("workflow_delegations")
        .select(DELEGATION_COLUMNS)
        .order_by(col("id").desc())
        .limit(200)
        .get::<DelegationRow>()
        .await
        .unwrap_or_default()
}

pub async fn delegation_by_id(id: i64) -> Option<DelegationRow> {
    db::table("workflow_delegations")
        .select(DELEGATION_COLUMNS)
        .filter(col("id").eq(id))
        .first::<DelegationRow>()
        .await
        .ok()
        .flatten()
}

pub async fn insert_delegation(
    delegator_id: i64,
    delegate_id: i64,
    starts_at: &str,
    ends_at: &str,
    reason: &str,
    created_by: i64,
) -> Option<i64> {
    let now = now_string();
    db::table("workflow_delegations")
        .insert_get_id(
            values! {
                delegator_id: delegator_id,
                delegate_id: delegate_id,
                starts_at: starts_at,
                ends_at: ends_at,
                reason: reason,
                is_active: true,
                created_by: created_by,
                created_at: now.clone(),
                updated_at: now,
            },
            "id",
        )
        .await
        .ok()
}

pub async fn deactivate_delegation(id: i64) -> u64 {
    let now = now_string();
    db::table("workflow_delegations")
        .filter(col("id").eq(id) & col("is_active").eq(true))
        .update(values! {
            is_active: false,
            updated_at: now,
        })
        .await
        .unwrap_or(0)
}

/// Delegasi aktif yang diterima `delegate_id` pada tanggal WIB
/// `today` (inklusif kedua ujungnya).
pub async fn active_delegations_for(delegate_id: i64, today: &str) -> Vec<DelegationRow> {
    db::table("workflow_delegations")
        .select(DELEGATION_COLUMNS)
        .filter(
            col("delegate_id").eq(delegate_id)
                & col("is_active").eq(true)
                & col("starts_at").le(today.to_string())
                & col("ends_at").ge(today.to_string()),
        )
        .get::<DelegationRow>()
        .await
        .unwrap_or_default()
}
