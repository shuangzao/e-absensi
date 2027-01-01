//! Orkestrasi workflow persetujuan bertingkat.
//!
//! Alur dimulai saat pengajuan dibuat (`start`), diputuskan lewat
//! endpoint persetujuan yang sudah ada (`gate` dipanggil handler
//! sebelum menerapkan keputusan final ke pengajuan), dan
//! dieskalasi otomatis bila langkah melewati SLA (`escalate_due`,
//! dipanggil scheduler tick + malas-saat-dibaca).
//!
//! Pengajuan tanpa instance (data lama, definisi nonaktif, atau
//! semua langkah ter-skip karena peninjau tidak ter-resolve)
//! tetap memakai jalur satu tingkat lama: `gate` mengembalikan
//! `Gate::Legacy` dan handler berperilaku seperti sebelumnya.

use std::collections::{HashMap, HashSet};

use serde_json::{Value, json};

use crate::application::shift_swaps::{AppResult, err};
use crate::domain::rbac::Role;
use crate::domain::workflow as wf;
use crate::repositories::workflow as repo;
use crate::repositories::workflow::{InstanceRow, PersonRow, StepInput, TaskRow};
use crate::services::{clock, db};

fn due_from_sla(sla_hours: Option<i64>) -> Option<String> {
    sla_hours
        .filter(|h| *h > 0)
        .map(|h| clock::format_unix_utc(clock::now_unix() + h * 3600))
}

fn person_label(person: &PersonRow) -> String {
    let mut label = person.name.clone();
    if !person.position.trim().is_empty() {
        label = format!("{label} ({})", person.position.trim());
    }
    if let Some(number) = person
        .employee_number
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
    {
        label = format!("{label} · NIK {number}");
    }
    label
}

async fn person_map(ids: Vec<i64>) -> HashMap<i64, PersonRow> {
    let mut unique: Vec<i64> = ids.into_iter().filter(|id| *id > 0).collect();
    unique.sort_unstable();
    unique.dedup();
    repo::persons(unique)
        .await
        .into_iter()
        .map(|p| (p.id, p))
        .collect()
}

/// Konteks aktor untuk cek boleh-memutuskan, termasuk delegasi
/// aktif yang ia terima hari ini (WIB).
struct ActorCtx {
    id: i64,
    role: Role,
    delegations: Vec<repo::DelegationRow>,
    delegator_roles: HashMap<i64, Role>,
}

impl ActorCtx {
    async fn new(actor: &Value) -> Self {
        let id = actor["id"].as_i64().unwrap_or_default();
        let role = Role::parse(actor["role"].as_str().unwrap_or_default());
        let (today, _, _) = clock::now_wib();
        let delegations = if id > 0 {
            repo::active_delegations_for(id, &today).await
        } else {
            Vec::new()
        };
        let delegator_ids: Vec<i64> = delegations.iter().map(|d| d.delegator_id).collect();
        let delegator_roles = person_map(delegator_ids)
            .await
            .into_iter()
            .map(|(pid, p)| (pid, Role::parse(&p.role)))
            .collect();
        Self {
            id,
            role,
            delegations,
            delegator_roles,
        }
    }

    /// Bolehkan aktor memutuskan tugas ini? `Some(on_behalf_of)`
    /// bila boleh (on_behalf_of terisi bila lewat delegasi).
    /// Pemohon tidak pernah boleh memutuskan pengajuannya sendiri
    /// di alur bertingkat, termasuk owner/HR.
    fn can_decide(&self, task: &TaskRow, requester_id: i64) -> Option<Option<i64>> {
        if self.id <= 0 || self.id == requester_id || task.status != "pending" {
            return None;
        }
        if task.assignee_id == Some(self.id) {
            return Some(None);
        }
        if let Some(role) = task.assignee_role.as_deref() {
            if Role::parse(role) == self.role {
                return Some(None);
            }
        }
        for delegation in &self.delegations {
            if delegation.delegator_id == self.id {
                continue;
            }
            if task.assignee_id == Some(delegation.delegator_id) {
                return Some(Some(delegation.delegator_id));
            }
            if let Some(role) = task.assignee_role.as_deref() {
                if self.delegator_roles.get(&delegation.delegator_id)
                    == Some(&Role::parse(role))
                {
                    return Some(Some(delegation.delegator_id));
                }
            }
        }
        None
    }
}

fn task_waiting_label(task: &TaskRow, persons: &HashMap<i64, PersonRow>) -> String {
    if let Some(assignee_id) = task.assignee_id {
        if let Some(person) = persons.get(&assignee_id) {
            return person_label(person);
        }
    }
    if let Some(role) = task.assignee_role.as_deref() {
        return Role::parse(role).label().to_string();
    }
    "peninjau".to_string()
}

fn task_json(task: &TaskRow, persons: &HashMap<i64, PersonRow>) -> Value {
    let name_of = |id: Option<i64>| {
        id.and_then(|pid| persons.get(&pid))
            .map(|p| json!(p.name))
            .unwrap_or(Value::Null)
    };
    let assignee = task.assignee_id.and_then(|pid| persons.get(&pid));
    json!({
        "id": task.id,
        "position": task.position,
        "status": task.status,
        "assignee_id": task.assignee_id,
        "assignee_name": name_of(task.assignee_id),
        "assignee_position": assignee.map(|p| json!(p.position)).unwrap_or(Value::Null),
        "assignee_employee_number": assignee
            .and_then(|p| p.employee_number.clone())
            .map(|v| json!(v))
            .unwrap_or(Value::Null),
        "assignee_role": task.assignee_role,
        "assignee_role_label": task.assignee_role.as_deref()
            .map(|r| json!(Role::parse(r).label()))
            .unwrap_or(Value::Null),
        "waiting_label": task_waiting_label(task, persons),
        "due_at": task.due_at,
        "sla_hours": task.sla_hours,
        "escalated_at": task.escalated_at,
        "escalated_to_id": task.escalated_to_id,
        "escalated_to_name": name_of(task.escalated_to_id),
        "escalated_to_role_label": task.escalated_to_role.as_deref()
            .map(|r| json!(Role::parse(r).label()))
            .unwrap_or(Value::Null),
        "decided_by": task.decided_by,
        "decided_by_name": name_of(task.decided_by),
        "decided_by_label": task.decided_by
            .and_then(|pid| persons.get(&pid))
            .map(|p| json!(person_label(p)))
            .unwrap_or(Value::Null),
        "on_behalf_of_id": task.on_behalf_of_id,
        "on_behalf_of_name": name_of(task.on_behalf_of_id),
        "decided_at": task.decided_at,
        "note": task.note,
    })
}

fn person_ids_of(instance: &InstanceRow, tasks: &[TaskRow]) -> Vec<i64> {
    let mut ids = vec![instance.requester_id];
    for task in tasks {
        ids.extend(task.assignee_id);
        ids.extend(task.decided_by);
        ids.extend(task.on_behalf_of_id);
        ids.extend(task.escalated_to_id);
    }
    ids
}

async fn instance_json(
    instance: &InstanceRow,
    tasks: &[TaskRow],
    actor: Option<&ActorCtx>,
) -> Value {
    let persons = person_map(person_ids_of(instance, tasks)).await;
    instance_json_with_persons(instance, tasks, actor, &persons)
}

fn instance_json_with_persons(
    instance: &InstanceRow,
    tasks: &[TaskRow],
    actor: Option<&ActorCtx>,
    persons: &HashMap<i64, PersonRow>,
) -> Value {
    let requester = persons.get(&instance.requester_id);
    let pending: Vec<&TaskRow> = tasks.iter().filter(|t| t.status == "pending").collect();
    let waiting: Vec<String> = pending
        .iter()
        .map(|t| task_waiting_label(t, persons))
        .collect();
    let waiting_label = waiting.join(", ");
    let can_decide = actor.is_some_and(|ctx| {
        pending
            .iter()
            .any(|t| ctx.can_decide(t, instance.requester_id).is_some())
    });
    json!({
        "id": instance.id,
        "kind": instance.kind,
        "kind_label": wf::kind_label(&instance.kind),
        "subject_id": instance.subject_id,
        "requester_id": instance.requester_id,
        "requester_name": requester.map(|p| json!(p.name)).unwrap_or(Value::Null),
        "requester_position": requester.map(|p| json!(p.position)).unwrap_or(Value::Null),
        "requester_employee_number": requester
            .and_then(|p| p.employee_number.clone())
            .map(|v| json!(v))
            .unwrap_or(Value::Null),
        "status": instance.status,
        "mode": instance.mode,
        "mode_label": wf::mode_label(&instance.mode),
        "current_position": instance.current_position,
        "total_steps": instance.total_steps,
        "amount": instance.amount,
        "days": instance.days,
        "waiting_label": waiting_label,
        "workflow_label": wf::workflow_label(
            &instance.status,
            instance.current_position,
            instance.total_steps,
            &waiting_label,
        ),
        "can_decide": can_decide,
        "created_at": instance.created_at,
        "completed_at": instance.completed_at,
        "tasks": tasks.iter().map(|t| task_json(t, persons)).collect::<Vec<_>>(),
    })
}

/// JSON alur satu pengajuan (null bila tidak ada instance).
pub async fn workflow_for(kind: &str, subject_id: i64, actor: Option<&Value>) -> Value {
    let Some(kind) = wf::normalize_kind(kind) else {
        return Value::Null;
    };
    let Some(instance) = repo::instance_by_subject(kind, subject_id).await else {
        return Value::Null;
    };
    let tasks = repo::tasks_of(instance.id).await;
    let ctx = match actor {
        Some(actor) => Some(ActorCtx::new(actor).await),
        None => None,
    };
    instance_json(&instance, &tasks, ctx.as_ref()).await
}

/// Tempelkan `workflow` + `workflow_label` ke item pengajuan dan
/// sesuaikan `can_approve` mengikuti giliran alur. Item tanpa
/// instance dibiarkan apa adanya (jalur lama).
pub async fn enrich_items(kind: &str, actor: &Value, items: &mut [Value]) {
    let Some(kind) = wf::normalize_kind(kind) else {
        return;
    };
    if items.is_empty() {
        return;
    }
    let _ = escalate_due().await;
    let ctx = ActorCtx::new(actor).await;
    // Batch: satu query instance, satu query tugas, satu query
    // orang untuk seluruh halaman (bukan per item).
    let subject_ids: Vec<i64> = items.iter().filter_map(|i| i["id"].as_i64()).collect();
    let instances = repo::instances_by_subjects(kind, subject_ids).await;
    if instances.is_empty() {
        return;
    }
    let instance_ids: Vec<i64> = instances.iter().map(|i| i.id).collect();
    let all_tasks = repo::tasks_of_instances(instance_ids).await;
    let mut person_ids: Vec<i64> = Vec::new();
    for instance in &instances {
        let tasks: Vec<&TaskRow> = all_tasks
            .iter()
            .filter(|t| t.instance_id == instance.id)
            .collect();
        person_ids.extend(person_ids_of(
            instance,
            &tasks.iter().map(|t| (*t).clone()).collect::<Vec<_>>(),
        ));
    }
    let persons = person_map(person_ids).await;
    for item in items.iter_mut() {
        let Some(subject_id) = item["id"].as_i64() else {
            continue;
        };
        let Some(instance) = instances.iter().find(|i| i.subject_id == subject_id) else {
            continue;
        };
        let tasks: Vec<TaskRow> = all_tasks
            .iter()
            .filter(|t| t.instance_id == instance.id)
            .cloned()
            .collect();
        let workflow = instance_json_with_persons(instance, &tasks, Some(&ctx), &persons);
        item["workflow_label"] = workflow["workflow_label"].clone();
        if instance.status == "pending" {
            item["can_approve"] = workflow["can_decide"].clone();
        }
        item["workflow"] = workflow;
    }
}

// ---------- Seed definisi bawaan ----------

fn step(
    approver_type: &str,
    approver_role: Option<&str>,
    condition_min_amount: Option<i64>,
    condition_min_days: Option<i64>,
    sla_hours: i64,
    escalate_to_role: Option<&str>,
) -> StepInput {
    StepInput {
        approver_type: approver_type.to_string(),
        approver_role: approver_role.map(str::to_string),
        approver_user_id: None,
        condition_min_amount,
        condition_min_days,
        sla_hours: Some(sla_hours),
        escalate_to_role: escalate_to_role.map(str::to_string),
        escalate_to_user_id: None,
    }
}

/// Definisi bawaan masuk akal untuk perusahaan kecil/menengah,
/// hanya di-seed sekali saat tabel definisi masih kosong.
/// Sesudah itu perusahaan mengubahnya bebas dari dashboard.
pub async fn seed_defaults() {
    if repo::definitions_count().await > 0 {
        return;
    }
    let defaults: [(&str, &str, Vec<StepInput>); 7] = [
        (
            "leave",
            "Izin / Cuti bertingkat",
            vec![
                step("supervisor", None, None, None, 24, Some("manager")),
                // Cuti 3 hari ke atas naik ke Manajer dulu.
                step("role", Some("manager"), None, Some(3), 48, Some("hr")),
                step("role", Some("hr"), None, None, 48, Some("owner")),
            ],
        ),
        (
            "overtime",
            "Lembur bertingkat",
            vec![step("supervisor", None, None, None, 24, Some("manager"))],
        ),
        (
            "wfh",
            "WFH bertingkat",
            vec![
                step("supervisor", None, None, None, 24, Some("manager")),
                // WFH 5 hari ke atas wajib diketahui HR.
                step("role", Some("hr"), None, Some(5), 48, Some("owner")),
            ],
        ),
        (
            "reimbursement",
            "Reimbursement bertingkat",
            vec![
                step("supervisor", None, None, None, 48, Some("manager")),
                step("role", Some("hr"), None, None, 48, Some("owner")),
                // Nominal besar sampai Owner.
                step("role", Some("owner"), Some(5_000_000), None, 72, None),
            ],
        ),
        (
            "attendance",
            "Absensi luar jam bertingkat",
            vec![step("supervisor", None, None, None, 24, Some("hr"))],
        ),
        (
            "shift-swap",
            "Tukar shift bertingkat",
            vec![step("supervisor", None, None, None, 24, Some("hr"))],
        ),
        (
            "overtime-session",
            "Absen lembur bertingkat",
            vec![step("supervisor", None, None, None, 24, Some("manager"))],
        ),
    ];
    for (kind, name, steps) in defaults {
        let _ = repo::save_definition(kind, name, "sequential", true, &steps, 0).await;
    }
}

// ---------- Mulai alur ----------

/// Mulai alur untuk pengajuan baru. Mengembalikan JSON alur, atau
/// null bila jalur lama yang berlaku (definisi tidak ada/nonaktif
/// atau tidak ada langkah yang peninjau-nya ter-resolve).
pub async fn start(
    kind: &str,
    subject_id: i64,
    requester_id: i64,
    amount: Option<i64>,
    days: Option<i64>,
) -> Value {
    let Some(kind) = wf::normalize_kind(kind) else {
        return Value::Null;
    };
    if repo::instance_by_subject(kind, subject_id).await.is_some() {
        return workflow_for(kind, subject_id, None).await;
    }
    let Some(definition) = repo::definition_by_kind(kind).await else {
        return Value::Null;
    };
    if !definition.is_active {
        return Value::Null;
    }
    let Some(requester) = repo::person(requester_id).await else {
        return Value::Null;
    };
    let steps = repo::steps_of(definition.id).await;
    let mut tasks: Vec<repo::NewTask> = Vec::new();
    let mut seen_assignees: HashSet<i64> = HashSet::new();
    for step in steps {
        if !wf::step_applies(
            step.condition_min_amount,
            step.condition_min_days,
            amount,
            days,
        ) {
            continue;
        }
        // Resolve peninjau langkah ini.
        let (assignee_id, assignee_role): (Option<i64>, Option<String>) =
            match step.approver_type.as_str() {
                "division_head" => {
                    let head = match requester.division_id {
                        Some(division_id) => repo::division_head_id(division_id).await,
                        None => None,
                    };
                    (head, None)
                }
                "user" => (step.approver_user_id, None),
                "role" => {
                    let role = Role::parse(step.approver_role.as_deref().unwrap_or_default());
                    let holders: Vec<i64> = repo::role_holder_ids(role.as_str())
                        .await
                        .into_iter()
                        .filter(|id| *id != requester_id)
                        .collect();
                    if holders.is_empty() {
                        continue;
                    }
                    (None, Some(role.as_str().to_string()))
                }
                _ => (requester.supervisor_id, None),
            };
        if let Some(assignee_id) = assignee_id {
            // Peninjau kosong / pemohon sendiri / orang yang sama
            // dua kali berturut-turut: langkah dilewati agar alur
            // tidak macet dan tidak menyetujui dua kali.
            if assignee_id <= 0
                || assignee_id == requester_id
                || !seen_assignees.insert(assignee_id)
                || repo::person(assignee_id).await.is_none()
            {
                continue;
            }
        }
        let position = tasks.len() as i64 + 1;
        let active = definition.mode != "sequential" || position == 1;
        tasks.push(repo::NewTask {
            step_id: Some(step.id),
            position,
            status: if active { "pending" } else { "waiting" }.to_string(),
            assignee_id,
            assignee_role,
            due_at: if active {
                due_from_sla(step.sla_hours)
            } else {
                None
            },
            sla_hours: step.sla_hours,
            escalate_to_role: step.escalate_to_role.clone(),
            escalate_to_user_id: step.escalate_to_user_id,
        });
    }
    if tasks.is_empty() {
        return Value::Null;
    }
    let total = tasks.len() as i64;
    let Some(instance_id) = repo::insert_instance(
        kind,
        subject_id,
        requester_id,
        definition.id,
        &definition.mode,
        total,
        amount,
        days,
        &tasks,
    )
    .await
    else {
        return Value::Null;
    };
    let actor = json!({
        "id": requester_id,
        "name": requester.name,
        "position": requester.position,
    });
    crate::repositories::v020::audit(
        &actor,
        "workflow.started",
        kind,
        Some(subject_id),
        "pending",
        "",
        json!({
            "workflow_instance_id": instance_id,
            "mode": definition.mode,
            "total_steps": total,
            "amount": amount,
            "days": days,
        }),
    )
    .await;
    workflow_for(kind, subject_id, None).await
}

// ---------- Gerbang keputusan ----------

pub enum Gate {
    /// Tidak ada alur aktif: handler memakai aturan lama.
    Legacy,
    /// Langkah ini disetujui tetapi alur belum selesai; handler
    /// TIDAK menerapkan keputusan final ke pengajuan.
    Advanced(Value),
    /// Alur selesai (disetujui penuh / ditolak): handler
    /// menerapkan keputusan final seperti biasa.
    Final(Value),
}

async fn notify_task_approvers(task: &TaskRow, title: &str, body: &str, kind: &str) {
    let mut targets: Vec<i64> = Vec::new();
    if let Some(assignee_id) = task.assignee_id {
        targets.push(assignee_id);
    }
    if let Some(role) = task.assignee_role.as_deref() {
        targets.extend(repo::role_holder_ids(Role::parse(role).as_str()).await);
    }
    targets.sort_unstable();
    targets.dedup();
    for target in targets {
        db::notify(target, title, body, kind).await;
    }
}

/// Gerbang workflow sebelum handler menerapkan keputusan.
/// Memvalidasi giliran peninjau (termasuk delegasi), mencatat
/// keputusan langkah + audit, mengaktifkan langkah berikutnya
/// atau menutup alur.
pub async fn gate(
    actor: &Value,
    kind: &str,
    subject_id: i64,
    approve: bool,
    note: &str,
) -> Result<Gate, (u16, Value)> {
    if note.chars().count() > 1000 {
        return Err(err(
            422,
            "validation",
            "Catatan keputusan maksimal 1000 karakter.",
        ));
    }
    let Some(kind) = wf::normalize_kind(kind) else {
        return Ok(Gate::Legacy);
    };
    let Some(instance) = repo::instance_by_subject(kind, subject_id).await else {
        return Ok(Gate::Legacy);
    };
    if instance.status != "pending" {
        return Ok(Gate::Legacy);
    }
    let _ = escalate_due().await;
    let ctx = ActorCtx::new(actor).await;
    let tasks = repo::tasks_of(instance.id).await;
    let Some((task, on_behalf_of)) = tasks
        .iter()
        .filter(|t| t.status == "pending")
        .find_map(|t| ctx.can_decide(t, instance.requester_id).map(|ob| (t.clone(), ob)))
    else {
        let workflow = instance_json(&instance, &tasks, Some(&ctx)).await;
        return Err(err(
            403,
            "workflow_waiting",
            &format!(
                "Pengajuan ini {}. Kamu belum bisa memutuskannya sekarang.",
                workflow["workflow_label"].as_str().unwrap_or_default()
            ),
        ));
    };
    if repo::decide_task(task.id, approve, ctx.id, on_behalf_of, note).await == 0 {
        return Err(err(
            409,
            "already_reviewed",
            "Langkah persetujuan ini sudah diputuskan sebelumnya.",
        ));
    }
    let requester = repo::person(instance.requester_id).await;
    let on_behalf_name = match on_behalf_of {
        Some(id) => repo::person(id).await.map(|p| p.name),
        None => None,
    };
    crate::repositories::v020::audit(
        actor,
        if approve {
            "workflow.step_approved"
        } else {
            "workflow.step_rejected"
        },
        kind,
        Some(subject_id),
        if approve { "disetujui" } else { "ditolak" },
        note,
        json!({
            "workflow_instance_id": instance.id,
            "step_position": task.position,
            "total_steps": instance.total_steps,
            "requester_name": requester.as_ref().map(|p| p.name.clone()),
            "on_behalf_of_name": on_behalf_name,
        }),
    )
    .await;

    let tasks = repo::tasks_of(instance.id).await;
    let approved_count = tasks.iter().filter(|t| t.status == "approved").count();
    let open_count = tasks
        .iter()
        .filter(|t| matches!(t.status.as_str(), "pending" | "waiting"))
        .count();
    match wf::outcome(&instance.mode, approve, approved_count, open_count) {
        wf::FlowOutcome::Advanced => {
            // Berurutan: aktifkan langkah waiting berikutnya.
            if instance.mode == "sequential" {
                if let Some(next) = tasks.iter().find(|t| t.status == "waiting") {
                    repo::activate_task(next.id, due_from_sla(next.sla_hours)).await;
                }
            }
            let tasks = repo::tasks_of(instance.id).await;
            let current = tasks
                .iter()
                .filter(|t| t.status == "pending")
                .map(|t| t.position)
                .min()
                .unwrap_or(instance.current_position);
            repo::update_instance_progress(instance.id, "pending", current, false).await;
            let instance = repo::instance_by_id(instance.id)
                .await
                .unwrap_or(instance);
            let workflow = instance_json(&instance, &tasks, Some(&ctx)).await;
            let label = workflow["workflow_label"]
                .as_str()
                .unwrap_or_default()
                .to_string();
            for next in tasks.iter().filter(|t| t.status == "pending") {
                notify_task_approvers(
                    next,
                    &format!("Persetujuan {} menunggu kamu", wf::kind_label(kind)),
                    &format!(
                        "Pengajuan {} {} sudah melewati tahap sebelumnya. {label}.",
                        wf::kind_label(kind),
                        requester
                            .as_ref()
                            .map(|p| p.name.as_str())
                            .unwrap_or("karyawan"),
                    ),
                    "approval",
                )
                .await;
            }
            db::notify(
                instance.requester_id,
                &format!("Pengajuan {} lanjut ke tahap berikutnya", wf::kind_label(kind)),
                &format!("{label}."),
                "approval",
            )
            .await;
            Ok(Gate::Advanced(workflow))
        }
        outcome => {
            let final_status = if outcome == wf::FlowOutcome::FinalApproved {
                "approved"
            } else {
                "rejected"
            };
            repo::skip_open_tasks(instance.id).await;
            repo::update_instance_progress(
                instance.id,
                final_status,
                instance.total_steps,
                true,
            )
            .await;
            crate::repositories::v020::audit(
                actor,
                "workflow.completed",
                kind,
                Some(subject_id),
                if final_status == "approved" {
                    "disetujui"
                } else {
                    "ditolak"
                },
                note,
                json!({
                    "workflow_instance_id": instance.id,
                    "total_steps": instance.total_steps,
                    "requester_name": requester.as_ref().map(|p| p.name.clone()),
                }),
            )
            .await;
            let instance = repo::instance_by_id(instance.id)
                .await
                .unwrap_or(instance);
            let tasks = repo::tasks_of(instance.id).await;
            Ok(Gate::Final(
                instance_json(&instance, &tasks, Some(&ctx)).await,
            ))
        }
    }
}

// ---------- Eskalasi SLA ----------

/// Eskalasikan tugas pending yang melewati jatuh tempo ke tujuan
/// eskalasi langkahnya (karyawan/peran). Sekali per tugas.
/// Mengembalikan jumlah tugas yang dieskalasi.
pub async fn escalate_due() -> usize {
    let now = clock::now_utc_string();
    let overdue = repo::overdue_tasks(&now, 100).await;
    let mut escalated = 0usize;
    for task in overdue {
        if task.escalate_to_user_id.is_none() && task.escalate_to_role.is_none() {
            continue;
        }
        let Some(instance) = repo::instance_by_id(task.instance_id).await else {
            continue;
        };
        if instance.status != "pending" {
            continue;
        }
        let (to_user, to_role) = match task.escalate_to_user_id {
            Some(user_id) if user_id > 0 && user_id != instance.requester_id => {
                (Some(user_id), None)
            }
            _ => match task.escalate_to_role.as_deref() {
                Some(role) => {
                    let role = Role::parse(role);
                    let holders: Vec<i64> = repo::role_holder_ids(role.as_str())
                        .await
                        .into_iter()
                        .filter(|id| *id != instance.requester_id)
                        .collect();
                    if holders.is_empty() {
                        continue;
                    }
                    (None, Some(role.as_str().to_string()))
                }
                None => continue,
            },
        };
        // Tujuan sama dengan peninjau sekarang: tidak ada gunanya.
        if to_user.is_some() && to_user == task.assignee_id {
            continue;
        }
        if to_role.is_some() && to_role == task.assignee_role {
            continue;
        }
        let new_due = due_from_sla(task.sla_hours.or(Some(24)));
        if repo::escalate_task(task.id, to_user, to_role.clone(), new_due).await == 0 {
            continue;
        }
        escalated += 1;
        let system = json!({"id": null, "name": "Sistem", "position": "Workflow"});
        let requester = repo::person(instance.requester_id).await;
        crate::repositories::v020::audit(
            &system,
            "workflow.escalated",
            &instance.kind,
            Some(instance.subject_id),
            "pending",
            "Langkah persetujuan melewati batas waktu (SLA).",
            json!({
                "workflow_instance_id": instance.id,
                "step_position": task.position,
                "requester_name": requester.as_ref().map(|p| p.name.clone()),
                "escalated_to_role": to_role,
            }),
        )
        .await;
        let tasks = repo::tasks_of(instance.id).await;
        if let Some(updated) = tasks.iter().find(|t| t.id == task.id) {
            notify_task_approvers(
                updated,
                &format!(
                    "Eskalasi persetujuan {}",
                    wf::kind_label(&instance.kind)
                ),
                &format!(
                    "Pengajuan {} {} melewati batas waktu peninjau sebelumnya dan dieskalasikan ke kamu.",
                    wf::kind_label(&instance.kind),
                    requester
                        .as_ref()
                        .map(|p| p.name.as_str())
                        .unwrap_or("karyawan"),
                ),
                "approval",
            )
            .await;
        }
        db::notify(
            instance.requester_id,
            &format!("Pengajuan {} dieskalasikan", wf::kind_label(&instance.kind)),
            "Peninjau sebelumnya melewati batas waktu, pengajuan diteruskan ke peninjau berikutnya.",
            "approval",
        )
        .await;
    }
    escalated
}

// ---------- JSON definisi / instance / delegasi ----------

pub async fn definitions_json() -> Value {
    let definitions = repo::definitions().await;
    let mut out = Vec::new();
    for kind in wf::KINDS {
        let definition = definitions.iter().find(|d| d.kind == kind.0);
        let (id, name, mode, is_active, steps) = match definition {
            Some(definition) => {
                let steps = repo::steps_of(definition.id).await;
                (
                    json!(definition.id),
                    definition.name.clone(),
                    definition.mode.clone(),
                    definition.is_active,
                    steps,
                )
            }
            None => (
                Value::Null,
                format!("{} bertingkat", kind.1),
                "sequential".to_string(),
                false,
                Vec::new(),
            ),
        };
        let user_ids: Vec<i64> = steps
            .iter()
            .flat_map(|s| [s.approver_user_id, s.escalate_to_user_id])
            .flatten()
            .collect();
        let persons = person_map(user_ids).await;
        let name_of = |id: Option<i64>| {
            id.and_then(|pid| persons.get(&pid))
                .map(|p| json!(person_label(p)))
                .unwrap_or(Value::Null)
        };
        out.push(json!({
            "id": id,
            "kind": kind.0,
            "kind_label": kind.1,
            "name": name,
            "mode": mode,
            "mode_label": wf::mode_label(&mode),
            "is_active": is_active,
            "steps": steps.iter().map(|s| json!({
                "id": s.id,
                "position": s.position,
                "approver_type": s.approver_type,
                "approver_type_label": wf::approver_type_label(&s.approver_type),
                "approver_role": s.approver_role,
                "approver_role_label": s.approver_role.as_deref()
                    .map(|r| json!(Role::parse(r).label()))
                    .unwrap_or(Value::Null),
                "approver_user_id": s.approver_user_id,
                "approver_name": name_of(s.approver_user_id),
                "condition_min_amount": s.condition_min_amount,
                "condition_min_days": s.condition_min_days,
                "sla_hours": s.sla_hours,
                "escalate_to_role": s.escalate_to_role,
                "escalate_to_role_label": s.escalate_to_role.as_deref()
                    .map(|r| json!(Role::parse(r).label()))
                    .unwrap_or(Value::Null),
                "escalate_to_user_id": s.escalate_to_user_id,
                "escalate_to_name": name_of(s.escalate_to_user_id),
            })).collect::<Vec<_>>(),
        }));
    }
    json!({ "definitions": out })
}

pub async fn instances_json(actor: &Value, status: Option<&str>) -> Value {
    let _ = escalate_due().await;
    let ctx = ActorCtx::new(actor).await;
    let instances = repo::instances(status, 200).await;
    let ids: Vec<i64> = instances.iter().map(|i| i.id).collect();
    let all_tasks = repo::tasks_of_instances(ids).await;
    let mut person_ids: Vec<i64> = Vec::new();
    for instance in &instances {
        let tasks: Vec<TaskRow> = all_tasks
            .iter()
            .filter(|t| t.instance_id == instance.id)
            .cloned()
            .collect();
        person_ids.extend(person_ids_of(instance, &tasks));
    }
    let persons = person_map(person_ids).await;
    let out: Vec<Value> = instances
        .iter()
        .map(|instance| {
            let tasks: Vec<TaskRow> = all_tasks
                .iter()
                .filter(|t| t.instance_id == instance.id)
                .cloned()
                .collect();
            instance_json_with_persons(instance, &tasks, Some(&ctx), &persons)
        })
        .collect();
    json!({ "instances": out })
}

/// Instance pending yang langkah aktifnya boleh diputuskan aktor
/// (termasuk lewat delegasi).
pub async fn my_tasks_json(actor: &Value) -> Value {
    let _ = escalate_due().await;
    let ctx = ActorCtx::new(actor).await;
    let instances = repo::instances(Some("pending"), 200).await;
    let ids: Vec<i64> = instances.iter().map(|i| i.id).collect();
    let all_tasks = repo::tasks_of_instances(ids).await;
    let mut out = Vec::new();
    for instance in &instances {
        let tasks: Vec<TaskRow> = all_tasks
            .iter()
            .filter(|t| t.instance_id == instance.id)
            .cloned()
            .collect();
        let mine = tasks.iter().find(|t| {
            ctx.can_decide(t, instance.requester_id).is_some()
        });
        if let Some(task) = mine {
            let mut item = instance_json(instance, &tasks, Some(&ctx)).await;
            item["my_task_id"] = json!(task.id);
            item["my_position"] = json!(task.position);
            out.push(item);
        }
    }
    json!({ "tasks": out, "pending_count": out.len() })
}

/// ID pengajuan jenis `kind` yang langkah aktifnya menunggu aktor
/// (termasuk delegasi) — untuk menggabungkan antrean persetujuan
/// delegasi yang tidak tertangkap query bawahan langsung lama.
pub async fn my_task_subjects(actor: &Value, kind: &str) -> Vec<i64> {
    let Some(kind) = wf::normalize_kind(kind) else {
        return Vec::new();
    };
    let ctx = ActorCtx::new(actor).await;
    let instances: Vec<InstanceRow> = repo::instances(Some("pending"), 200)
        .await
        .into_iter()
        .filter(|i| i.kind == kind)
        .collect();
    let ids: Vec<i64> = instances.iter().map(|i| i.id).collect();
    let all_tasks = repo::tasks_of_instances(ids).await;
    instances
        .iter()
        .filter(|instance| {
            all_tasks
                .iter()
                .filter(|t| t.instance_id == instance.id)
                .any(|t| ctx.can_decide(t, instance.requester_id).is_some())
        })
        .map(|instance| instance.subject_id)
        .collect()
}

pub async fn delegations_json(actor: &Value) -> Value {
    let actor_id = actor["id"].as_i64().unwrap_or_default();
    let admin_like = Role::parse(actor["role"].as_str().unwrap_or_default()).is_admin_like();
    let rows: Vec<repo::DelegationRow> = repo::delegations()
        .await
        .into_iter()
        .filter(|d| {
            admin_like || d.delegator_id == actor_id || d.delegate_id == actor_id
        })
        .collect();
    let ids: Vec<i64> = rows
        .iter()
        .flat_map(|d| [d.delegator_id, d.delegate_id])
        .collect();
    let persons = person_map(ids).await;
    let name_of = |id: i64| {
        persons
            .get(&id)
            .map(|p| json!(person_label(p)))
            .unwrap_or(Value::Null)
    };
    json!({
        "delegations": rows.iter().map(|d| json!({
            "id": d.id,
            "delegator_id": d.delegator_id,
            "delegator_name": name_of(d.delegator_id),
            "delegate_id": d.delegate_id,
            "delegate_name": name_of(d.delegate_id),
            "starts_at": d.starts_at,
            "ends_at": d.ends_at,
            "reason": d.reason,
            "is_active": d.is_active,
            "created_at": d.created_at,
        })).collect::<Vec<_>>(),
    })
}

/// Validasi + simpan definisi dari body dashboard. Owner/HR saja
/// (ditegakkan handler).
pub async fn save_definition_from_body(
    actor: &Value,
    kind_raw: &str,
    body: &Value,
) -> AppResult {
    let Some(kind) = wf::normalize_kind(kind_raw) else {
        return Err(err(422, "validation", "Jenis workflow tidak dikenal."));
    };
    let name = body["name"].as_str().unwrap_or_default().trim();
    let name = if name.is_empty() {
        format!("{} bertingkat", wf::kind_label(kind))
    } else if name.chars().count() > 120 {
        return Err(err(422, "validation", "Nama workflow maksimal 120 karakter."));
    } else {
        name.to_string()
    };
    let Some(mode) = wf::normalize_mode(body["mode"].as_str().unwrap_or("sequential")) else {
        return Err(err(
            422,
            "validation",
            "Mode workflow harus sequential, parallel_all, atau parallel_any.",
        ));
    };
    let is_active = body["is_active"].as_bool().unwrap_or(true);
    let raw_steps = body["steps"].as_array().cloned().unwrap_or_default();
    if is_active && raw_steps.is_empty() {
        return Err(err(
            422,
            "validation",
            "Workflow aktif wajib punya minimal satu langkah peninjau.",
        ));
    }
    if raw_steps.len() > 10 {
        return Err(err(422, "validation", "Langkah workflow maksimal 10."));
    }
    let mut steps: Vec<StepInput> = Vec::new();
    for (index, raw) in raw_steps.iter().enumerate() {
        let label = format!("Langkah {}", index + 1);
        let Some(approver_type) =
            wf::normalize_approver_type(raw["approver_type"].as_str().unwrap_or_default())
        else {
            return Err(err(
                422,
                "validation",
                &format!("{label}: jenis peninjau tidak dikenal."),
            ));
        };
        let approver_role = match approver_type {
            "role" => {
                let role = Role::parse(raw["approver_role"].as_str().unwrap_or_default());
                if role == Role::Employee {
                    return Err(err(
                        422,
                        "validation",
                        &format!("{label}: peran peninjau harus Atasan, Manajer, HR, atau Owner."),
                    ));
                }
                Some(role.as_str().to_string())
            }
            _ => None,
        };
        let approver_user_id = match approver_type {
            "user" => {
                let Some(user_id) = raw["approver_user_id"].as_i64().filter(|id| *id > 0)
                else {
                    return Err(err(
                        422,
                        "validation",
                        &format!("{label}: pilih karyawan peninjau dari daftar."),
                    ));
                };
                if repo::person(user_id).await.is_none() {
                    return Err(err(
                        422,
                        "validation",
                        &format!("{label}: karyawan peninjau tidak ditemukan."),
                    ));
                }
                Some(user_id)
            }
            _ => None,
        };
        let condition_min_amount = raw["condition_min_amount"]
            .as_i64()
            .filter(|v| *v > 0);
        if raw["condition_min_amount"].as_i64().is_some_and(|v| v < 0) {
            return Err(err(
                422,
                "validation",
                &format!("{label}: syarat nominal tidak boleh negatif."),
            ));
        }
        let condition_min_days = raw["condition_min_days"].as_i64().filter(|v| *v > 0);
        if condition_min_days.is_some_and(|v| v > 366) {
            return Err(err(
                422,
                "validation",
                &format!("{label}: syarat hari maksimal 366."),
            ));
        }
        let sla_hours = raw["sla_hours"].as_i64().filter(|v| *v > 0);
        if sla_hours.is_some_and(|v| v > 24 * 30) {
            return Err(err(
                422,
                "validation",
                &format!("{label}: SLA maksimal 720 jam."),
            ));
        }
        let escalate_to_user_id = raw["escalate_to_user_id"]
            .as_i64()
            .filter(|id| *id > 0);
        if let Some(user_id) = escalate_to_user_id {
            if repo::person(user_id).await.is_none() {
                return Err(err(
                    422,
                    "validation",
                    &format!("{label}: karyawan tujuan eskalasi tidak ditemukan."),
                ));
            }
        }
        let escalate_to_role = if escalate_to_user_id.is_some() {
            None
        } else {
            match raw["escalate_to_role"].as_str().map(str::trim) {
                Some(value) if !value.is_empty() => {
                    let role = Role::parse(value);
                    if role == Role::Employee {
                        return Err(err(
                            422,
                            "validation",
                            &format!("{label}: peran eskalasi harus Atasan, Manajer, HR, atau Owner."),
                        ));
                    }
                    Some(role.as_str().to_string())
                }
                _ => None,
            }
        };
        steps.push(StepInput {
            approver_type: approver_type.to_string(),
            approver_role,
            approver_user_id,
            condition_min_amount,
            condition_min_days,
            sla_hours,
            escalate_to_role,
            escalate_to_user_id,
        });
    }
    let actor_id = actor["id"].as_i64().unwrap_or_default();
    if repo::save_definition(kind, &name, mode, is_active, &steps, actor_id)
        .await
        .is_none()
    {
        return Err(err(500, "server_error", "Definisi workflow gagal disimpan."));
    }
    crate::repositories::v020::audit(
        actor,
        "workflow.definition_saved",
        "workflow",
        None,
        if is_active { "active" } else { "inactive" },
        "",
        json!({ "kind": kind, "mode": mode, "steps": steps.len() }),
    )
    .await;
    Ok(definitions_json().await)
}
