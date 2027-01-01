//! Repository fitur v0.2.0: divisi, WFH, tugas, pengumuman,
//! dokumen, reimbursement, aset, survei, slip gaji, absen lembur
//! terpisah, audit, job queue, dan sesi. Semua akses lewat
//! query builder bawaan Laravel-Rust (`db::table` + `col` +
//! `values!`), sama seperti repository lain; tidak ada SQL mentah
//! di berkas ini.

use laravel::db::{self, col, values};
use serde_json::{Value, json};

use super::now_string;
use crate::domain::hr::decision_label;
use crate::domain::hr_contract::{
    audience_label, category_label, clean_item, payment_method_label, priority_label, status_label,
};
use crate::services::files;

/// Baris presenter: struct FromRow + into_json dari daftar field.
/// Nama field = nama kolom/alias hasil select.
macro_rules! row {
    ($name:ident { $($field:ident: $ty:ty),* $(,)? }) => {
        #[derive(db::FromRow)]
        struct $name {
            $($field: $ty),*
        }
        impl $name {
            #[allow(dead_code)]
            fn into_json(self) -> Value {
                json!({ $(stringify!($field): self.$field),* })
            }
        }
    };
}

/// Tambahkan label keputusan manusiawi dari reviewer hasil JOIN:
/// `decision_label`: "Disetujui oleh Nama (Jabatan)".
fn with_decision(mut item: Value) -> Value {
    let status = item["status"].as_str().unwrap_or_default().to_string();
    let decision = match status.as_str() {
        "disetujui" | "approved" | "done" => Some("disetujui"),
        "ditolak" | "rejected" | "revision" => Some("ditolak"),
        "paid" | "dibayar" => Some("paid"),
        _ => None,
    };
    if let (Some(decision), Some(name)) = (decision, item["reviewer_name"].as_str()) {
        let position = item["reviewer_position"].as_str().unwrap_or_default();
        item["decision_label"] = json!(decision_label(decision, name, position));
        item["approved_by_label"] = item["decision_label"].clone();
    }
    item
}

fn parse_json_into(item: &mut Value, from: &str, to: &str) {
    let parsed = item[from]
        .as_str()
        .and_then(|raw| serde_json::from_str::<Value>(raw).ok())
        .unwrap_or_else(|| json!([]));
    item[to] = parsed;
}

/// Presenter akhir semua item HR v0.2.3: label manusiawi
/// status/prioritas, kontrak lampiran seragam
/// `attachment_url/name/mime/size` (dari kolom `attachment_*`
/// atau bukti lama `evidence_*` tugas/progress), lalu
/// pembersihan null/kosong/mentah (`clean_item`). Path internal
/// tidak pernah keluar; `attachment_url` unggahan baru adalah
/// URL bertanda tangan kedaluwarsa, lampiran lama tetap
/// `/files/attachments/...` demi kompatibilitas.
fn present(mut item: Value) -> Value {
    if let Some(status) = item["status"].as_str().map(str::to_string) {
        if item["status_label"].is_null() {
            item["status_label"] = json!(status_label(&status));
        }
    }
    if let Some(priority) = item["priority"].as_str().map(str::to_string) {
        item["priority_label"] = json!(priority_label(&priority));
    }
    // Samakan evidence_* (tugas/progress) ke attachment_*.
    for (target, source) in [
        ("attachment_name", "evidence_name"),
        ("attachment_mime", "evidence_mime"),
        ("attachment_size", "evidence_size"),
    ] {
        if item[target].is_null() && !item[source].is_null() {
            item[target] = item[source].clone();
        }
    }
    let path = item["attachment_path"]
        .as_str()
        .or_else(|| item["evidence_path"].as_str())
        .map(str::to_string);
    if item["attachment_url"].is_null() {
        if let Some(url) = files::attachment_url_for_path(path.as_deref()) {
            item["attachment_url"] = json!(url);
        }
    }
    if !item["attachment_url"].is_null() && item["evidence_url"].is_null() {
        item["evidence_url"] = item["attachment_url"].clone();
    }
    item["has_attachment"] = json!(!item["attachment_url"].is_null());
    // Lampiran kedua yang tidak boleh menimpa bukti utama:
    // bukti pembayaran reimbursement dan bukti pengembalian aset.
    for prefix in ["payment_proof", "return_attachment", "handover"] {
        let path = item[format!("{prefix}_path")].as_str().map(str::to_string);
        if let Some(url) = files::attachment_url_for_path(path.as_deref()) {
            item[format!("{prefix}_url")] = json!(url);
        }
        item[format!("has_{prefix}")] = json!(!item[format!("{prefix}_url")].is_null());
    }
    if let Some(method) = item["payment_method"].as_str().map(str::to_string) {
        item["payment_method_label"] = json!(payment_method_label(&method));
    }
    // Alias baca kontrak mobile/dashboard agar round-trip
    // tidak kehilangan field yang dikirim saat create.
    if !item["deadline"].is_null() {
        item["due_at"] = item["deadline"].clone();
        if let Some(deadline) = item["deadline"].as_str().map(str::to_string) {
            item["deadline_date"] = json!(deadline.get(..10).map(str::to_string));
            item["deadline_time"] = json!(deadline.get(11..16).map(str::to_string));
        }
    }
    // target_type tugas selalu ada, termasuk tanpa deadline.
    if item.get("assignee_id").is_some() || item.get("division_id").is_some() {
        if item.get("assigned_by").is_some() {
            item["target_type"] = json!(if item["division_id"].as_i64().is_some()
                && item["assignee_id"].as_i64().is_none()
            {
                "division"
            } else {
                "employee"
            });
        }
    }
    if !item["published_at"].is_null() {
        item["publish_at"] = item["published_at"].clone();
        item["scheduled_at"] = item["published_at"].clone();
    }
    if !item["effective_at"].is_null() {
        item["valid_from"] = item["effective_at"].clone();
        item["effective_date"] = item["effective_at"].clone();
    }
    if !item["expires_at"].is_null() && item["valid_until"].is_null() {
        item["valid_until"] = item["expires_at"].clone();
    }
    if !item["paid_at"].is_null() {
        item["paid_date"] = json!(
            item["paid_at"]
                .as_str()
                .and_then(|v| v.get(..10))
                .map(str::to_string)
        );
        item["is_paid"] = json!(true);
    }
    clean_item(item)
}

// ---------- Label orang: nama + jabatan + NIK ----------
//
// Item HR tidak boleh hanya membawa ID mentah untuk
// reviewer/approver/assignee/owner/peminjam/pembuat/aktor.
// `enrich_person_labels` menambahkan `{prefix}_name`,
// `{prefix}_position`, `{prefix}_employee_number`,
// `{prefix}_nik` (alias nomor induk karyawan = employee_number,
// BUKAN NIK KTP) dan `{prefix}_label` siap tampil, dengan satu
// query batch ke users (bukan N+1 per baris).

/// Field ID orang -> prefix label yang diisi.
const PERSON_LABEL_FIELDS: &[(&str, &[&str])] = &[
    ("user_id", &["owner", "employee", "user"]),
    ("owner_id", &["owner"]),
    ("employee_id", &["employee"]),
    ("assignee_id", &["assignee"]),
    ("assigned_by", &["assigned_by", "assigner"]),
    ("reviewer_id", &["reviewer"]),
    ("reviewed_by", &["reviewer"]),
    ("approver_id", &["approver"]),
    ("approved_by", &["approver"]),
    ("decided_by", &["decided_by", "decider"]),
    ("borrower_id", &["borrower"]),
    ("created_by", &["created_by", "creator"]),
    ("paid_by", &["paid_by", "payer"]),
    ("reporter_id", &["reporter"]),
    ("actor_id", &["actor"]),
    ("supervisor_id", &["supervisor"]),
    ("head_id", &["head"]),
    ("handover_by", &["handover"]),
    ("handover_id", &["handover"]),
    ("requester_id", &["requester"]),
    ("target_id", &["target"]),
];

row!(PersonLabelRow {
    id: i64,
    name: String,
    position: String,
    employee_number: Option<String>,
});

/// Label siap tampil: "Nama (Jabatan) \u{b7} EMP-2026-0001".
fn person_label(name: &str, position: &str, employee_number: Option<&str>) -> String {
    let mut label = name.to_string();
    if !position.trim().is_empty() {
        label.push_str(&format!(" ({})", position.trim()));
    }
    if let Some(number) = employee_number.filter(|v| !v.trim().is_empty()) {
        label.push_str(&format!(" \u{b7} {}", number.trim()));
    }
    label
}

pub async fn enrich_person_labels(items: &mut [Value]) {
    use std::collections::{HashMap, HashSet};
    let mut wanted: HashSet<i64> = HashSet::new();
    for item in items.iter() {
        for (id_field, _) in PERSON_LABEL_FIELDS {
            if let Some(id) = item[*id_field].as_i64().filter(|id| *id > 0) {
                wanted.insert(id);
            }
        }
    }
    if wanted.is_empty() {
        return;
    }
    let people: HashMap<i64, PersonLabelRow> = db::table("users")
        .select(["id", "name", "position", "employee_number"])
        .filter(col("id").is_in(wanted.into_iter().collect::<Vec<_>>()))
        .get::<PersonLabelRow>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|row| (row.id, row))
        .collect();
    if people.is_empty() {
        return;
    }
    for item in items.iter_mut() {
        for (id_field, prefixes) in PERSON_LABEL_FIELDS {
            let Some(person) = item[*id_field]
                .as_i64()
                .and_then(|id| people.get(&id))
            else {
                continue;
            };
            for prefix in *prefixes {
                if item[format!("{prefix}_name")].as_str().is_none_or(|v| v.is_empty()) {
                    item[format!("{prefix}_name")] = json!(person.name);
                }
                if item[format!("{prefix}_position")]
                    .as_str()
                    .is_none_or(|v| v.is_empty())
                    && !person.position.trim().is_empty()
                {
                    item[format!("{prefix}_position")] = json!(person.position);
                }
                if let Some(number) = &person.employee_number {
                    if item[format!("{prefix}_employee_number")].is_null() {
                        item[format!("{prefix}_employee_number")] = json!(number);
                    }
                    if item[format!("{prefix}_nik")].is_null() {
                        item[format!("{prefix}_nik")] = json!(number);
                    }
                }
                if item[format!("{prefix}_label")].as_str().is_none_or(|v| v.is_empty()) {
                    item[format!("{prefix}_label")] = json!(person_label(
                        &person.name,
                        &person.position,
                        person.employee_number.as_deref(),
                    ));
                }
            }
        }
    }
}

// ---------- Jejak audit persetujuan ----------

/// Catat satu peristiwa audit. Nama+jabatan aktor disalin saat
/// kejadian agar jejak tetap terbaca walau profil berubah.
pub async fn audit(
    actor: &Value,
    action: &str,
    entity_type: &str,
    entity_id: Option<i64>,
    decision: &str,
    note: &str,
    metadata: Value,
) {
    let now = now_string();
    let _ = db::table("audit_logs")
        .insert(values! {
            actor_id: actor["id"].as_i64(),
            actor_name: actor["name"].as_str().unwrap_or_default(),
            actor_position: actor["position"].as_str().unwrap_or_default(),
            action: action,
            entity_type: entity_type,
            entity_id: entity_id,
            decision: decision,
            note: note,
            metadata_json: metadata.to_string(),
            created_at: now.clone(),
            updated_at: now,
        })
        .await;
}

row!(AuditRow {
    id: i64,
    actor_id: Option<i64>,
    actor_name: String,
    actor_position: String,
    action: String,
    entity_type: String,
    entity_id: Option<i64>,
    decision: String,
    note: String,
    metadata_json: String,
    created_at: Option<String>,
});

const AUDIT_COLUMNS: [&str; 11] = [
    "id",
    "actor_id",
    "actor_name",
    "actor_position",
    "action",
    "entity_type",
    "entity_id",
    "decision",
    "note",
    "metadata_json",
    "created_at",
];

/// Bersihkan metadata audit untuk ditampilkan manusia: entri
/// null/string kosong dibuang rekursif (mis. `division_id: null`
/// pada tugas tanpa divisi tidak lagi tampil mentah di dashboard).
/// Nilai false/0 dipertahankan karena bermakna.
fn clean_metadata(value: Value) -> Value {
    match value {
        Value::Object(map) => Value::Object(
            map.into_iter()
                .filter(|(_, v)| !v.is_null() && v.as_str() != Some(""))
                .map(|(k, v)| (k, clean_metadata(v)))
                .collect(),
        ),
        Value::Array(items) => Value::Array(
            items
                .into_iter()
                .filter(|v| !v.is_null() && v.as_str() != Some(""))
                .map(clean_metadata)
                .collect(),
        ),
        other => other,
    }
}

/// Field metadata `*_id` -> (field nama, tabel sumber nama).
/// Dashboard menampilkan nama hasil resolusi ini, bukan ID mentah
/// yang harus ditebak/diketik manual.
const AUDIT_METADATA_NAMES: [(&str, &str, &str); 14] = [
    ("assignee_id", "assignee_name", "users"),
    ("user_id", "user_name", "users"),
    ("employee_id", "employee_name", "users"),
    ("supervisor_id", "supervisor_name", "users"),
    ("actor_id", "actor_name", "users"),
    ("created_by", "creator_name", "users"),
    ("reviewed_by", "reviewer_name", "users"),
    ("approved_by", "approver_name", "users"),
    ("paid_by", "paid_by_name", "users"),
    ("borrower_id", "borrower_name", "users"),
    ("division_id", "division_name", "divisions"),
    ("office_id", "office_name", "offices"),
    ("shift_id", "shift_name", "shifts"),
    ("asset_id", "asset_name", "assets"),
];

row!(IdNameRow {
    id: i64,
    name: String,
});

async fn name_map(table: &str, ids: Vec<i64>) -> std::collections::HashMap<i64, String> {
    if ids.is_empty() {
        return Default::default();
    }
    db::table(table)
        .select(["id", "name"])
        .filter(col("id").is_in(ids))
        .get::<IdNameRow>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|row| (row.id, row.name))
        .collect()
}

/// Tambahkan `*_name` ke metadata audit dari ID yang ada di
/// dalamnya. Satu query per tabel sumber (bukan per baris).
async fn enrich_audit_metadata(items: &mut [Value]) {
    use std::collections::{HashMap, HashSet};
    let mut wanted: HashMap<&str, HashSet<i64>> = HashMap::new();
    for item in items.iter() {
        if let Some(meta) = item["metadata"].as_object() {
            for (id_field, _, table) in AUDIT_METADATA_NAMES {
                if let Some(id) = meta.get(id_field).and_then(Value::as_i64) {
                    wanted.entry(table).or_default().insert(id);
                }
            }
        }
    }
    let mut names: HashMap<&str, HashMap<i64, String>> = HashMap::new();
    for (table, ids) in wanted {
        names.insert(table, name_map(table, ids.into_iter().collect()).await);
    }
    for item in items.iter_mut() {
        if let Some(meta) = item["metadata"].as_object_mut() {
            for (id_field, name_field, table) in AUDIT_METADATA_NAMES {
                if meta.contains_key(name_field) {
                    continue;
                }
                if let Some(name) = meta
                    .get(id_field)
                    .and_then(Value::as_i64)
                    .and_then(|id| names.get(table).and_then(|m| m.get(&id)))
                {
                    meta.insert(name_field.to_string(), json!(name));
                }
            }
        }
    }
}

fn audit_json(row: AuditRow) -> Value {
    let mut item = row.into_json();
    let raw = item["metadata_json"].as_str().unwrap_or_default();
    let metadata = serde_json::from_str::<Value>(raw).unwrap_or_else(|_| json!({}));
    item["metadata"] = clean_metadata(metadata);
    // JSON mentah tidak dikirim ke klien: dashboard cukup membaca
    // `metadata` terstruktur yang sudah bersih + nama ter-resolusi.
    if let Some(map) = item.as_object_mut() {
        map.remove("metadata_json");
    }
    if !item["decision"].as_str().unwrap_or_default().is_empty() {
        item["decision_label"] = json!(decision_label(
            item["decision"].as_str().unwrap_or_default(),
            item["actor_name"].as_str().unwrap_or_default(),
            item["actor_position"].as_str().unwrap_or_default(),
        ));
    }
    clean_item(item)
}

pub async fn audit_list(limit: u64) -> Vec<Value> {
    let mut items = audit_list_unenriched(limit).await;
    enrich_person_labels(&mut items).await;
    items
}

async fn audit_list_unenriched(limit: u64) -> Vec<Value> {
    let mut items: Vec<Value> = db::table("audit_logs")
        .select(AUDIT_COLUMNS)
        .order_by(col("id").desc())
        .limit(limit)
        .get::<AuditRow>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(audit_json)
        .collect();
    enrich_audit_metadata(&mut items).await;
    items
}

pub async fn audit_for(entity_type: &str, entity_id: i64) -> Vec<Value> {
    let mut items = audit_for_unenriched(entity_type, entity_id).await;
    enrich_person_labels(&mut items).await;
    items
}

async fn audit_for_unenriched(entity_type: &str, entity_id: i64) -> Vec<Value> {
    let mut items: Vec<Value> = db::table("audit_logs")
        .select(AUDIT_COLUMNS)
        .filter(col("entity_type").eq(entity_type) & col("entity_id").eq(entity_id))
        .order_by(col("id").asc())
        .limit(100)
        .get::<AuditRow>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(audit_json)
        .collect();
    enrich_audit_metadata(&mut items).await;
    items
}

// ---------- Divisi ----------

row!(DivisionRow {
    id: i64,
    name: String,
    code: Option<String>,
    description: String,
    status: String,
    supervisor_id: Option<i64>,
    supervisor_name: Option<String>,
    supervisor_position: Option<String>,
    member_count: Option<i64>,
    created_by: Option<i64>,
    created_at: Option<String>,
    updated_at: Option<String>,
});

fn division_query() -> db::Builder {
    let members = db::table("users")
        .select(("division_id", col("*").count().alias("cnt")))
        .filter(col("division_id").is_not_null() & col("account_status").eq("approved"))
        .group_by(["division_id"]);
    db::table("divisions as d")
        .select([
            "d.id as id",
            "d.name as name",
            "d.code as code",
            "d.description as description",
            "d.status as status",
            "d.supervisor_id as supervisor_id",
            "sup.name as supervisor_name",
            "sup.position as supervisor_position",
            "mem.cnt as member_count",
            "d.created_by as created_by",
            "d.created_at as created_at",
            "d.updated_at as updated_at",
        ])
        .left_join("users as sup", col("sup.id").eq(col("d.supervisor_id")))
        .left_join(
            db::sub(members, "mem"),
            col("mem.division_id").eq(col("d.id")),
        )
}

fn division_json_from(row: DivisionRow) -> Value {
    let mut item = row.into_json();
    // Alias kontrak options: kepala divisi tanpa menebak
    // supervisor_id adalah head.
    item["head_id"] = item["supervisor_id"].clone();
    item["head_name"] = item["supervisor_name"].clone();
    item["member_count"] = json!(item["member_count"].as_i64().unwrap_or(0));
    present(item)
}

pub async fn divisions_list() -> Vec<Value> {
    let mut items = divisions_list_unenriched().await;
    enrich_person_labels(&mut items).await;
    items
}

async fn divisions_list_unenriched() -> Vec<Value> {
    division_query()
        .order_by(col("d.name").asc())
        .get::<DivisionRow>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(division_json_from)
        .collect()
}

pub async fn division_json(id: i64) -> Value {
    division_query()
        .filter(col("d.id").eq(id))
        .first::<DivisionRow>()
        .await
        .ok()
        .flatten()
        .map(division_json_from)
        .unwrap_or_else(|| json!(null))
}

pub async fn division_exists(id: i64) -> bool {
    db::table("divisions")
        .filter(col("id").eq(id))
        .exists()
        .await
        .unwrap_or(false)
}

pub async fn division_supervisor_id(id: i64) -> Option<i64> {
    #[derive(db::FromRow)]
    struct Row {
        supervisor_id: Option<i64>,
    }
    db::table("divisions")
        .select(["supervisor_id"])
        .filter(col("id").eq(id))
        .first::<Row>()
        .await
        .ok()
        .flatten()
        .and_then(|r| r.supervisor_id)
}

pub async fn insert_division(
    name: &str,
    code: Option<&str>,
    description: &str,
    supervisor_id: Option<i64>,
    created_by: i64,
) -> Option<i64> {
    let now = now_string();
    db::table("divisions")
        .insert_get_id(
            values! {
                name: name,
                code: code,
                description: description,
                supervisor_id: supervisor_id,
                created_by: created_by,
                created_at: now.clone(),
                updated_at: now,
            },
            "id",
        )
        .await
        .ok()
}

pub async fn update_division(
    id: i64,
    name: &str,
    code: Option<&str>,
    description: &str,
    supervisor_id: Option<i64>,
) -> u64 {
    db::table("divisions")
        .filter(col("id").eq(id))
        .update(values! {
            name: name,
            code: code,
            description: description,
            supervisor_id: supervisor_id,
            updated_at: now_string(),
        })
        .await
        .unwrap_or(0)
}

pub async fn delete_division(id: i64) -> u64 {
    // Anggota dilepas dulu agar tidak menunjuk divisi hantu;
    // teks division disinkronkan kosong agar JSON tidak menampilkan
    // nama divisi yang sudah dihapus.
    let _ = db::table("users")
        .filter(col("division_id").eq(id))
        .update(values! {
            division_id: Option::<i64>::None,
            division: "",
            updated_at: now_string(),
        })
        .await;
    db::table("divisions")
        .filter(col("id").eq(id))
        .delete()
        .await
        .unwrap_or(0)
}

/// Tetapkan divisi karyawan (sekalian sinkron teks division lama).
pub async fn assign_user_division(user_id: i64, division_id: Option<i64>) {
    let name = match division_id {
        Some(id) => {
            #[derive(db::FromRow)]
            struct Row {
                name: String,
            }
            db::table("divisions")
                .select(["name"])
                .filter(col("id").eq(id))
                .first::<Row>()
                .await
                .ok()
                .flatten()
                .map(|r| r.name)
                .unwrap_or_default()
        }
        None => String::new(),
    };
    let _ = db::table("users")
        .filter(col("id").eq(user_id))
        .update(values! {
            division_id: division_id,
            division: name,
            updated_at: now_string(),
        })
        .await;
}

// ---------- Kontak chat ----------

row!(ContactRow {
    id: i64,
    name: String,
    username: String,
    position: String,
    role: String,
    division_id: Option<i64>,
    division: String,
    supervisor_id: Option<i64>,
    avatar_path: Option<String>,
});

/// Kontak chat: karyawan approved saja, tanpa data sensitif
/// (gaji/telepon/alamat tidak ikut).
pub async fn contacts() -> Vec<Value> {
    db::table("users")
        .select([
            "id",
            "name",
            "username",
            "position",
            "role",
            "division_id",
            "division",
            "supervisor_id",
            "avatar_path",
        ])
        .filter(col("account_status").eq("approved"))
        .order_by(col("name").asc())
        .limit(500)
        .get::<ContactRow>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|r| {
            let avatar_url = files::url_of("avatars", r.avatar_path.as_deref());
            let role = r.role.clone();
            let mut item = r.into_json();
            item["avatar_url"] = json!(avatar_url);
            item["division_name"] = item["division"].clone();
            item["role_canonical"] = json!(crate::domain::rbac::Role::parse(&role).as_str());
            clean_item(item)
        })
        .collect()
}

pub async fn division_member_ids(division_id: i64) -> Vec<i64> {
    #[derive(db::FromRow)]
    struct Row {
        id: i64,
    }
    db::table("users")
        .select(["id"])
        .filter(col("division_id").eq(division_id) & col("account_status").eq("approved"))
        .get::<Row>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|r| r.id)
        .collect()
}

// ---------- WFH ----------

row!(WfhRow {
    id: i64,
    user_id: i64,
    employee_name: Option<String>,
    start_date: String,
    end_date: String,
    reason: String,
    location_note: String,
    office_id: Option<i64>,
    office_name: Option<String>,
    status: String,
    reviewed_by: Option<i64>,
    reviewer_name: Option<String>,
    reviewer_position: Option<String>,
    reviewed_at: Option<String>,
    review_note: Option<String>,
    attachment_name: Option<String>,
    attachment_path: Option<String>,
    attachment_mime: Option<String>,
    attachment_size: Option<i64>,
    created_at: Option<String>,
    updated_at: Option<String>,
});

fn wfh_query() -> db::Builder {
    db::table("wfh_requests as w")
        .select([
            "w.id as id",
            "w.user_id as user_id",
            "u.name as employee_name",
            "w.start_date as start_date",
            "w.end_date as end_date",
            "w.reason as reason",
            "w.location_note as location_note",
            "w.office_id as office_id",
            "off.name as office_name",
            "w.status as status",
            "w.reviewed_by as reviewed_by",
            "r.name as reviewer_name",
            "r.position as reviewer_position",
            "w.reviewed_at as reviewed_at",
            "w.review_note as review_note",
            "w.attachment_name as attachment_name",
            "w.attachment_path as attachment_path",
            "w.attachment_mime as attachment_mime",
            "w.attachment_size as attachment_size",
            "w.created_at as created_at",
            "w.updated_at as updated_at",
        ])
        .join("users as u", col("u.id").eq(col("w.user_id")))
        .left_join("offices as off", col("off.id").eq(col("w.office_id")))
        .left_join("users as r", col("r.id").eq(col("w.reviewed_by")))
}

fn wfh_json_from(row: WfhRow) -> Value {
    let mut item = with_decision(row.into_json());
    item["owner_id"] = item["user_id"].clone();
    item["owner_name"] = item["employee_name"].clone();
    present(item)
}

pub async fn wfh_json(id: i64) -> Value {
    wfh_query()
        .filter(col("w.id").eq(id))
        .first::<WfhRow>()
        .await
        .ok()
        .flatten()
        .map(wfh_json_from)
        .unwrap_or_else(|| json!(null))
}

pub async fn wfh_list_mine(user_id: i64) -> Vec<Value> {
    let mut items = wfh_list_mine_unenriched(user_id).await;
    enrich_person_labels(&mut items).await;
    items
}

async fn wfh_list_mine_unenriched(user_id: i64) -> Vec<Value> {
    wfh_query()
        .filter(col("w.user_id").eq(user_id))
        .order_by(col("w.id").desc())
        .limit(100)
        .get::<WfhRow>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(wfh_json_from)
        .collect()
}

/// Pending yang boleh diputuskan aktor: admin/HR semua, atasan
/// bawahan langsung + anggota divisi yang ia pimpin.
pub async fn wfh_list_pending(actor_id: i64, approve_any: bool) -> Vec<Value> {
    let mut items = wfh_list_pending_unenriched(actor_id, approve_any).await;
    enrich_person_labels(&mut items).await;
    items
}

async fn wfh_list_pending_unenriched(actor_id: i64, approve_any: bool) -> Vec<Value> {
    let mut query = wfh_query()
        .filter(col("w.status").eq("pending"))
        .order_by(col("w.id").desc())
        .limit(100);
    if !approve_any {
        let subordinates = db::table("users")
            .select(["id"])
            .filter(col("supervisor_id").eq(actor_id));
        let division_members = db::table("users as m")
            .select(["m.id as id"])
            .join("divisions as d", col("d.id").eq(col("m.division_id")))
            .filter(col("d.supervisor_id").eq(actor_id));
        query = query.filter(
            col("w.user_id").is_in(subordinates) | col("w.user_id").is_in(division_members),
        );
    }
    query
        .get::<WfhRow>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(wfh_json_from)
        .collect()
}

pub async fn wfh_overlap_count(user_id: i64, start: &str, end: &str) -> i64 {
    db::table("wfh_requests")
        .filter(
            col("user_id").eq(user_id)
                & col("status").is_in(["pending", "disetujui"])
                & col("start_date").le(end)
                & col("end_date").ge(start),
        )
        .count()
        .await
        .unwrap_or(0) as i64
}

/// Tumpang tindih WFH selain baris `exclude_id` (update).
pub async fn wfh_overlap_count_excluding(
    user_id: i64,
    start: &str,
    end: &str,
    exclude_id: i64,
) -> i64 {
    db::table("wfh_requests")
        .filter(
            col("user_id").eq(user_id)
                & col("id").ne(exclude_id)
                & col("status").is_in(["pending", "disetujui"])
                & col("start_date").le(end)
                & col("end_date").ge(start),
        )
        .count()
        .await
        .unwrap_or(0) as i64
}

/// Hasil insert WFH atomik: tumpang tindih diperiksa di dalam
/// transaksi yang sama dengan insert, jadi dua pengajuan bersamaan
/// tidak bisa sama-sama lolos pemeriksaan overlap.
pub enum WfhInsert {
    Created(i64),
    Overlap,
    Failed,
}

pub async fn insert_wfh_checked(
    user_id: i64,
    start_date: &str,
    end_date: &str,
    reason: &str,
    location_note: &str,
) -> WfhInsert {
    let (start, end, reason, note) = (
        start_date.to_string(),
        end_date.to_string(),
        reason.to_string(),
        location_note.to_string(),
    );
    let result = db::transaction(async move |_tx| {
        let overlap = db::table("wfh_requests")
            .filter(
                col("user_id").eq(user_id)
                    & col("status").is_in(["pending", "disetujui"])
                    & col("start_date").le(end.as_str())
                    & col("end_date").ge(start.as_str()),
            )
            .count()
            .await
            .unwrap_or(0);
        if overlap > 0 {
            return Ok(WfhInsert::Overlap);
        }
        let now = now_string();
        match db::table("wfh_requests")
            .insert_get_id(
                values! {
                    user_id: user_id,
                    start_date: start.as_str(),
                    end_date: end.as_str(),
                    reason: reason.as_str(),
                    location_note: note.as_str(),
                    status: "pending",
                    created_at: now.clone(),
                    updated_at: now,
                },
                "id",
            )
            .await
        {
            Ok(id) => Ok(WfhInsert::Created(id)),
            Err(error) => Err(error),
        }
    })
    .await;
    result.unwrap_or(WfhInsert::Failed)
}

/// (user_id, status) pemilik pengajuan WFH.
pub async fn wfh_owner(id: i64) -> Option<(i64, String)> {
    #[derive(db::FromRow)]
    struct Row {
        user_id: i64,
        status: String,
    }
    db::table("wfh_requests")
        .select(["user_id", "status"])
        .filter(col("id").eq(id))
        .first::<Row>()
        .await
        .ok()
        .flatten()
        .map(|r| (r.user_id, r.status))
}

pub async fn decide_wfh(id: i64, status: &str, reviewer_id: i64, note: &str) -> u64 {
    let now = now_string();
    db::table("wfh_requests")
        .filter(col("id").eq(id) & col("status").eq("pending"))
        .update(values! {
            status: status,
            reviewed_by: reviewer_id,
            reviewed_at: now.clone(),
            review_note: note,
            updated_at: now,
        })
        .await
        .unwrap_or(0)
}

/// Id pengajuan WFH disetujui yang mencakup tanggal, bila ada.
pub async fn approved_wfh_on(user_id: i64, date: &str) -> Option<i64> {
    #[derive(db::FromRow)]
    struct Row {
        id: i64,
    }
    db::table("wfh_requests")
        .select(["id"])
        .filter(
            col("user_id").eq(user_id)
                & col("status").eq("disetujui")
                & col("start_date").le(date)
                & col("end_date").ge(date),
        )
        .order_by(col("id").desc())
        .first::<Row>()
        .await
        .ok()
        .flatten()
        .map(|r| r.id)
}

// ---------- Tugas + laporan progress ----------

row!(TaskRow {
    id: i64,
    title: String,
    description: String,
    assigned_by: Option<i64>,
    assigner_name: Option<String>,
    assignee_id: Option<i64>,
    assignee_name: Option<String>,
    division_id: Option<i64>,
    division_name: Option<String>,
    deadline: Option<String>,
    priority: String,
    status: String,
    progress_percent: i64,
    evidence_name: Option<String>,
    evidence_path: Option<String>,
    evidence_mime: Option<String>,
    evidence_size: Option<i64>,
    completed_at: Option<String>,
    reviewed_by: Option<i64>,
    reviewer_name: Option<String>,
    reviewer_position: Option<String>,
    reviewed_at: Option<String>,
    review_note: Option<String>,
    rating: Option<i64>,
    created_at: Option<String>,
    updated_at: Option<String>,
});

fn task_query() -> db::Builder {
    db::table("tasks as t")
        .select([
            "t.id as id",
            "t.title as title",
            "t.description as description",
            "t.assigned_by as assigned_by",
            "ab.name as assigner_name",
            "t.assignee_id as assignee_id",
            "ae.name as assignee_name",
            "t.division_id as division_id",
            "d.name as division_name",
            "t.deadline as deadline",
            "t.priority as priority",
            "t.status as status",
            "t.progress_percent as progress_percent",
            "t.evidence_name as evidence_name",
            "t.evidence_path as evidence_path",
            "t.evidence_mime as evidence_mime",
            "t.evidence_size as evidence_size",
            "t.completed_at as completed_at",
            "t.reviewed_by as reviewed_by",
            "r.name as reviewer_name",
            "r.position as reviewer_position",
            "t.reviewed_at as reviewed_at",
            "t.review_note as review_note",
            "t.rating as rating",
            "t.created_at as created_at",
            "t.updated_at as updated_at",
        ])
        .left_join("users as ab", col("ab.id").eq(col("t.assigned_by")))
        .left_join("users as ae", col("ae.id").eq(col("t.assignee_id")))
        .left_join("divisions as d", col("d.id").eq(col("t.division_id")))
        .left_join("users as r", col("r.id").eq(col("t.reviewed_by")))
}

fn task_json_from(row: TaskRow) -> Value {
    let mut item = with_decision(row.into_json());
    item["due_at"] = item["deadline"].clone();
    item["assigned_by_name"] = item["assigner_name"].clone();
    present(item)
}

pub async fn task_json(id: i64) -> Value {
    task_query()
        .filter(col("t.id").eq(id))
        .first::<TaskRow>()
        .await
        .ok()
        .flatten()
        .map(task_json_from)
        .unwrap_or_else(|| json!(null))
}

/// Tugas yang terlihat aktor: miliknya, yang ia beri, tugas
/// bawahan langsungnya, dan tugas divisi yang ia pimpin
/// (division_id hanya diteruskan handler bila aktor memimpin
/// divisi itu; anggota biasa tidak melihat semua tugas divisi),
/// atau semua bila owner/HR.
pub async fn tasks_visible(user_id: i64, division_id: Option<i64>, see_all: bool) -> Vec<Value> {
    let mut items = tasks_visible_unenriched(user_id, division_id, see_all).await;
    enrich_person_labels(&mut items).await;
    items
}

async fn tasks_visible_unenriched(user_id: i64, division_id: Option<i64>, see_all: bool) -> Vec<Value> {
    let mut query = task_query().order_by(col("t.id").desc()).limit(200);
    if !see_all {
        let subordinates = db::table("users")
            .select(["id"])
            .filter(col("supervisor_id").eq(user_id));
        let mut condition = col("t.assignee_id").eq(user_id)
            | col("t.assigned_by").eq(user_id)
            | col("t.assignee_id").is_in(subordinates);
        if let Some(division_id) = division_id {
            condition = condition | col("t.division_id").eq(division_id);
        }
        query = query.filter(condition);
    }
    query
        .get::<TaskRow>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(task_json_from)
        .collect()
}

pub struct NewTask<'a> {
    pub title: &'a str,
    pub description: &'a str,
    pub assigned_by: i64,
    pub assignee_id: Option<i64>,
    pub division_id: Option<i64>,
    pub deadline: Option<&'a str>,
    pub priority: &'a str,
}

pub async fn insert_task(item: &NewTask<'_>) -> Option<i64> {
    let now = now_string();
    db::table("tasks")
        .insert_get_id(
            values! {
                title: item.title,
                description: item.description,
                assigned_by: item.assigned_by,
                assignee_id: item.assignee_id,
                division_id: item.division_id,
                deadline: item.deadline,
                priority: item.priority,
                status: "todo",
                progress_percent: 0i64,
                created_at: now.clone(),
                updated_at: now,
            },
            "id",
        )
        .await
        .ok()
}

pub struct TaskUpdate<'a> {
    pub status: &'a str,
    pub progress_percent: i64,
    pub evidence_name: Option<&'a str>,
    pub evidence_path: Option<&'a str>,
    pub evidence_mime: Option<&'a str>,
    pub evidence_size: Option<i64>,
    pub completed_at: Option<String>,
    pub reviewed_by: Option<i64>,
    pub reviewed_at: Option<String>,
    pub review_note: Option<&'a str>,
    pub rating: Option<i64>,
}

pub async fn update_task(id: i64, item: &TaskUpdate<'_>) -> u64 {
    db::table("tasks")
        .filter(col("id").eq(id))
        .update(values! {
            status: item.status,
            progress_percent: item.progress_percent,
            evidence_name: item.evidence_name,
            evidence_path: item.evidence_path,
            evidence_mime: item.evidence_mime,
            evidence_size: item.evidence_size,
            completed_at: item.completed_at.clone(),
            reviewed_by: item.reviewed_by,
            reviewed_at: item.reviewed_at.clone(),
            review_note: item.review_note,
            rating: item.rating,
            updated_at: now_string(),
        })
        .await
        .unwrap_or(0)
}

row!(ProgressRow {
    id: i64,
    task_id: i64,
    task_title: Option<String>,
    user_id: i64,
    employee_name: Option<String>,
    progress_percent: i64,
    note: String,
    result: String,
    report_date: Option<String>,
    evidence_name: Option<String>,
    evidence_path: Option<String>,
    evidence_mime: Option<String>,
    evidence_size: Option<i64>,
    status: String,
    reviewed_by: Option<i64>,
    reviewer_name: Option<String>,
    reviewer_position: Option<String>,
    reviewed_at: Option<String>,
    review_note: Option<String>,
    rating: Option<i64>,
    created_at: Option<String>,
    updated_at: Option<String>,
});

fn progress_query() -> db::Builder {
    db::table("task_progress_reports as p")
        .select([
            "p.id as id",
            "p.task_id as task_id",
            "t.title as task_title",
            "p.user_id as user_id",
            "u.name as employee_name",
            "p.progress_percent as progress_percent",
            "p.note as note",
            "p.result as result",
            "p.report_date as report_date",
            "p.evidence_name as evidence_name",
            "p.evidence_path as evidence_path",
            "p.evidence_mime as evidence_mime",
            "p.evidence_size as evidence_size",
            "p.status as status",
            "p.reviewed_by as reviewed_by",
            "r.name as reviewer_name",
            "r.position as reviewer_position",
            "p.reviewed_at as reviewed_at",
            "p.review_note as review_note",
            "p.rating as rating",
            "p.created_at as created_at",
            "p.updated_at as updated_at",
        ])
        .join("users as u", col("u.id").eq(col("p.user_id")))
        .join("tasks as t", col("t.id").eq(col("p.task_id")))
        .left_join("users as r", col("r.id").eq(col("p.reviewed_by")))
}

fn progress_json_from(row: ProgressRow) -> Value {
    let mut item = with_decision(row.into_json());
    item["title"] = item["task_title"].clone();
    item["percent"] = item["progress_percent"].clone();
    if item["result"].as_str().unwrap_or_default().is_empty() {
        item["result"] = item["note"].clone();
    }
    if item["report_date"].is_null() {
        item["report_date"] = json!(
            item["created_at"]
                .as_str()
                .and_then(|v| v.get(..10))
                .map(str::to_string)
        );
    }
    item["date"] = item["report_date"].clone();
    item["owner_id"] = item["user_id"].clone();
    item["owner_name"] = item["employee_name"].clone();
    item["reporter_id"] = item["user_id"].clone();
    item["reporter_name"] = item["employee_name"].clone();
    present(item)
}

pub async fn progress_list(task_id: i64) -> Vec<Value> {
    let mut items = progress_list_unenriched(task_id).await;
    enrich_person_labels(&mut items).await;
    items
}

async fn progress_list_unenriched(task_id: i64) -> Vec<Value> {
    progress_query()
        .filter(col("p.task_id").eq(task_id))
        .order_by(col("p.id").desc())
        .limit(100)
        .get::<ProgressRow>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(progress_json_from)
        .collect()
}

/// Laporan progress yang terlihat pengguna: milik sendiri, pada
/// tugas yang ia berikan, laporan bawahan langsung, atau tugas
/// divisi yang ia pimpin. Hanya owner/HR melihat semua.
pub async fn progress_visible(user_id: i64, division_id: Option<i64>, see_all: bool) -> Vec<Value> {
    let mut items = progress_visible_unenriched(user_id, division_id, see_all).await;
    enrich_person_labels(&mut items).await;
    items
}

async fn progress_visible_unenriched(user_id: i64, division_id: Option<i64>, see_all: bool) -> Vec<Value> {
    let mut query = progress_query().order_by(col("p.id").desc()).limit(200);
    if !see_all {
        let subordinates = db::table("users")
            .select(["id"])
            .filter(col("supervisor_id").eq(user_id));
        let mut condition = col("p.user_id").eq(user_id)
            | col("t.assigned_by").eq(user_id)
            | col("p.user_id").is_in(subordinates);
        if let Some(division_id) = division_id {
            condition = condition | col("t.division_id").eq(division_id);
        }
        query = query.filter(condition);
    }
    query
        .get::<ProgressRow>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(progress_json_from)
        .collect()
}

pub async fn progress_json(id: i64) -> Value {
    progress_query()
        .filter(col("p.id").eq(id))
        .first::<ProgressRow>()
        .await
        .ok()
        .flatten()
        .map(progress_json_from)
        .unwrap_or_else(|| json!(null))
}

pub struct NewProgress<'a> {
    pub task_id: i64,
    pub user_id: i64,
    pub progress_percent: i64,
    pub note: &'a str,
    pub result: &'a str,
    pub report_date: Option<&'a str>,
    pub evidence_name: Option<&'a str>,
    pub evidence_path: Option<&'a str>,
    pub evidence_mime: Option<&'a str>,
    pub evidence_size: Option<i64>,
}

pub async fn insert_progress(item: &NewProgress<'_>) -> Option<i64> {
    let now = now_string();
    db::table("task_progress_reports")
        .insert_get_id(
            values! {
                task_id: item.task_id,
                user_id: item.user_id,
                progress_percent: item.progress_percent,
                note: item.note,
                result: item.result,
                report_date: item.report_date,
                evidence_name: item.evidence_name,
                evidence_path: item.evidence_path,
                evidence_mime: item.evidence_mime,
                evidence_size: item.evidence_size,
                status: "submitted",
                created_at: now.clone(),
                updated_at: now,
            },
            "id",
        )
        .await
        .ok()
}

pub async fn review_progress(
    id: i64,
    status: &str,
    reviewer_id: i64,
    note: &str,
    rating: Option<i64>,
) -> u64 {
    let now = now_string();
    db::table("task_progress_reports")
        .filter(col("id").eq(id) & col("status").eq("submitted"))
        .update(values! {
            status: status,
            reviewed_by: reviewer_id,
            reviewed_at: now.clone(),
            review_note: note,
            rating: rating,
            updated_at: now,
        })
        .await
        .unwrap_or(0)
}

// ---------- Pengumuman ----------

row!(AnnouncementRow {
    id: i64,
    title: String,
    body: String,
    audience: String,
    division_id: Option<i64>,
    division_name: Option<String>,
    office_id: Option<i64>,
    office_name: Option<String>,
    created_by: Option<i64>,
    creator_name: Option<String>,
    pinned: i64,
    status: String,
    priority: String,
    published_at: Option<String>,
    expires_at: Option<String>,
    attachment_name: Option<String>,
    attachment_path: Option<String>,
    attachment_mime: Option<String>,
    attachment_size: Option<i64>,
    created_at: Option<String>,
    updated_at: Option<String>,
});

fn announcement_query() -> db::Builder {
    db::table("announcements as a")
        .select([
            "a.id as id",
            "a.title as title",
            "a.body as body",
            "a.audience as audience",
            "a.division_id as division_id",
            "d.name as division_name",
            "a.office_id as office_id",
            "o.name as office_name",
            "a.created_by as created_by",
            "u.name as creator_name",
            "a.pinned as pinned",
            "a.status as status",
            "a.priority as priority",
            "a.published_at as published_at",
            "a.expires_at as expires_at",
            "a.attachment_name as attachment_name",
            "a.attachment_path as attachment_path",
            "a.attachment_mime as attachment_mime",
            "a.attachment_size as attachment_size",
            "a.created_at as created_at",
            "a.updated_at as updated_at",
        ])
        .left_join("divisions as d", col("d.id").eq(col("a.division_id")))
        .left_join("offices as o", col("o.id").eq(col("a.office_id")))
        .left_join("users as u", col("u.id").eq(col("a.created_by")))
}

fn announcement_json_from(row: AnnouncementRow) -> Value {
    let mut item = row.into_json();
    item["pinned"] = json!(item["pinned"].as_i64() == Some(1));
    // Kontrak audiens eksplisit + nama manusiawi pendamping ID.
    let audience = item["audience"].as_str().unwrap_or("all").to_string();
    item["audience_type"] = json!(audience);
    item["audience_id"] = match audience.as_str() {
        "division" => item["division_id"].clone(),
        "office" => item["office_id"].clone(),
        _ => Value::Null,
    };
    item["audience_name"] = json!(match audience.as_str() {
        "division" => item["division_name"]
            .as_str()
            .unwrap_or("Divisi")
            .to_string(),
        "office" => item["office_name"].as_str().unwrap_or("Kantor").to_string(),
        _ => audience_label("all").to_string(),
    });
    item["audience_label"] = json!(audience_label(&audience));
    item["publish_at"] = item["published_at"].clone();
    present(item)
}

/// Pengumuman untuk aktor: audiens semua, divisi aktor, atau
/// kantor aktor, belum kedaluwarsa. Pengelola (owner/HR) melihat
/// semuanya termasuk draft/kedaluwarsa.
pub async fn announcements_for(
    division_id: Option<i64>,
    office_id: Option<i64>,
    manage: bool,
    today: &str,
) -> Vec<Value> {
    let mut items = announcements_for_unenriched(division_id, office_id, manage, today).await;
    enrich_person_labels(&mut items).await;
    items
}

async fn announcements_for_unenriched(
    division_id: Option<i64>,
    office_id: Option<i64>,
    manage: bool,
    today: &str,
) -> Vec<Value> {
    let mut query = announcement_query()
        .order_by(col("a.pinned").desc())
        .order_by(col("a.id").desc())
        .limit(100);
    if !manage {
        let mut condition = col("a.audience").eq("all");
        if let Some(division_id) = division_id {
            condition = condition
                | (col("a.audience").eq("division") & col("a.division_id").eq(division_id));
        }
        if let Some(office_id) = office_id {
            condition =
                condition | (col("a.audience").eq("office") & col("a.office_id").eq(office_id));
        }
        let publish_deadline = format!("{today} 23:59:59");
        query = query.filter(
            condition
                & col("a.status").eq("published")
                & (col("a.published_at").is_null()
                    | col("a.published_at").le(publish_deadline.as_str()))
                & (col("a.expires_at").is_null() | col("a.expires_at").ge(today)),
        );
    }
    query
        .get::<AnnouncementRow>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(announcement_json_from)
        .collect()
}

pub async fn announcement_json(id: i64) -> Value {
    announcement_query()
        .filter(col("a.id").eq(id))
        .first::<AnnouncementRow>()
        .await
        .ok()
        .flatten()
        .map(announcement_json_from)
        .unwrap_or_else(|| json!(null))
}

pub struct NewAnnouncement<'a> {
    pub title: &'a str,
    pub body: &'a str,
    pub audience: &'a str,
    pub division_id: Option<i64>,
    pub office_id: Option<i64>,
    pub created_by: i64,
    pub pinned: bool,
    pub status: &'a str,
    pub priority: &'a str,
    pub publish_at: Option<&'a str>,
    pub expires_at: Option<&'a str>,
}

pub async fn insert_announcement(item: &NewAnnouncement<'_>) -> Option<i64> {
    let now = now_string();
    db::table("announcements")
        .insert_get_id(
            values! {
                title: item.title,
                body: item.body,
                audience: item.audience,
                division_id: item.division_id,
                office_id: item.office_id,
                created_by: item.created_by,
                pinned: if item.pinned { 1i64 } else { 0 },
                status: item.status,
                priority: item.priority,
                published_at: if item.status == "published" {
                    Some(
                        item.publish_at
                            .map(str::to_string)
                            .unwrap_or_else(|| now.clone()),
                    )
                } else {
                    item.publish_at.map(str::to_string)
                },
                expires_at: item.expires_at,
                created_at: now.clone(),
                updated_at: now,
            },
            "id",
        )
        .await
        .ok()
}

pub async fn delete_announcement(id: i64) -> u64 {
    db::table("announcements")
        .filter(col("id").eq(id))
        .delete()
        .await
        .unwrap_or(0)
}

// ---------- Dokumen karyawan ----------

row!(DocumentRow {
    id: i64,
    user_id: i64,
    employee_name: Option<String>,
    title: String,
    category: String,
    description: String,
    filename: String,
    file_path: String,
    mime: String,
    size_bytes: i64,
    uploaded_by: Option<i64>,
    effective_at: Option<String>,
    expires_at: Option<String>,
    visibility: String,
    division_id: Option<i64>,
    division_name: Option<String>,
    created_at: Option<String>,
    updated_at: Option<String>,
});

fn document_query() -> db::Builder {
    db::table("employee_documents as doc")
        .select([
            "doc.id as id",
            "doc.user_id as user_id",
            "u.name as employee_name",
            "doc.title as title",
            "doc.category as category",
            "doc.description as description",
            "doc.filename as filename",
            "doc.file_path as file_path",
            "doc.mime as mime",
            "doc.size_bytes as size_bytes",
            "doc.uploaded_by as uploaded_by",
            "doc.effective_at as effective_at",
            "doc.expires_at as expires_at",
            "doc.visibility as visibility",
            "doc.division_id as division_id",
            "d.name as division_name",
            "doc.created_at as created_at",
            "doc.updated_at as updated_at",
        ])
        .join("users as u", col("u.id").eq(col("doc.user_id")))
        .left_join("divisions as d", col("d.id").eq(col("doc.division_id")))
}

fn document_json_from(row: DocumentRow) -> Value {
    let mut item = row.into_json();
    item["valid_from"] = item["effective_at"].clone();
    // URL unduh terproteksi token (bukan /files publik): handler
    // memeriksa pemilik/admin/visibilitas sebelum menyajikan.
    let download_url = format!(
        "/api/documents/{}/download",
        item["id"].as_i64().unwrap_or_default()
    );
    item["download_url"] = json!(download_url);
    item["file_url"] = item["download_url"].clone();
    item["owner_id"] = item["user_id"].clone();
    item["owner_name"] = item["employee_name"].clone();
    item["visibility_label"] = json!(match item["visibility"].as_str() {
        Some("division") => "Divisi",
        Some("company") => "Perusahaan",
        _ => "Pribadi",
    });
    item["category_label"] = json!(category_label(
        "documents",
        item["category"].as_str().unwrap_or("umum")
    ));
    // Kontrak lampiran seragam + objek file untuk pemilih berkas.
    item["attachment_url"] = item["download_url"].clone();
    item["attachment_name"] = item["filename"].clone();
    item["attachment_mime"] = item["mime"].clone();
    item["attachment_size"] = item["size_bytes"].clone();
    item["file"] = json!({
        "name": item["filename"],
        "url": download_url,
        "mime": item["mime"],
        "size": item["size_bytes"],
    });
    present(item)
}

/// Dokumen pemilik; `include_company` menambah dokumen
/// visibilitas perusahaan (daftar karyawan), daftar admin per
/// karyawan tidak ikut agar tidak tercampur milik orang lain.
pub async fn documents_for_user(user_id: i64, include_company: bool) -> Vec<Value> {
    let mut items = documents_for_user_unenriched(user_id, include_company).await;
    enrich_person_labels(&mut items).await;
    items
}

async fn documents_for_user_unenriched(user_id: i64, include_company: bool) -> Vec<Value> {
    let mut query = document_query();
    query = if include_company {
        // Pemilik + perusahaan + dokumen divisi snapshot yang
        // sama dengan divisi aktor saat ini. Snapshot menjaga
        // dokumen lama tidak ikut berpindah saat pemilik pindah.
        let actor_divisions = db::table("users")
            .select(["division_id"])
            .filter(col("id").eq(user_id));
        query.filter(
            col("doc.user_id").eq(user_id)
                | col("doc.visibility").eq("company")
                | (col("doc.visibility").eq("division")
                    & col("doc.division_id").is_in(actor_divisions)),
        )
    } else {
        query.filter(col("doc.user_id").eq(user_id))
    };
    query
        .order_by(col("doc.id").desc())
        .limit(100)
        .get::<DocumentRow>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(document_json_from)
        .collect()
}

pub async fn document_json(id: i64) -> Value {
    document_query()
        .filter(col("doc.id").eq(id))
        .first::<DocumentRow>()
        .await
        .ok()
        .flatten()
        .map(document_json_from)
        .unwrap_or_else(|| json!(null))
}

pub struct NewDocument<'a> {
    pub user_id: i64,
    pub title: &'a str,
    pub category: &'a str,
    pub description: &'a str,
    pub filename: &'a str,
    pub file_path: &'a str,
    pub mime: &'a str,
    pub size_bytes: i64,
    pub uploaded_by: i64,
    pub effective_at: Option<&'a str>,
    pub expires_at: Option<&'a str>,
    pub visibility: &'a str,
}

pub async fn insert_document(item: &NewDocument<'_>) -> Option<i64> {
    let now = now_string();
    db::table("employee_documents")
        .insert_get_id(
            values! {
                user_id: item.user_id,
                title: item.title,
                category: item.category,
                description: item.description,
                filename: item.filename,
                file_path: item.file_path,
                mime: item.mime,
                size_bytes: item.size_bytes,
                uploaded_by: item.uploaded_by,
                effective_at: item.effective_at,
                expires_at: item.expires_at,
                visibility: item.visibility,
                created_at: now.clone(),
                updated_at: now,
            },
            "id",
        )
        .await
        .ok()
}

pub async fn delete_document(id: i64) -> u64 {
    db::table("employee_documents")
        .filter(col("id").eq(id))
        .delete()
        .await
        .unwrap_or(0)
}

// ---------- Reimbursement ----------

row!(ReimbursementRow {
    id: i64,
    user_id: i64,
    employee_name: Option<String>,
    title: String,
    category: String,
    amount: i64,
    expense_date: String,
    description: String,
    attachment_name: Option<String>,
    attachment_path: Option<String>,
    attachment_mime: Option<String>,
    attachment_size: Option<i64>,
    status: String,
    reviewed_by: Option<i64>,
    reviewer_name: Option<String>,
    reviewer_position: Option<String>,
    reviewed_at: Option<String>,
    review_note: Option<String>,
    paid_at: Option<String>,
    paid_by: Option<i64>,
    payer_name: Option<String>,
    payer_position: Option<String>,
    payment_note: Option<String>,
    payment_method: String,
    payment_proof_name: Option<String>,
    payment_proof_path: Option<String>,
    payment_proof_mime: Option<String>,
    payment_proof_size: Option<i64>,
    created_at: Option<String>,
    updated_at: Option<String>,
});

fn reimbursement_query() -> db::Builder {
    db::table("reimbursements as r")
        .select([
            "r.id as id",
            "r.user_id as user_id",
            "u.name as employee_name",
            "r.title as title",
            "r.category as category",
            "r.amount as amount",
            "r.expense_date as expense_date",
            "r.description as description",
            "r.attachment_name as attachment_name",
            "r.attachment_path as attachment_path",
            "r.attachment_mime as attachment_mime",
            "r.attachment_size as attachment_size",
            "r.status as status",
            "r.reviewed_by as reviewed_by",
            "rv.name as reviewer_name",
            "rv.position as reviewer_position",
            "r.reviewed_at as reviewed_at",
            "r.review_note as review_note",
            "r.paid_at as paid_at",
            "r.paid_by as paid_by",
            "p.name as payer_name",
            "p.position as payer_position",
            "r.payment_note as payment_note",
            "r.payment_method as payment_method",
            "r.payment_proof_name as payment_proof_name",
            "r.payment_proof_path as payment_proof_path",
            "r.payment_proof_mime as payment_proof_mime",
            "r.payment_proof_size as payment_proof_size",
            "r.created_at as created_at",
            "r.updated_at as updated_at",
        ])
        .join("users as u", col("u.id").eq(col("r.user_id")))
        .left_join("users as rv", col("rv.id").eq(col("r.reviewed_by")))
        .left_join("users as p", col("p.id").eq(col("r.paid_by")))
}

fn reimbursement_json_from(row: ReimbursementRow) -> Value {
    let mut item = with_decision(row.into_json());
    item["has_evidence"] = json!(
        item["attachment_path"]
            .as_str()
            .is_some_and(|v| !v.is_empty())
    );
    item["owner_id"] = item["user_id"].clone();
    item["owner_name"] = item["employee_name"].clone();
    item["category_label"] = json!(category_label(
        "reimbursements",
        item["category"].as_str().unwrap_or("umum")
    ));
    if item["status"].as_str() == Some("paid") {
        if let Some(name) = item["payer_name"].as_str() {
            item["paid_by_label"] = json!(decision_label(
                "paid",
                name,
                item["payer_position"].as_str().unwrap_or_default(),
            ));
        }
    }
    present(item)
}

pub async fn reimbursement_json(id: i64) -> Value {
    reimbursement_query()
        .filter(col("r.id").eq(id))
        .first::<ReimbursementRow>()
        .await
        .ok()
        .flatten()
        .map(reimbursement_json_from)
        .unwrap_or_else(|| json!(null))
}

pub async fn reimbursements_mine(user_id: i64) -> Vec<Value> {
    let mut items = reimbursements_mine_unenriched(user_id).await;
    enrich_person_labels(&mut items).await;
    items
}

async fn reimbursements_mine_unenriched(user_id: i64) -> Vec<Value> {
    reimbursement_query()
        .filter(col("r.user_id").eq(user_id))
        .order_by(col("r.id").desc())
        .limit(100)
        .get::<ReimbursementRow>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(reimbursement_json_from)
        .collect()
}

/// Daftar untuk approver: pending + disetujui belum dibayar
/// (admin/HR semua; atasan bawahan langsung).
pub async fn reimbursements_for_approver(actor_id: i64, approve_any: bool) -> Vec<Value> {
    let mut items = reimbursements_for_approver_unenriched(actor_id, approve_any).await;
    enrich_person_labels(&mut items).await;
    items
}

async fn reimbursements_for_approver_unenriched(actor_id: i64, approve_any: bool) -> Vec<Value> {
    let mut query = reimbursement_query()
        .filter(col("r.status").is_in(["pending", "disetujui"]))
        .order_by(col("r.id").desc())
        .limit(100);
    if !approve_any {
        let subordinates = db::table("users")
            .select(["id"])
            .filter(col("supervisor_id").eq(actor_id));
        query = query.filter(col("r.user_id").is_in(subordinates));
    }
    query
        .get::<ReimbursementRow>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(reimbursement_json_from)
        .collect()
}

pub struct NewReimbursement<'a> {
    pub user_id: i64,
    pub title: &'a str,
    pub category: &'a str,
    pub amount: i64,
    pub expense_date: &'a str,
    pub description: &'a str,
    pub attachment_name: Option<&'a str>,
    pub attachment_path: Option<&'a str>,
    pub attachment_mime: Option<&'a str>,
}

pub async fn insert_reimbursement(item: &NewReimbursement<'_>) -> Option<i64> {
    let now = now_string();
    db::table("reimbursements")
        .insert_get_id(
            values! {
                user_id: item.user_id,
                title: item.title,
                category: item.category,
                amount: item.amount,
                expense_date: item.expense_date,
                description: item.description,
                attachment_name: item.attachment_name,
                attachment_path: item.attachment_path,
                attachment_mime: item.attachment_mime,
                status: "pending",
                created_at: now.clone(),
                updated_at: now,
            },
            "id",
        )
        .await
        .ok()
}

pub async fn decide_reimbursement(id: i64, status: &str, reviewer_id: i64, note: &str) -> u64 {
    let now = now_string();
    db::table("reimbursements")
        .filter(col("id").eq(id) & col("status").eq("pending"))
        .update(values! {
            status: status,
            reviewed_by: reviewer_id,
            reviewed_at: now.clone(),
            review_note: note,
            updated_at: now,
        })
        .await
        .unwrap_or(0)
}

pub async fn pay_reimbursement(id: i64, payer_id: i64, note: &str) -> u64 {
    let now = now_string();
    db::table("reimbursements")
        .filter(col("id").eq(id) & col("status").eq("disetujui"))
        .update(values! {
            status: "paid",
            paid_at: now.clone(),
            paid_by: payer_id,
            payment_note: note,
            updated_at: now,
        })
        .await
        .unwrap_or(0)
}

// ---------- Aset & peminjaman ----------

row!(AssetRow {
    id: i64,
    code: String,
    name: String,
    category: String,
    serial_number: String,
    condition: String,
    status: String,
    location: String,
    notes: String,
    attachment_name: Option<String>,
    attachment_path: Option<String>,
    attachment_mime: Option<String>,
    attachment_size: Option<i64>,
    borrower_id: Option<i64>,
    borrower_name: Option<String>,
    loan_id: Option<i64>,
    borrowed_at: Option<String>,
    due_at: Option<String>,
    handover_name: Option<String>,
    handover_path: Option<String>,
    handover_mime: Option<String>,
    handover_size: Option<i64>,
    return_attachment_name: Option<String>,
    return_attachment_path: Option<String>,
    return_attachment_mime: Option<String>,
    return_attachment_size: Option<i64>,
    created_by: Option<i64>,
    created_at: Option<String>,
    updated_at: Option<String>,
});

/// Query aset + peminjam aktif (satu loan borrowed per aset
/// dijamin indeks unik parsial v0.2.1) agar daftar aset
/// menampilkan nama peminjam, bukan hanya status borrowed.
fn asset_query() -> db::Builder {
    db::table("assets as a")
        .select([
            "a.id as id",
            "a.code as code",
            "a.name as name",
            "a.category as category",
            "a.serial_number as serial_number",
            "a.condition as condition",
            "a.status as status",
            "a.location as location",
            "a.notes as notes",
            "a.attachment_name as attachment_name",
            "a.attachment_path as attachment_path",
            "a.attachment_mime as attachment_mime",
            "a.attachment_size as attachment_size",
            "l.user_id as borrower_id",
            "u.name as borrower_name",
            "l.id as loan_id",
            "l.borrowed_at as borrowed_at",
            "l.due_at as due_at",
            "l.attachment_name as handover_name",
            "l.attachment_path as handover_path",
            "l.attachment_mime as handover_mime",
            "l.attachment_size as handover_size",
            "l.return_attachment_name as return_attachment_name",
            "l.return_attachment_path as return_attachment_path",
            "l.return_attachment_mime as return_attachment_mime",
            "l.return_attachment_size as return_attachment_size",
            "a.created_by as created_by",
            "a.created_at as created_at",
            "a.updated_at as updated_at",
        ])
        .left_join(
            "asset_loans as l",
            col("l.asset_id").eq(col("a.id")) & col("l.status").eq("borrowed"),
        )
        .left_join("users as u", col("u.id").eq(col("l.user_id")))
}

fn asset_json_from(row: AssetRow) -> Value {
    let mut item = row.into_json();
    item["active_loan_id"] = item["loan_id"].clone();
    item["title"] = item["name"].clone();
    item["category_label"] = json!(category_label(
        "assets",
        item["category"].as_str().unwrap_or("umum")
    ));
    present(item)
}

pub async fn assets_list() -> Vec<Value> {
    let mut items = assets_list_unenriched().await;
    enrich_person_labels(&mut items).await;
    items
}

async fn assets_list_unenriched() -> Vec<Value> {
    asset_query()
        .order_by(col("a.name").asc())
        .limit(500)
        .get::<AssetRow>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(asset_json_from)
        .collect()
}

pub async fn asset_json(id: i64) -> Value {
    asset_query()
        .filter(col("a.id").eq(id))
        .first::<AssetRow>()
        .await
        .ok()
        .flatten()
        .map(asset_json_from)
        .unwrap_or_else(|| json!(null))
}

pub struct NewAsset<'a> {
    pub code: &'a str,
    pub name: &'a str,
    pub category: &'a str,
    pub serial_number: &'a str,
    pub condition: &'a str,
    pub status: &'a str,
    pub notes: &'a str,
    pub created_by: i64,
}

pub async fn insert_asset(item: &NewAsset<'_>) -> Option<i64> {
    let now = now_string();
    db::table("assets")
        .insert_get_id(
            values! {
                code: item.code,
                name: item.name,
                category: item.category,
                serial_number: item.serial_number,
                condition: item.condition,
                status: item.status,
                notes: item.notes,
                created_by: item.created_by,
                created_at: now.clone(),
                updated_at: now,
            },
            "id",
        )
        .await
        .ok()
}

pub async fn update_asset_status(id: i64, status: &str, condition: &str) -> u64 {
    db::table("assets")
        .filter(col("id").eq(id))
        .update(values! {
            status: status,
            condition: condition,
            updated_at: now_string(),
        })
        .await
        .unwrap_or(0)
}

row!(AssetLoanRow {
    id: i64,
    asset_id: i64,
    asset_name: Option<String>,
    asset_code: Option<String>,
    user_id: i64,
    employee_name: Option<String>,
    borrowed_at: Option<String>,
    due_at: Option<String>,
    returned_at: Option<String>,
    condition_out: String,
    condition_in: Option<String>,
    notes: String,
    status: String,
    attachment_name: Option<String>,
    attachment_path: Option<String>,
    attachment_mime: Option<String>,
    attachment_size: Option<i64>,
    return_attachment_name: Option<String>,
    return_attachment_path: Option<String>,
    return_attachment_mime: Option<String>,
    return_attachment_size: Option<i64>,
    approved_by: Option<i64>,
    created_at: Option<String>,
    updated_at: Option<String>,
});

fn asset_loan_query() -> db::Builder {
    db::table("asset_loans as l")
        .select([
            "l.id as id",
            "l.asset_id as asset_id",
            "a.name as asset_name",
            "a.code as asset_code",
            "l.user_id as user_id",
            "u.name as employee_name",
            "l.borrowed_at as borrowed_at",
            "l.due_at as due_at",
            "l.returned_at as returned_at",
            "l.condition_out as condition_out",
            "l.condition_in as condition_in",
            "l.notes as notes",
            "l.status as status",
            "l.attachment_name as attachment_name",
            "l.attachment_path as attachment_path",
            "l.attachment_mime as attachment_mime",
            "l.attachment_size as attachment_size",
            "l.return_attachment_name as return_attachment_name",
            "l.return_attachment_path as return_attachment_path",
            "l.return_attachment_mime as return_attachment_mime",
            "l.return_attachment_size as return_attachment_size",
            "l.approved_by as approved_by",
            "l.created_at as created_at",
            "l.updated_at as updated_at",
        ])
        .join("assets as a", col("a.id").eq(col("l.asset_id")))
        .join("users as u", col("u.id").eq(col("l.user_id")))
}

fn asset_loan_json_from(row: AssetLoanRow, today: &str) -> Value {
    let mut item = row.into_json();
    let overdue = item["status"].as_str() == Some("borrowed")
        && item["due_at"].as_str().is_some_and(|due| due < today);
    item["overdue"] = json!(overdue);
    item["borrower_id"] = item["user_id"].clone();
    item["borrower_name"] = item["employee_name"].clone();
    item["loan_id"] = item["id"].clone();
    item["active_loan_id"] = if item["status"].as_str() == Some("borrowed") {
        item["id"].clone()
    } else {
        Value::Null
    };
    item["title"] = item["asset_name"].clone();
    item["return_date"] = item["returned_at"].clone();
    item["handover_name"] = item["attachment_name"].clone();
    item["handover_path"] = item["attachment_path"].clone();
    item["handover_mime"] = item["attachment_mime"].clone();
    item["handover_size"] = item["attachment_size"].clone();
    // Kondisi terkini: saat kembali bila sudah, selain itu
    // kondisi saat dipinjamkan.
    item["condition"] = if item["condition_in"].is_null() {
        item["condition_out"].clone()
    } else {
        item["condition_in"].clone()
    };
    let mut item = present(item);
    if overdue {
        item["status_label"] = json!("Terlambat dikembalikan");
    }
    item
}

pub async fn asset_loan_json(id: i64, today: &str) -> Value {
    asset_loan_query()
        .filter(col("l.id").eq(id))
        .first::<AssetLoanRow>()
        .await
        .ok()
        .flatten()
        .map(|r| asset_loan_json_from(r, today))
        .unwrap_or_else(|| json!(null))
}

pub async fn asset_loans_for(user_id: Option<i64>, today: &str) -> Vec<Value> {
    let mut items = asset_loans_for_unenriched(user_id, today).await;
    enrich_person_labels(&mut items).await;
    items
}

async fn asset_loans_for_unenriched(user_id: Option<i64>, today: &str) -> Vec<Value> {
    let mut query = asset_loan_query().order_by(col("l.id").desc()).limit(200);
    if let Some(user_id) = user_id {
        query = query.filter(col("l.user_id").eq(user_id));
    }
    query
        .get::<AssetLoanRow>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|r| asset_loan_json_from(r, today))
        .collect()
}

/// Daftar peminjaman lingkup aktor: owner/HR semua, atasan
/// bawahan langsung + anggota divisi yang dipimpin (+ divisi
/// sendiri untuk manager), karyawan hanya peminjaman sendiri.
pub async fn asset_loans_scoped(
    actor_id: i64,
    division_id: Option<i64>,
    admin_like: bool,
    can_approve: bool,
    is_manager: bool,
    today: &str,
) -> Vec<Value> {
    let mut items = asset_loans_scoped_unenriched(
        actor_id, division_id, admin_like, can_approve, is_manager, today,
    )
    .await;
    enrich_person_labels(&mut items).await;
    items
}

async fn asset_loans_scoped_unenriched(
    actor_id: i64,
    division_id: Option<i64>,
    admin_like: bool,
    can_approve: bool,
    is_manager: bool,
    today: &str,
) -> Vec<Value> {
    let mut query = asset_loan_query().order_by(col("l.id").desc()).limit(200);
    if !admin_like {
        let mut condition = col("l.user_id").eq(actor_id);
        if can_approve {
            condition = condition
                | col("l.user_id").is_in(subordinates_of(actor_id))
                | col("l.user_id").is_in(division_members_of(actor_id));
            if is_manager {
                if let Some(division_id) = division_id {
                    condition =
                        condition | col("l.user_id").is_in(same_division_members_of(division_id));
                }
            }
        }
        query = query.filter(condition);
    }
    query
        .get::<AssetLoanRow>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|row| asset_loan_json_from(row, today))
        .collect()
}

pub async fn active_loan_for_asset(asset_id: i64) -> bool {
    db::table("asset_loans")
        .filter(col("asset_id").eq(asset_id) & col("status").eq("borrowed"))
        .exists()
        .await
        .unwrap_or(false)
}

/// Pinjam aset atomik: klaim status aset available->borrowed,
/// insert loan, satu transaksi. Indeks unik parsial satu loan
/// aktif per aset (migrasi v0.2.1) adalah pengaman terakhir;
/// dua request bersamaan tidak bisa sama-sama berhasil.
pub enum AssetBorrow {
    Created(i64),
    Unavailable,
    Failed,
}

pub async fn borrow_asset_atomic(
    asset_id: i64,
    user_id: i64,
    borrowed_at: Option<&str>,
    due_at: Option<&str>,
    condition_out: &str,
    notes: &str,
    approved_by: i64,
) -> AssetBorrow {
    let (borrowed, due, condition, notes) = (
        borrowed_at.map(str::to_string),
        due_at.map(str::to_string),
        condition_out.to_string(),
        notes.to_string(),
    );
    let result = db::transaction(async move |_tx| {
        let now = now_string();
        let claimed = db::table("assets")
            .filter(col("id").eq(asset_id) & col("status").eq("available"))
            .update(values! {
                status: "borrowed",
                condition: condition.as_str(),
                updated_at: now.clone(),
            })
            .await
            .unwrap_or(0);
        if claimed != 1 {
            return Ok(AssetBorrow::Unavailable);
        }
        match db::table("asset_loans")
            .insert_get_id(
                values! {
                    asset_id: asset_id,
                    user_id: user_id,
                    borrowed_at: borrowed.as_deref().unwrap_or(now.as_str()),
                    due_at: due.as_deref(),
                    condition_out: condition.as_str(),
                    notes: notes.as_str(),
                    status: "borrowed",
                    approved_by: approved_by,
                    created_at: now.clone(),
                    updated_at: now,
                },
                "id",
            )
            .await
        {
            Ok(id) => Ok(AssetBorrow::Created(id)),
            Err(error) => Err(error),
        }
    })
    .await;
    result.unwrap_or(AssetBorrow::Failed)
}

/// Kembalikan aset atomik: transisi loan borrowed->returned dan
/// status aset borrowed->available satu transaksi.
pub async fn return_asset_loan_atomic(
    id: i64,
    condition_in: &str,
    returned_at: Option<&str>,
) -> u64 {
    let condition = condition_in.to_string();
    let returned = returned_at.map(str::to_string);
    let result = db::transaction(async move |_tx| {
        #[derive(db::FromRow)]
        struct Row {
            asset_id: i64,
        }
        let Some(loan) = db::table("asset_loans")
            .select(["asset_id"])
            .filter(col("id").eq(id) & col("status").eq("borrowed"))
            .first::<Row>()
            .await
            .ok()
            .flatten()
        else {
            return Ok(0u64);
        };
        let now = now_string();
        let updated = db::table("asset_loans")
            .filter(col("id").eq(id) & col("status").eq("borrowed"))
            .update(values! {
                status: "returned",
                returned_at: returned.as_deref().unwrap_or(now.as_str()),
                condition_in: condition.as_str(),
                updated_at: now.clone(),
            })
            .await
            .unwrap_or(0);
        if updated == 1 {
            db::table("assets")
                .filter(col("id").eq(loan.asset_id))
                .update(values! {
                    status: "available",
                    condition: condition.as_str(),
                    updated_at: now,
                })
                .await?;
        }
        Ok(updated)
    })
    .await;
    result.unwrap_or(0)
}

// ---------- Survei ----------

row!(SurveyRow {
    id: i64,
    title: String,
    description: String,
    questions_json: String,
    anonymous: i64,
    status: String,
    starts_at: Option<String>,
    ends_at: Option<String>,
    attachment_name: Option<String>,
    attachment_path: Option<String>,
    attachment_mime: Option<String>,
    attachment_size: Option<i64>,
    created_by: Option<i64>,
    response_count: Option<i64>,
    created_at: Option<String>,
    updated_at: Option<String>,
});

fn survey_query() -> db::Builder {
    let responses = db::table("survey_responses")
        .select(("survey_id", col("*").count().alias("cnt")))
        .group_by(["survey_id"]);
    db::table("surveys as s")
        .select([
            "s.id as id",
            "s.title as title",
            "s.description as description",
            "s.questions_json as questions_json",
            "s.anonymous as anonymous",
            "s.status as status",
            "s.starts_at as starts_at",
            "s.ends_at as ends_at",
            "s.attachment_name as attachment_name",
            "s.attachment_path as attachment_path",
            "s.attachment_mime as attachment_mime",
            "s.attachment_size as attachment_size",
            "s.created_by as created_by",
            "rc.cnt as response_count",
            "s.created_at as created_at",
            "s.updated_at as updated_at",
        ])
        .left_join(
            db::sub(responses, "rc"),
            col("rc.survey_id").eq(col("s.id")),
        )
}

fn survey_json_from(row: SurveyRow) -> Value {
    let mut item = row.into_json();
    parse_json_into(&mut item, "questions_json", "questions");
    item["anonymous"] = json!(item["anonymous"].as_i64() == Some(1));
    item["is_anonymous"] = item["anonymous"].clone();
    item["start_at"] = item["starts_at"].clone();
    item["end_at"] = item["ends_at"].clone();
    item["response_count"] = json!(item["response_count"].as_i64().unwrap_or(0));
    present(item)
}

pub async fn surveys_list(viewer_id: i64, admin: bool, manager: bool) -> Vec<Value> {
    let mut items = surveys_list_unenriched(viewer_id, admin, manager).await;
    enrich_person_labels(&mut items).await;
    items
}

async fn surveys_list_unenriched(viewer_id: i64, admin: bool, manager: bool) -> Vec<Value> {
    let mut query = survey_query().order_by(col("s.id").desc()).limit(100);
    if !admin {
        // Karyawan: survei aktif saja. Manager: aktif + survei
        // buatannya sendiri (draft/closed untuk dikelola).
        let active = col("s.status").eq("active");
        query = if manager {
            query.filter(active | col("s.created_by").eq(viewer_id))
        } else {
            query.filter(active)
        };
    }
    query
        .get::<SurveyRow>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(survey_json_from)
        .collect()
}

pub async fn survey_json(id: i64) -> Value {
    survey_query()
        .filter(col("s.id").eq(id))
        .first::<SurveyRow>()
        .await
        .ok()
        .flatten()
        .map(survey_json_from)
        .unwrap_or_else(|| json!(null))
}

pub struct NewSurvey<'a> {
    pub title: &'a str,
    pub description: &'a str,
    pub questions_json: String,
    pub anonymous: bool,
    pub status: &'a str,
    pub starts_at: Option<&'a str>,
    pub ends_at: Option<&'a str>,
    pub created_by: i64,
}

pub async fn insert_survey(item: &NewSurvey<'_>) -> Option<i64> {
    let now = now_string();
    db::table("surveys")
        .insert_get_id(
            values! {
                title: item.title,
                description: item.description,
                questions_json: item.questions_json.clone(),
                anonymous: if item.anonymous { 1i64 } else { 0 },
                status: item.status,
                starts_at: item.starts_at,
                ends_at: item.ends_at,
                created_by: item.created_by,
                created_at: now.clone(),
                updated_at: now,
            },
            "id",
        )
        .await
        .ok()
}

pub async fn update_survey_status(id: i64, status: &str) -> u64 {
    db::table("surveys")
        .filter(col("id").eq(id))
        .update(values! { status: status, updated_at: now_string() })
        .await
        .unwrap_or(0)
}

/// Hash dedup respons survei: HMAC atas (survey, user) dengan
/// kunci aplikasi; tidak mengungkap identitas, tetapi indeks unik
/// (survey_id, dedup_hash) menegakkan satu orang satu respons
/// termasuk survei anonim yang user_id-nya NULL.
pub fn survey_dedup_hash(survey_id: i64, user_id: i64) -> String {
    let key = std::env::var("APP_KEY").unwrap_or_default();
    crate::services::auth::hmac_sha256_hex(
        key.as_bytes(),
        format!("survey-response:{survey_id}:{user_id}").as_bytes(),
    )
}

pub async fn survey_has_responded(survey_id: i64, user_id: i64) -> bool {
    db::table("survey_responses")
        .filter(
            col("survey_id").eq(survey_id)
                & (col("user_id").eq(user_id)
                    | col("dedup_hash").eq(survey_dedup_hash(survey_id, user_id))),
        )
        .exists()
        .await
        .unwrap_or(false)
}

pub async fn insert_survey_response(
    survey_id: i64,
    user_id: Option<i64>,
    answers_json: String,
    anonymous: bool,
    dedup_user_id: i64,
) -> Option<i64> {
    let now = now_string();
    db::table("survey_responses")
        .insert_get_id(
            values! {
                survey_id: survey_id,
                user_id: user_id,
                dedup_hash: survey_dedup_hash(survey_id, dedup_user_id),
                answers_json: answers_json,
                anonymous: if anonymous { 1i64 } else { 0 },
                created_at: now.clone(),
                updated_at: now,
            },
            "id",
        )
        .await
        .ok()
}

row!(SurveyResponseRow {
    id: i64,
    survey_id: i64,
    user_id: Option<i64>,
    employee_name: Option<String>,
    answers_json: String,
    anonymous: i64,
    attachment_name: Option<String>,
    attachment_path: Option<String>,
    attachment_mime: Option<String>,
    attachment_size: Option<i64>,
    created_at: Option<String>,
});

pub async fn survey_responses(survey_id: i64) -> Vec<Value> {
    let mut items = survey_responses_unenriched(survey_id).await;
    enrich_person_labels(&mut items).await;
    items
}

async fn survey_responses_unenriched(survey_id: i64) -> Vec<Value> {
    db::table("survey_responses as r")
        .select([
            "r.id as id",
            "r.survey_id as survey_id",
            "r.user_id as user_id",
            "u.name as employee_name",
            "r.answers_json as answers_json",
            "r.anonymous as anonymous",
            "r.attachment_name as attachment_name",
            "r.attachment_path as attachment_path",
            "r.attachment_mime as attachment_mime",
            "r.attachment_size as attachment_size",
            "r.created_at as created_at",
        ])
        .left_join("users as u", col("u.id").eq(col("r.user_id")))
        .filter(col("r.survey_id").eq(survey_id))
        .order_by(col("r.id").asc())
        .limit(1000)
        .get::<SurveyResponseRow>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|row| {
            let mut item = row.into_json();
            parse_json_into(&mut item, "answers_json", "answers");
            item["anonymous"] = json!(item["anonymous"].as_i64() == Some(1));
            item["is_anonymous"] = item["anonymous"].clone();
            if item["anonymous"].as_bool() == Some(true) {
                // Anonim sungguhan: identitas tidak ikut keluar
                // walau baris lama sempat menyimpannya. Lampiran
                // tetap tampil lewat URL bertanda tangan tanpa
                // metadata pemilik unggahan.
                item["user_id"] = Value::Null;
                item["employee_name"] = Value::Null;
            }
            present(item)
        })
        .collect()
}

// ---------- Slip gaji ----------

row!(PayslipRow {
    id: i64,
    user_id: i64,
    employee_name: Option<String>,
    employee_number: Option<String>,
    position: Option<String>,
    period: String,
    components_json: String,
    gross_amount: i64,
    deduction_amount: i64,
    net_amount: i64,
    status: String,
    pay_date: Option<String>,
    attachment_name: Option<String>,
    attachment_path: Option<String>,
    attachment_mime: Option<String>,
    attachment_size: Option<i64>,
    created_by: Option<i64>,
    published_at: Option<String>,
    created_at: Option<String>,
    updated_at: Option<String>,
});

fn payslip_query() -> db::Builder {
    db::table("payslips as p")
        .select([
            "p.id as id",
            "p.user_id as user_id",
            "u.name as employee_name",
            "u.employee_number as employee_number",
            "u.position as position",
            "p.period as period",
            "p.components_json as components_json",
            "p.gross_amount as gross_amount",
            "p.deduction_amount as deduction_amount",
            "p.net_amount as net_amount",
            "p.status as status",
            "p.pay_date as pay_date",
            "p.attachment_name as attachment_name",
            "p.attachment_path as attachment_path",
            "p.attachment_mime as attachment_mime",
            "p.attachment_size as attachment_size",
            "p.created_by as created_by",
            "p.published_at as published_at",
            "p.created_at as created_at",
            "p.updated_at as updated_at",
        ])
        .join("users as u", col("u.id").eq(col("p.user_id")))
}

fn payslip_json_from(row: PayslipRow) -> Value {
    let mut item = row.into_json();
    parse_json_into(&mut item, "components_json", "components");
    item["owner_id"] = item["user_id"].clone();
    item["owner_name"] = item["employee_name"].clone();
    present(item)
}

/// Bentuk terkunci untuk pemilik/non-admin: metadata saja, tanpa
/// komponen/nominal/berkas. Nominal hanya keluar lewat unlock
/// wajah+PIN (atau panel owner/HR).
pub fn payslip_locked_json(mut item: Value) -> Value {
    if let Some(obj) = item.as_object_mut() {
        for key in [
            "components",
            "components_json",
            "gross_amount",
            "deduction_amount",
            "net_amount",
            "file_path",
            // Lampiran slip hanya untuk HR/pemilik sesudah
            // unlock wajah+PIN, tidak di daftar terkunci.
            "attachment_url",
            "attachment_name",
            "attachment_mime",
            "attachment_size",
            "evidence_url",
            "has_attachment",
        ] {
            obj.remove(key);
        }
    }
    item["locked"] = json!(true);
    item
}

pub async fn payslip_json(id: i64) -> Value {
    payslip_query()
        .filter(col("p.id").eq(id))
        .first::<PayslipRow>()
        .await
        .ok()
        .flatten()
        .map(payslip_json_from)
        .unwrap_or_else(|| json!(null))
}

/// Slip milik karyawan: hanya yang sudah published/paid.
pub async fn payslips_mine(user_id: i64) -> Vec<Value> {
    let mut items = payslips_mine_unenriched(user_id).await;
    enrich_person_labels(&mut items).await;
    items
}

async fn payslips_mine_unenriched(user_id: i64) -> Vec<Value> {
    payslip_query()
        .filter(col("p.user_id").eq(user_id) & col("p.status").is_in(["published", "paid"]))
        .order_by(col("p.period").desc())
        .limit(60)
        .get::<PayslipRow>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(payslip_json_from)
        .collect()
}

pub async fn payslips_admin(period: Option<&str>) -> Vec<Value> {
    let mut items = payslips_admin_unenriched(period).await;
    enrich_person_labels(&mut items).await;
    items
}

async fn payslips_admin_unenriched(period: Option<&str>) -> Vec<Value> {
    let mut query = payslip_query()
        .order_by(col("p.period").desc())
        .order_by(col("u.name").asc())
        .limit(500);
    if let Some(period) = period {
        query = query.filter(col("p.period").eq(period));
    }
    query
        .get::<PayslipRow>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(payslip_json_from)
        .collect()
}

pub struct PayslipInput<'a> {
    pub user_id: i64,
    pub period: &'a str,
    pub components_json: String,
    pub gross_amount: i64,
    pub deduction_amount: i64,
    pub net_amount: i64,
    pub status: &'a str,
    pub pay_date: Option<&'a str>,
    pub created_by: i64,
}

/// Upsert per (user_id, period): menerbitkan ulang periode yang
/// sama memperbarui slip, bukan menggandakannya. Error database
/// DIPROPAGASI (None) — tidak lagi ditelan menjadi sukses palsu
/// dengan mengembalikan baris lama.
pub async fn upsert_payslip(item: &PayslipInput<'_>) -> Option<i64> {
    let now = now_string();
    let published_at = if item.status == "draft" {
        None
    } else {
        Some(now.clone())
    };
    db::table("payslips")
        .upsert(
            values! {
                user_id: item.user_id,
                period: item.period,
                components_json: item.components_json.clone(),
                gross_amount: item.gross_amount,
                deduction_amount: item.deduction_amount,
                net_amount: item.net_amount,
                status: item.status,
                pay_date: item.pay_date,
                created_by: item.created_by,
                published_at: published_at.clone(),
                created_at: now.clone(),
                updated_at: now.clone(),
            },
            ["user_id", "period"],
            values! {
                components_json: db::excluded("components_json"),
                gross_amount: db::excluded("gross_amount"),
                deduction_amount: db::excluded("deduction_amount"),
                net_amount: db::excluded("net_amount"),
                status: db::excluded("status"),
                pay_date: db::excluded("pay_date"),
                created_by: db::excluded("created_by"),
                published_at: published_at,
                updated_at: now,
            },
        )
        .await
        .ok()?;
    #[derive(db::FromRow)]
    struct Row {
        id: i64,
    }
    db::table("payslips")
        .select(["id"])
        .filter(col("user_id").eq(item.user_id) & col("period").eq(item.period))
        .first::<Row>()
        .await
        .ok()
        .flatten()
        .map(|r| r.id)
}

/// Edit slip BENAR-BENAR menurut id (panel admin): pemilik dan
/// periode tidak bisa diganti diam-diam lewat edit; tabrakan
/// (user, period) dengan slip lain gagal jujur. Mengembalikan
/// jumlah baris berubah (0 = tidak ada / konflik).
pub async fn update_payslip_by_id(id: i64, item: &PayslipInput<'_>) -> Result<u64, ()> {
    #[derive(db::FromRow)]
    struct Row {
        user_id: i64,
        period: String,
    }
    let existing = db::table("payslips")
        .select(["user_id", "period"])
        .filter(col("id").eq(id))
        .first::<Row>()
        .await
        .map_err(|_| ())?
        .ok_or(())?;
    if existing.user_id != item.user_id || existing.period != item.period {
        // Edit tidak boleh memindahkan slip ke karyawan/periode
        // lain; itu pembuatan slip baru, bukan edit.
        return Err(());
    }
    let now = now_string();
    let published_at = if item.status == "draft" {
        None
    } else {
        Some(now.clone())
    };
    db::table("payslips")
        .filter(col("id").eq(id))
        .update(values! {
            components_json: item.components_json.clone(),
            gross_amount: item.gross_amount,
            deduction_amount: item.deduction_amount,
            net_amount: item.net_amount,
            status: item.status,
            pay_date: item.pay_date,
            published_at: published_at,
            updated_at: now,
        })
        .await
        .map_err(|_| ())
}

// ---------- Absen lembur terpisah ----------

row!(OvertimeSessionRow {
    id: i64,
    user_id: i64,
    employee_name: Option<String>,
    date: String,
    started_at: Option<String>,
    finished_at: Option<String>,
    start_lat: Option<f64>,
    start_lng: Option<f64>,
    finish_lat: Option<f64>,
    finish_lng: Option<f64>,
    start_selfie_hash: Option<String>,
    finish_selfie_hash: Option<String>,
    reason: String,
    planned_date: Option<String>,
    planned_start_time: Option<String>,
    planned_end_time: Option<String>,
    location_note: String,
    status: String,
    minutes: i64,
    amount: i64,
    attachment_name: Option<String>,
    attachment_path: Option<String>,
    attachment_mime: Option<String>,
    attachment_size: Option<i64>,
    overtime_id: Option<i64>,
    reviewed_by: Option<i64>,
    reviewer_name: Option<String>,
    reviewer_position: Option<String>,
    reviewed_at: Option<String>,
    review_note: Option<String>,
    created_at: Option<String>,
    updated_at: Option<String>,
});

fn overtime_session_query() -> db::Builder {
    db::table("overtime_sessions as s")
        .select([
            "s.id as id",
            "s.user_id as user_id",
            "u.name as employee_name",
            "s.date as date",
            "s.started_at as started_at",
            "s.finished_at as finished_at",
            "s.start_lat as start_lat",
            "s.start_lng as start_lng",
            "s.finish_lat as finish_lat",
            "s.finish_lng as finish_lng",
            "s.start_selfie_hash as start_selfie_hash",
            "s.finish_selfie_hash as finish_selfie_hash",
            "s.reason as reason",
            "s.planned_date as planned_date",
            "s.planned_start_time as planned_start_time",
            "s.planned_end_time as planned_end_time",
            "s.location_note as location_note",
            "s.status as status",
            "s.minutes as minutes",
            "s.amount as amount",
            "s.attachment_name as attachment_name",
            "s.attachment_path as attachment_path",
            "s.attachment_mime as attachment_mime",
            "s.attachment_size as attachment_size",
            "s.overtime_id as overtime_id",
            "s.reviewed_by as reviewed_by",
            "r.name as reviewer_name",
            "r.position as reviewer_position",
            "s.reviewed_at as reviewed_at",
            "s.review_note as review_note",
            "s.created_at as created_at",
            "s.updated_at as updated_at",
        ])
        .join("users as u", col("u.id").eq(col("s.user_id")))
        .left_join("users as r", col("r.id").eq(col("s.reviewed_by")))
}

fn overtime_session_json_from(row: OvertimeSessionRow) -> Value {
    let mut item = with_decision(row.into_json());
    item["owner_id"] = item["user_id"].clone();
    item["owner_name"] = item["employee_name"].clone();
    item["start_time"] = json!(
        item["started_at"]
            .as_str()
            .and_then(|v| v.get(11..16))
            .map(str::to_string)
    );
    item["end_time"] = json!(
        item["finished_at"]
            .as_str()
            .and_then(|v| v.get(11..16))
            .map(str::to_string)
    );
    present(item)
}

pub async fn overtime_session_json(id: i64) -> Value {
    overtime_session_query()
        .filter(col("s.id").eq(id))
        .first::<OvertimeSessionRow>()
        .await
        .ok()
        .flatten()
        .map(overtime_session_json_from)
        .unwrap_or_else(|| json!(null))
}

pub async fn overtime_sessions_mine(user_id: i64) -> Vec<Value> {
    let mut items = overtime_sessions_mine_unenriched(user_id).await;
    enrich_person_labels(&mut items).await;
    items
}

async fn overtime_sessions_mine_unenriched(user_id: i64) -> Vec<Value> {
    overtime_session_query()
        .filter(col("s.user_id").eq(user_id))
        .order_by(col("s.id").desc())
        .limit(100)
        .get::<OvertimeSessionRow>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(overtime_session_json_from)
        .collect()
}

pub async fn overtime_sessions_pending(actor_id: i64, approve_any: bool) -> Vec<Value> {
    let mut items = overtime_sessions_pending_unenriched(actor_id, approve_any).await;
    enrich_person_labels(&mut items).await;
    items
}

async fn overtime_sessions_pending_unenriched(actor_id: i64, approve_any: bool) -> Vec<Value> {
    let mut query = overtime_session_query()
        .filter(col("s.status").eq("pending"))
        .order_by(col("s.id").desc())
        .limit(100);
    if !approve_any {
        let subordinates = db::table("users")
            .select(["id"])
            .filter(col("supervisor_id").eq(actor_id));
        query = query.filter(col("s.user_id").is_in(subordinates));
    }
    query
        .get::<OvertimeSessionRow>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(overtime_session_json_from)
        .collect()
}

pub async fn active_overtime_session(user_id: i64) -> Value {
    overtime_session_query()
        .filter(col("s.user_id").eq(user_id) & col("s.status").eq("active"))
        .order_by(col("s.id").desc())
        .first::<OvertimeSessionRow>()
        .await
        .ok()
        .flatten()
        .map(overtime_session_json_from)
        .unwrap_or_else(|| json!(null))
}

pub struct OvertimeSessionStart<'a> {
    pub user_id: i64,
    pub date: &'a str,
    pub started_at: String,
    pub lat: f64,
    pub lng: f64,
    pub selfie_path: &'a str,
    pub selfie_hash: &'a str,
    pub reason: &'a str,
}

pub async fn insert_overtime_session(item: &OvertimeSessionStart<'_>) -> Option<i64> {
    let now = now_string();
    db::table("overtime_sessions")
        .insert_get_id(
            values! {
                user_id: item.user_id,
                date: item.date,
                started_at: item.started_at.clone(),
                start_lat: item.lat,
                start_lng: item.lng,
                start_selfie_path: item.selfie_path,
                start_selfie_hash: item.selfie_hash,
                reason: item.reason,
                status: "active",
                created_at: now.clone(),
                updated_at: now,
            },
            "id",
        )
        .await
        .ok()
}

pub struct OvertimeSessionFinish<'a> {
    pub finished_at: String,
    pub lat: f64,
    pub lng: f64,
    pub selfie_path: &'a str,
    pub selfie_hash: &'a str,
    pub minutes: i64,
    pub amount: i64,
    pub overtime_id: Option<i64>,
}

pub async fn finish_overtime_session(id: i64, item: &OvertimeSessionFinish<'_>) -> u64 {
    db::table("overtime_sessions")
        .filter(col("id").eq(id) & col("status").eq("active"))
        .update(values! {
            finished_at: item.finished_at.clone(),
            finish_lat: item.lat,
            finish_lng: item.lng,
            finish_selfie_path: item.selfie_path,
            finish_selfie_hash: item.selfie_hash,
            minutes: item.minutes,
            amount: item.amount,
            overtime_id: item.overtime_id,
            status: "pending",
            updated_at: now_string(),
        })
        .await
        .unwrap_or(0)
}

pub async fn decide_overtime_session(id: i64, status: &str, reviewer_id: i64, note: &str) -> u64 {
    let now = now_string();
    db::table("overtime_sessions")
        .filter(col("id").eq(id) & col("status").eq("pending"))
        .update(values! {
            status: status,
            reviewed_by: reviewer_id,
            reviewed_at: now.clone(),
            review_note: note,
            updated_at: now,
        })
        .await
        .unwrap_or(0)
}

/// Selesai sesi lembur ATOMIK + idempotent: klaim transisi
/// active->pending, insert baris lembur resmi, tautkan
/// overtime_id + amount — satu transaksi. Finish kedua (balapan/
/// retry) melihat sesi sudah pending dan mengembalikan sesi yang
/// sama TANPA baris lembur kedua. Insert gagal = rollback penuh,
/// sesi tetap active (tidak ada sukses palsu amount 0).
pub enum OvertimeFinish {
    Finished(i64),
    AlreadyFinished(i64),
    NotActive,
    Failed,
}

pub async fn finish_overtime_atomic(
    session_id: i64,
    user_id: i64,
    finish: &OvertimeSessionFinish<'_>,
    overtime: &super::leave_overtime::NewOvertimeRow<'_>,
) -> OvertimeFinish {
    let finished_at = finish.finished_at.clone();
    let (lat, lng, minutes) = (finish.lat, finish.lng, finish.minutes);
    let selfie_path = finish.selfie_path.to_string();
    let selfie_hash = finish.selfie_hash.to_string();
    // Salin baris lembur ke owned agar bisa masuk closure transaksi.
    let row = (
        overtime.date.to_string(),
        overtime.start_time.to_string(),
        overtime.end_time.to_string(),
        overtime.hours,
        overtime.reason.to_string(),
        overtime.amount,
        overtime.source.to_string(),
        overtime.minutes,
        overtime.base_salary_snapshot,
        overtime.rate_divisor,
        overtime.first_multiplier,
        overtime.next_multiplier,
        overtime.hourly_rate,
        overtime.first_hours,
        overtime.next_hours,
        overtime.first_amount,
        overtime.next_amount,
    );
    let result = db::transaction(async move |_tx| {
        #[derive(db::FromRow)]
        struct Row {
            status: String,
            overtime_id: Option<i64>,
        }
        let Some(session) = db::table("overtime_sessions")
            .select(["status", "overtime_id"])
            .filter(col("id").eq(session_id) & col("user_id").eq(user_id))
            .first::<Row>()
            .await
            .ok()
            .flatten()
        else {
            return Ok(OvertimeFinish::NotActive);
        };
        if session.status != "active" {
            // Idempotent: sudah selesai sebelumnya (pending/
            // disetujui/ditolak) -> kembalikan apa adanya.
            return Ok(match session.overtime_id {
                Some(_) => OvertimeFinish::AlreadyFinished(session_id),
                None => OvertimeFinish::NotActive,
            });
        }
        let now = now_string();
        let claimed = db::table("overtime_sessions")
            .filter(col("id").eq(session_id) & col("status").eq("active"))
            .update(values! {
                finished_at: finished_at.clone(),
                finish_lat: lat,
                finish_lng: lng,
                finish_selfie_path: selfie_path.as_str(),
                finish_selfie_hash: selfie_hash.as_str(),
                minutes: minutes,
                status: "pending",
                updated_at: now.clone(),
            })
            .await
            .unwrap_or(0);
        if claimed != 1 {
            return Ok(OvertimeFinish::AlreadyFinished(session_id));
        }
        let overtime_id =
            super::leave_overtime::insert_overtime(&super::leave_overtime::NewOvertimeRow {
                user_id,
                date: &row.0,
                start_time: &row.1,
                end_time: &row.2,
                hours: row.3,
                reason: &row.4,
                amount: row.5,
                source: &row.6,
                attendance_id: None,
                minutes: row.7,
                evidence_selfie_path: Some(selfie_path.as_str()),
                evidence_selfie_hash: Some(selfie_hash.as_str()),
                evidence_lat: Some(lat),
                evidence_lng: Some(lng),
                base_salary_snapshot: row.8,
                rate_divisor: row.9,
                first_multiplier: row.10,
                next_multiplier: row.11,
                hourly_rate: row.12,
                first_hours: row.13,
                next_hours: row.14,
                first_amount: row.15,
                next_amount: row.16,
                attachment_name: None,
                attachment_path: None,
                attachment_mime: None,
            })
            .await;
        let Some(overtime_id) = overtime_id else {
            // Rollback: sesi kembali active, tidak ada baris yatim.
            return Err(laravel::Error::msg("baris lembur resmi gagal disimpan"));
        };
        db::table("overtime_sessions")
            .filter(col("id").eq(session_id))
            .update(values! {
                overtime_id: overtime_id,
                amount: row.5,
                updated_at: now_string(),
            })
            .await?;
        Ok(OvertimeFinish::Finished(session_id))
    })
    .await;
    result.unwrap_or(OvertimeFinish::Failed)
}

/// Putuskan sesi + baris lembur resmi ATOMIK: keduanya berubah
/// atau tidak sama sekali, tidak pernah divergen.
pub async fn decide_overtime_atomic(
    session_id: i64,
    status: &str,
    reviewer_id: i64,
    note: &str,
) -> u64 {
    let (status, note) = (status.to_string(), note.to_string());
    let result = db::transaction(async move |_tx| {
        #[derive(db::FromRow)]
        struct Row {
            overtime_id: Option<i64>,
        }
        let Some(session) = db::table("overtime_sessions")
            .select(["overtime_id"])
            .filter(col("id").eq(session_id) & col("status").eq("pending"))
            .first::<Row>()
            .await
            .ok()
            .flatten()
        else {
            return Ok(0u64);
        };
        let now = now_string();
        let updated = db::table("overtime_sessions")
            .filter(col("id").eq(session_id) & col("status").eq("pending"))
            .update(values! {
                status: status.as_str(),
                reviewed_by: reviewer_id,
                reviewed_at: now.clone(),
                review_note: note.as_str(),
                updated_at: now.clone(),
            })
            .await
            .unwrap_or(0);
        if updated != 1 {
            return Ok(0u64);
        }
        if let Some(overtime_id) = session.overtime_id {
            let linked = db::table("overtimes")
                .filter(col("id").eq(overtime_id) & col("status").eq("pending"))
                .update(values! {
                    status: status.as_str(),
                    reviewed_by: reviewer_id,
                    reviewed_at: now.clone(),
                    review_note: note.as_str(),
                    updated_at: now,
                })
                .await
                .unwrap_or(0);
            if linked != 1 {
                // Baris resmi sudah diputuskan jalur lain dengan
                // hasil yang mungkin beda: rollback keputusan sesi.
                return Err(laravel::Error::msg("baris lembur resmi sudah diputuskan"));
            }
        }
        Ok(1u64)
    })
    .await;
    result.unwrap_or(0)
}

// ---------- Antrean job / scheduler ----------

row!(JobRow {
    id: i64,
    queue: String,
    kind: String,
    payload_json: String,
    status: String,
    attempts: i64,
    available_at: Option<String>,
    locked_at: Option<String>,
    finished_at: Option<String>,
    last_error: Option<String>,
    created_at: Option<String>,
    updated_at: Option<String>,
});

const JOB_COLUMNS: [&str; 12] = [
    "id",
    "queue",
    "type as kind",
    "payload_json",
    "status",
    "attempts",
    "available_at",
    "locked_at",
    "finished_at",
    "last_error",
    "created_at",
    "updated_at",
];

fn job_json_from(row: JobRow) -> Value {
    let mut item = row.into_json();
    parse_json_into(&mut item, "payload_json", "payload");
    item["type"] = item["kind"].clone();
    present(item)
}

pub async fn enqueue_job(kind: &str, payload: Value, delay_seconds: i64) -> Option<i64> {
    let now = now_string();
    let available = crate::services::clock::format_unix_utc(
        crate::services::clock::now_unix() + delay_seconds.max(0),
    );
    db::table("jobs")
        .insert_get_id(
            values! {
                queue: "default",
                "type": kind,
                payload_json: payload.to_string(),
                status: "pending",
                attempts: 0i64,
                available_at: available,
                created_at: now.clone(),
                updated_at: now,
            },
            "id",
        )
        .await
        .ok()
}

pub async fn jobs_list(limit: u64) -> Vec<Value> {
    db::table("jobs")
        .select(JOB_COLUMNS)
        .order_by(col("id").desc())
        .limit(limit)
        .get::<JobRow>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(job_json_from)
        .collect()
}

pub async fn job_counts() -> Value {
    let mut counts = serde_json::Map::new();
    for status in ["pending", "running", "done", "failed"] {
        let count = db::table("jobs")
            .filter(col("status").eq(status))
            .count()
            .await
            .unwrap_or(0);
        counts.insert(status.to_string(), json!(count));
    }
    Value::Object(counts)
}

/// Ambil job jatuh tempo dan tandai running (klaim satu per satu
/// agar tick bersamaan tidak memproses job yang sama dua kali:
/// update bersyarat status pending adalah kuncinya).
pub async fn claim_due_jobs(limit: u64) -> Vec<Value> {
    let now = now_string();
    let candidates = db::table("jobs")
        .select(JOB_COLUMNS)
        .filter(
            col("status").eq("pending")
                & (col("available_at").is_null() | col("available_at").le(now.as_str())),
        )
        .order_by(col("id").asc())
        .limit(limit)
        .get::<JobRow>()
        .await
        .unwrap_or_default();
    let mut claimed = Vec::new();
    for candidate in candidates {
        let item = job_json_from(candidate);
        let id = item["id"].as_i64().unwrap_or_default();
        let attempts = item["attempts"].as_i64().unwrap_or(0) + 1;
        let updated = db::table("jobs")
            .filter(col("id").eq(id) & col("status").eq("pending"))
            .update(values! {
                status: "running",
                attempts: attempts,
                locked_at: now.clone(),
                updated_at: now.clone(),
            })
            .await
            .unwrap_or(0);
        if updated == 1 {
            let mut item = item;
            item["attempts"] = json!(attempts);
            claimed.push(item);
        }
    }
    claimed
}

/// Selesaikan job yang sedang running pada percobaan ini saja;
/// job yang sudah di-requeue/diambil tick lain tidak ditimpa.
/// Gagal dengan attempts < batas maksimum diantrekan ulang dengan
/// backoff (available_at mundur), bukan langsung failed permanen.
pub async fn finish_job(id: i64, attempts: i64, error: Option<&str>) {
    const MAX_ATTEMPTS: i64 = 5;
    let now = now_string();
    let values = match error {
        None => values! {
            status: "done",
            finished_at: now.clone(),
            last_error: Option::<String>::None,
            updated_at: now.clone(),
        },
        Some(message) if attempts < MAX_ATTEMPTS => {
            let backoff = 60i64 << attempts.clamp(0, 4);
            let available = crate::services::clock::format_unix_utc(
                crate::services::clock::now_unix() + backoff,
            );
            values! {
                status: "pending",
                available_at: available,
                locked_at: Option::<String>::None,
                last_error: message,
                updated_at: now.clone(),
            }
        }
        Some(message) => values! {
            status: "failed",
            finished_at: now.clone(),
            last_error: message,
            updated_at: now.clone(),
        },
    };
    let _ = db::table("jobs")
        .filter(col("id").eq(id) & col("status").eq("running") & col("attempts").eq(attempts))
        .update(values)
        .await;
}

/// Requeue job `running` yang terkunci lebih lama dari batas
/// (proses mati/timeout di tengah jalan) agar tidak macet
/// selamanya; attempts melewati batas menjadi failed.
pub async fn requeue_stuck_jobs(stale_seconds: i64) -> u64 {
    const MAX_ATTEMPTS: i64 = 5;
    let cutoff = crate::services::clock::format_unix_utc(
        crate::services::clock::now_unix() - stale_seconds.max(60),
    );
    let now = now_string();
    let failed = db::table("jobs")
        .filter(
            col("status").eq("running")
                & col("locked_at").is_not_null()
                & col("locked_at").le(cutoff.as_str())
                & col("attempts").ge(MAX_ATTEMPTS),
        )
        .update(values! {
            status: "failed",
            finished_at: now.clone(),
            last_error: "Job macet melewati batas waktu dan percobaan maksimum.",
            updated_at: now.clone(),
        })
        .await
        .unwrap_or(0);
    let requeued = db::table("jobs")
        .filter(
            col("status").eq("running")
                & col("locked_at").is_not_null()
                & col("locked_at").le(cutoff.as_str()),
        )
        .update(values! {
            status: "pending",
            available_at: now.clone(),
            locked_at: Option::<String>::None,
            last_error: "Job macet di-requeue otomatis.",
            updated_at: now,
        })
        .await
        .unwrap_or(0);
    failed + requeued
}

/// Pekerjaan scheduler bawaan: hapus token kedaluwarsa/tercabut
/// lama. Mengembalikan jumlah baris terhapus.
pub async fn cleanup_expired_tokens() -> u64 {
    let now = now_string();
    db::table("tokens")
        .filter(
            col("revoked_at").is_not_null()
                | (col("expires_at").is_not_null() & col("expires_at").le(now.as_str())),
        )
        .delete()
        .await
        .unwrap_or(0)
}

/// Tutup survei aktif yang sudah lewat ends_at (tanggal).
pub async fn close_expired_surveys(today: &str) -> u64 {
    db::table("surveys")
        .filter(
            col("status").eq("active") & col("ends_at").is_not_null() & col("ends_at").lt(today),
        )
        .update(values! { status: "closed", updated_at: now_string() })
        .await
        .unwrap_or(0)
}

pub async fn overdue_task_count(today: &str) -> i64 {
    db::table("tasks")
        .filter(
            col("deadline").is_not_null()
                & col("deadline").lt(today)
                & col("status").is_not_in(["done", "cancelled"]),
        )
        .count()
        .await
        .unwrap_or(0) as i64
}

pub async fn overdue_loan_count(today: &str) -> i64 {
    db::table("asset_loans")
        .filter(
            col("status").eq("borrowed") & col("due_at").is_not_null() & col("due_at").lt(today),
        )
        .count()
        .await
        .unwrap_or(0) as i64
}

// ---------- Sesi (session manager) ----------

row!(SessionRow {
    token_hash: String,
    user_id: i64,
    device_id: Option<String>,
    expires_at: Option<String>,
    last_seen_at: Option<String>,
    revoked_at: Option<String>,
    created_at: Option<String>,
});

/// Daftar sesi pengguna. `session_id` = 16 hex pertama hash token
/// (cukup untuk mencabut sesi tertentu, tidak bisa dipakai login).
pub async fn sessions_for_user(user_id: i64, current_token_hash: &str) -> Vec<Value> {
    db::table("tokens")
        .select([
            "token_hash",
            "user_id",
            "device_id",
            "expires_at",
            "last_seen_at",
            "revoked_at",
            "created_at",
        ])
        .filter(col("user_id").eq(user_id))
        .order_by(col("created_at").desc())
        .limit(50)
        .get::<SessionRow>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|row| {
            let hash = row.token_hash.clone();
            let mut item = row.into_json();
            item["session_id"] = json!(hash.get(..16).unwrap_or(&hash));
            item["current"] = json!(hash == current_token_hash);
            item["active"] = json!(item["revoked_at"].is_null());
            item.as_object_mut().map(|obj| obj.remove("token_hash"));
            item
        })
        .collect()
}

/// Cabut sesi menurut awalan hash (session_id). Hanya sesi milik
/// pengguna itu sendiri yang bisa dicabut lewat jalur ini.
/// Prefix kosong/pendek/non-hex DITOLAK: tanpa guard ini
/// `LIKE '%'` mencabut SEMUA sesi pengguna (logout cookie tanpa
/// Bearer pernah memicu persis itu).
pub async fn revoke_session_by_prefix(user_id: i64, prefix: &str) -> u64 {
    if prefix.len() < 16 || !prefix.bytes().all(|b| b.is_ascii_hexdigit()) {
        return 0;
    }
    let now = now_string();
    db::table("tokens")
        .filter(
            col("user_id").eq(user_id)
                & col("token_hash").like(format!("{prefix}%"))
                & col("revoked_at").is_null(),
        )
        .update(values! { revoked_at: now.clone(), updated_at: now })
        .await
        .unwrap_or(0)
}

pub async fn revoke_all_sessions(user_id: i64, except_token_hash: Option<&str>) -> u64 {
    let now = now_string();
    let mut query =
        db::table("tokens").filter(col("user_id").eq(user_id) & col("revoked_at").is_null());
    if let Some(hash) = except_token_hash {
        query = query.filter(col("token_hash").ne(hash));
    }
    query
        .update(values! { revoked_at: now.clone(), updated_at: now })
        .await
        .unwrap_or(0)
}

/// Perbarui last_seen token (dipanggil guard auth, best-effort).
pub async fn touch_token(token_hash: &str) {
    let _ = db::table("tokens")
        .filter(col("token_hash").eq(token_hash))
        .update(values! { last_seen_at: now_string() })
        .await;
}

// ---------- Helper generik admin HR ----------

/// Jumlah baris anak yang bergantung pada baris induk; delete
/// generik menolak bila masih ada relasi agar cascade database
/// tidak menghapus data penting diam-diam.
pub async fn related_count(table: &str, column: &str, id: i64) -> i64 {
    db::table(table)
        .filter(col(column).eq(id))
        .count()
        .await
        .unwrap_or(0) as i64
}

/// Status baris generik (untuk guard delete menurut status).
pub async fn row_status(table: &str, id: i64) -> Option<String> {
    #[derive(db::FromRow)]
    struct Row {
        status: String,
    }
    db::table(table)
        .select(["status"])
        .filter(col("id").eq(id))
        .first::<Row>()
        .await
        .ok()
        .flatten()
        .map(|r| r.status)
}

/// Hapus baris resource generik; tabel dibatasi whitelist handler
/// dan relasi/status sudah diperiksa handler sebelum memanggil.
pub async fn delete_by_id(table: &str, id: i64) -> u64 {
    db::table(table)
        .filter(col("id").eq(id))
        .delete()
        .await
        .unwrap_or(0)
}

pub async fn wfh_list_all() -> Vec<Value> {
    wfh_query()
        .order_by(col("w.id").desc())
        .limit(300)
        .get::<WfhRow>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(wfh_json_from)
        .collect()
}

pub async fn reimbursements_all() -> Vec<Value> {
    reimbursement_query()
        .order_by(col("r.id").desc())
        .limit(300)
        .get::<ReimbursementRow>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(reimbursement_json_from)
        .collect()
}

pub async fn documents_all() -> Vec<Value> {
    document_query()
        .order_by(col("doc.id").desc())
        .limit(300)
        .get::<DocumentRow>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(document_json_from)
        .collect()
}

pub async fn overtime_sessions_all() -> Vec<Value> {
    overtime_session_query()
        .order_by(col("s.id").desc())
        .limit(300)
        .get::<OvertimeSessionRow>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(overtime_session_json_from)
        .collect()
}

pub async fn set_announcement_status(id: i64, status: &str) -> u64 {
    // Terbit mencatat waktu terbit; arsip/draf mempertahankan
    // jadwal/waktu terbit lama (tidak dihapus diam-diam).
    if status == "published" {
        db::table("announcements")
            .filter(col("id").eq(id))
            .update(values! {
                status: status,
                published_at: now_string(),
                updated_at: now_string(),
            })
            .await
            .unwrap_or(0)
    } else {
        db::table("announcements")
            .filter(col("id").eq(id))
            .update(values! {
                status: status,
                updated_at: now_string(),
            })
            .await
            .unwrap_or(0)
    }
}

pub async fn set_announcement_pinned(id: i64, pinned: bool) -> u64 {
    db::table("announcements")
        .filter(col("id").eq(id))
        .update(values! {
            pinned: if pinned { 1i64 } else { 0 },
            updated_at: now_string(),
        })
        .await
        .unwrap_or(0)
}

pub struct AnnouncementUpdate<'a> {
    pub title: &'a str,
    pub body: &'a str,
    pub audience: &'a str,
    pub division_id: Option<i64>,
    pub office_id: Option<i64>,
    pub pinned: bool,
    pub status: &'a str,
    pub priority: &'a str,
    pub publish_at: Option<&'a str>,
    pub expires_at: Option<&'a str>,
}

pub async fn update_announcement(id: i64, item: &AnnouncementUpdate<'_>) -> u64 {
    db::table("announcements")
        .filter(col("id").eq(id))
        .update(values! {
            title: item.title,
            body: item.body,
            audience: item.audience,
            division_id: item.division_id,
            office_id: item.office_id,
            pinned: if item.pinned { 1i64 } else { 0 },
            status: item.status,
            priority: item.priority,
            published_at: item.publish_at,
            expires_at: item.expires_at,
            updated_at: now_string(),
        })
        .await
        .unwrap_or(0)
}

pub struct AssetUpdate<'a> {
    pub code: &'a str,
    pub name: &'a str,
    pub category: &'a str,
    pub serial_number: &'a str,
    pub condition: &'a str,
    pub status: &'a str,
    pub notes: &'a str,
}

pub async fn update_asset(id: i64, item: &AssetUpdate<'_>) -> u64 {
    db::table("assets")
        .filter(col("id").eq(id))
        .update(values! {
            code: item.code,
            name: item.name,
            category: item.category,
            serial_number: item.serial_number,
            condition: item.condition,
            status: item.status,
            notes: item.notes,
            updated_at: now_string(),
        })
        .await
        .unwrap_or(0)
}

pub struct SurveyUpdate<'a> {
    pub title: &'a str,
    pub description: &'a str,
    pub questions_json: String,
    pub anonymous: bool,
    pub status: &'a str,
    pub starts_at: Option<&'a str>,
    pub ends_at: Option<&'a str>,
}

pub async fn update_survey(id: i64, item: &SurveyUpdate<'_>) -> u64 {
    db::table("surveys")
        .filter(col("id").eq(id))
        .update(values! {
            title: item.title,
            description: item.description,
            questions_json: item.questions_json.clone(),
            anonymous: if item.anonymous { 1i64 } else { 0 },
            status: item.status,
            starts_at: item.starts_at,
            ends_at: item.ends_at,
            updated_at: now_string(),
        })
        .await
        .unwrap_or(0)
}

pub async fn set_payslip_status(id: i64, status: &str) -> u64 {
    let now = now_string();
    db::table("payslips")
        .filter(col("id").eq(id))
        .update(values! {
            status: status,
            published_at: if status == "published" || status == "paid" {
                Some(now.clone())
            } else {
                None
            },
            updated_at: now,
        })
        .await
        .unwrap_or(0)
}

pub struct TaskFieldsUpdate<'a> {
    pub title: &'a str,
    pub description: &'a str,
    pub assignee_id: Option<i64>,
    pub division_id: Option<i64>,
    pub deadline: Option<&'a str>,
    pub priority: &'a str,
    pub status: &'a str,
    pub progress_percent: i64,
}

pub async fn update_task_fields(id: i64, item: &TaskFieldsUpdate<'_>) -> u64 {
    db::table("tasks")
        .filter(col("id").eq(id))
        .update(values! {
            title: item.title,
            description: item.description,
            assignee_id: item.assignee_id,
            division_id: item.division_id,
            deadline: item.deadline,
            priority: item.priority,
            status: item.status,
            progress_percent: item.progress_percent,
            updated_at: now_string(),
        })
        .await
        .unwrap_or(0)
}

pub async fn active_loan_id_for_asset(asset_id: i64) -> Option<i64> {
    #[derive(db::FromRow)]
    struct IdRow {
        id: i64,
    }
    db::table("asset_loans")
        .select(["id"])
        .filter(col("asset_id").eq(asset_id) & col("status").eq("borrowed"))
        .order_by(col("id").desc())
        .first::<IdRow>()
        .await
        .ok()
        .flatten()
        .map(|row| row.id)
}

// ---------- Edit generik panel: WFH / reimbursement / dokumen ----------

pub async fn update_wfh_fields(
    id: i64,
    start_date: &str,
    end_date: &str,
    reason: &str,
    location_note: &str,
) -> u64 {
    db::table("wfh_requests")
        .filter(col("id").eq(id))
        .update(values! {
            start_date: start_date,
            end_date: end_date,
            reason: reason,
            location_note: location_note,
            updated_at: now_string(),
        })
        .await
        .unwrap_or(0)
}

pub async fn update_reimbursement_fields(
    id: i64,
    title: &str,
    category: &str,
    amount: i64,
    expense_date: &str,
    description: &str,
) -> u64 {
    db::table("reimbursements")
        .filter(col("id").eq(id))
        .update(values! {
            title: title,
            category: category,
            amount: amount,
            expense_date: expense_date,
            description: description,
            updated_at: now_string(),
        })
        .await
        .unwrap_or(0)
}

pub async fn update_document_fields(
    id: i64,
    user_id: i64,
    title: &str,
    category: &str,
    description: &str,
    effective_at: Option<&str>,
    expires_at: Option<&str>,
    visibility: &str,
) -> u64 {
    db::table("employee_documents")
        .filter(col("id").eq(id))
        .update(values! {
            user_id: user_id,
            title: title,
            category: category,
            description: description,
            effective_at: effective_at,
            expires_at: expires_at,
            visibility: visibility,
            updated_at: now_string(),
        })
        .await
        .unwrap_or(0)
}

/// Ganti berkas dokumen (lampiran baru saat update): nama/path/
/// mime/ukuran sekaligus; path lama dikembalikan pemanggil
/// untuk dihapus sesudah update berhasil.
pub async fn update_document_file(
    id: i64,
    filename: &str,
    file_path: &str,
    mime: &str,
    size_bytes: i64,
) -> u64 {
    db::table("employee_documents")
        .filter(col("id").eq(id))
        .update(values! {
            filename: filename,
            file_path: file_path,
            mime: mime,
            size_bytes: size_bytes,
            updated_at: now_string(),
        })
        .await
        .unwrap_or(0)
}

/// Path berkas privat dokumen untuk handler unduh/hapus
/// (presenter tidak lagi mengirim `file_path` mentah).
pub async fn document_file_path(id: i64) -> Option<String> {
    #[derive(db::FromRow)]
    struct Row {
        file_path: String,
    }
    db::table("employee_documents")
        .select(["file_path"])
        .filter(col("id").eq(id))
        .first::<Row>()
        .await
        .ok()
        .flatten()
        .map(|r| r.file_path)
}

/// Ubah laporan progress (persen/hasil/catatan/tanggal) tanpa
/// mengubah status review.
pub async fn update_progress_fields(
    id: i64,
    progress_percent: i64,
    note: &str,
    result: &str,
    report_date: Option<&str>,
) -> u64 {
    db::table("task_progress_reports")
        .filter(col("id").eq(id))
        .update(values! {
            progress_percent: progress_percent,
            note: note,
            result: result,
            report_date: report_date,
            updated_at: now_string(),
        })
        .await
        .unwrap_or(0)
}

/// Ubah peminjaman aset: peminjam (owner/HR), jatuh tempo,
/// catatan, dan kondisi keluar/masuk sesuai status.
pub async fn update_asset_loan_fields(
    id: i64,
    borrower_id: i64,
    due_at: Option<&str>,
    notes: &str,
    condition_out: Option<&str>,
    condition_in: Option<&str>,
) -> u64 {
    db::table("asset_loans")
        .filter(col("id").eq(id))
        .update(values! {
            user_id: borrower_id,
            due_at: due_at,
            notes: notes,
            condition_out: condition_out,
            condition_in: condition_in,
            updated_at: now_string(),
        })
        .await
        .unwrap_or(0)
}

// ---------- Pagination sejati daftar HR generik ----------
//
// `hr_list_page` menjalankan SATU query per resource: visibilitas
// aktor, filter status/action, dan search teks aman semuanya di
// SQL lewat query builder bawaan, lalu COUNT untuk total dan
// LIMIT/OFFSET (`for_page`) untuk halaman yang diminta. Tidak ada
// lagi potong 60-500 baris di repository lalu filter/halaman di
// memori handler (temuan audit v0.2.0: item ke-51+ hilang dan
// total/total_pages salah).

/// Lingkup visibilitas aktor untuk daftar HR generik.
pub struct HrListScope {
    pub user_id: i64,
    pub division_id: Option<i64>,
    pub office_id: Option<i64>,
    /// Divisi yang dipimpin aktor (hanya tugas/progress).
    pub led_division_id: Option<i64>,
    pub admin_like: bool,
    pub can_approve: bool,
    pub approve_any: bool,
    /// Manager melihat antrean anggota divisinya sendiri.
    pub is_manager: bool,
    /// Tanggal hari ini WIB `YYYY-MM-DD` (kedaluwarsa pengumuman).
    pub today: String,
}

/// Filter + halaman dari query string panel/Android.
pub struct HrListFilter {
    pub resource: String,
    pub status: Option<String>,
    pub action: Option<String>,
    pub search: Option<String>,
    pub extra: Vec<(String, String)>,
    pub page: u64,
    pub per_page: u64,
}

pub struct HrListPage {
    pub items: Vec<Value>,
    pub total: u64,
}

/// Jumlah halaman dari total sejati; selalu minimal 1.
pub fn total_pages(total: u64, per_page: u64) -> u64 {
    total.div_ceil(per_page.max(1)).max(1)
}

/// Status slip yang ditampilkan panel/Android sebagai `issued`
/// tersimpan sebagai `published`; filter harus menerjemahkannya
/// agar cocok di SQL (sebelumnya pemetaan dilakukan di memori
/// sebelum filter).
fn payslip_status_filter(status: &str) -> &str {
    if status == "issued" {
        "published"
    } else {
        status
    }
}

fn subordinates_of(actor_id: i64) -> db::Builder {
    db::table("users")
        .select(["id"])
        .filter(col("supervisor_id").eq(actor_id))
}

fn same_division_members_of(division_id: i64) -> db::Builder {
    db::table("users")
        .select(["id"])
        .filter(col("division_id").eq(division_id))
}

fn division_members_of(actor_id: i64) -> db::Builder {
    db::table("users as m")
        .select(["m.id as id"])
        .join("divisions as d", col("d.id").eq(col("m.division_id")))
        .filter(col("d.supervisor_id").eq(actor_id))
}

/// Terapkan filter status/action/search ke query. Mengembalikan
/// `None` bila filter menunjuk kolom yang tidak dimiliki resource
/// (semantik lama: tidak ada item yang cocok, total 0) — bukan
/// diam-diam mengabaikan filter.
fn apply_hr_filters(
    mut query: db::Builder,
    status_col: Option<&str>,
    action_col: Option<&str>,
    search_cols: &[&str],
    filter: &HrListFilter,
) -> Option<db::Builder> {
    if let Some(status) = &filter.status {
        let column = status_col?;
        query = query.filter(col(column).eq(status.as_str()));
    }
    if let Some(action) = &filter.action {
        let column = action_col?;
        query = query.filter(
            col(column).eq(action.as_str()) | col(column).starts_with(format!("{action}.")),
        );
    }
    for (param, value) in &filter.extra {
        let numeric = value.parse::<i64>().ok();
        let date_to = if value.len() == 10 {
            format!("{value} 23:59:59")
        } else {
            value.clone()
        };
        query = match (filter.resource.as_str(), param.as_str()) {
            ("audit", "actor_id") => query.filter(col("actor_id").eq(numeric?)),
            ("audit", "entity_type") => query.filter(col("entity_type").eq(value.as_str())),
            ("audit", "date_from") => query.filter(col("created_at").ge(value.as_str())),
            ("audit", "date_to") => query.filter(col("created_at").le(date_to.as_str())),
            ("wfh", "user_id") => query.filter(col("w.user_id").eq(numeric?)),
            ("wfh", "office_id") => query.filter(col("w.office_id").eq(numeric?)),
            ("wfh", "date_from") => query.filter(col("w.end_date").ge(value.as_str())),
            ("wfh", "date_to") => query.filter(col("w.start_date").le(value.as_str())),
            ("tasks", "assignee_id") => query.filter(col("t.assignee_id").eq(numeric?)),
            ("tasks", "division_id") => query.filter(col("t.division_id").eq(numeric?)),
            ("tasks", "priority") => query.filter(col("t.priority").eq(value.as_str())),
            ("progress", "task_id") => query.filter(col("p.task_id").eq(numeric?)),
            ("progress", "user_id") => query.filter(col("p.user_id").eq(numeric?)),
            ("progress", "date_from") => query.filter(col("p.report_date").ge(value.as_str())),
            ("progress", "date_to") => query.filter(col("p.report_date").le(value.as_str())),
            ("announcements", "division_id") => query.filter(col("a.division_id").eq(numeric?)),
            ("announcements", "office_id") => query.filter(col("a.office_id").eq(numeric?)),
            ("documents", "user_id") => query.filter(col("doc.user_id").eq(numeric?)),
            ("documents", "category") => query.filter(col("doc.category").eq(value.as_str())),
            ("reimbursements", "user_id") => query.filter(col("r.user_id").eq(numeric?)),
            ("reimbursements", "category") => query.filter(col("r.category").eq(value.as_str())),
            ("reimbursements", "date_from") => {
                query.filter(col("r.expense_date").ge(value.as_str()))
            }
            ("reimbursements", "date_to") => query.filter(col("r.expense_date").le(value.as_str())),
            ("assets", "category") => query.filter(col("a.category").eq(value.as_str())),
            ("assets", "borrower_id") => query.filter(col("l.user_id").eq(numeric?)),
            ("asset-loans" | "loans", "borrower_id") => query.filter(col("l.user_id").eq(numeric?)),
            ("asset-loans" | "loans", "category") => {
                query.filter(col("a.category").eq(value.as_str()))
            }
            ("payslips", "user_id") => query.filter(col("p.user_id").eq(numeric?)),
            ("payslips", "period") => query.filter(col("p.period").eq(value.as_str())),
            ("overtime-sessions" | "overtime-attendance", "user_id") => {
                query.filter(col("s.user_id").eq(numeric?))
            }
            ("overtime-sessions" | "overtime-attendance", "date_from") => {
                query.filter(col("s.date").ge(value.as_str()))
            }
            ("overtime-sessions" | "overtime-attendance", "date_to") => {
                query.filter(col("s.date").le(value.as_str()))
            }
            ("overtime", "user_id") => query.filter(col("o.user_id").eq(numeric?)),
            ("overtime", "date_from") => query.filter(col("o.date").ge(value.as_str())),
            ("overtime", "date_to") => query.filter(col("o.date").le(value.as_str())),
            ("leave", "user_id") => query.filter(col("l.user_id").eq(numeric?)),
            ("leave", "date_from") => query.filter(col("l.end_date").ge(value.as_str())),
            ("leave", "date_to") => query.filter(col("l.start_date").le(value.as_str())),
            _ => return None,
        };
    }
    if let Some(search) = &filter.search {
        if search_cols.is_empty() {
            return None;
        }
        // Hanya kolom teks aman yang memang tampil di item;
        // nominal slip/field sensitif tidak ikut dicari.
        let mut condition = col(search_cols[0]).contains(search.as_str());
        for column in &search_cols[1..] {
            condition = condition | col(*column).contains(search.as_str());
        }
        query = query.filter(condition);
    }
    Some(query)
}

/// COUNT total sejati + ambil satu halaman dari query yang sama.
async fn fetch_hr_page<R: db::FromRow>(
    query: db::Builder,
    filter: &HrListFilter,
    map: fn(R) -> Value,
) -> HrListPage {
    let total = query.count().await.unwrap_or(0);
    let mut items: Vec<Value> = query
        .for_page(filter.page.max(1), filter.per_page.max(1))
        .get::<R>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(map)
        .collect();
    enrich_person_labels(&mut items).await;
    HrListPage { items, total }
}

fn empty_hr_page() -> HrListPage {
    HrListPage {
        items: Vec::new(),
        total: 0,
    }
}

/// Satu halaman daftar HR generik (`GET /api/hr/{resource}`).
/// `None` = resource tidak dikenal. Otorisasi kasar (mis. audit
/// hanya owner/HR) tetap di handler; visibilitas baris di sini
/// sama persis dengan daftar lama per resource.
pub async fn hr_list_page(
    resource: &str,
    scope: &HrListScope,
    filter: &HrListFilter,
) -> Option<HrListPage> {
    let page = match resource {
        "audit" => {
            let query = db::table("audit_logs")
                .select(AUDIT_COLUMNS)
                .order_by(col("id").desc());
            match apply_hr_filters(
                query,
                None,
                Some("action"),
                &["action", "actor_name"],
                filter,
            ) {
                Some(query) => {
                    let mut page = fetch_hr_page::<AuditRow>(query, filter, audit_json).await;
                    enrich_audit_metadata(&mut page.items).await;
                    page
                }
                None => empty_hr_page(),
            }
        }
        "wfh" => {
            let mut query = wfh_query().order_by(col("w.id").desc());
            if !scope.admin_like {
                let mut condition = col("w.user_id").eq(scope.user_id);
                if scope.can_approve {
                    let approver = if scope.approve_any {
                        col("w.status").eq("pending")
                    } else {
                        col("w.status").eq("pending")
                            & (col("w.user_id").is_in(subordinates_of(scope.user_id))
                                | col("w.user_id").is_in(division_members_of(scope.user_id))
                                | col("w.user_id").is_in(same_division_members_of(
                                    if scope.is_manager {
                                        scope.division_id.unwrap_or_default()
                                    } else {
                                        0
                                    },
                                )))
                    };
                    condition = condition | approver;
                }
                query = query.filter(condition);
            }
            match apply_hr_filters(
                query,
                Some("w.status"),
                None,
                &["u.name", "w.status", "w.reason"],
                filter,
            ) {
                Some(query) => fetch_hr_page::<WfhRow>(query, filter, wfh_json_from).await,
                None => empty_hr_page(),
            }
        }
        "tasks" => {
            let mut query = task_query().order_by(col("t.id").desc());
            if !scope.admin_like {
                let mut condition = col("t.assignee_id").eq(scope.user_id)
                    | col("t.assigned_by").eq(scope.user_id)
                    | col("t.assignee_id").is_in(subordinates_of(scope.user_id));
                if let Some(division_id) = scope.led_division_id {
                    condition = condition | col("t.division_id").eq(division_id);
                }
                query = query.filter(condition);
            }
            match apply_hr_filters(
                query,
                Some("t.status"),
                None,
                &["t.title", "t.description", "t.status", "ae.name"],
                filter,
            ) {
                Some(query) => fetch_hr_page::<TaskRow>(query, filter, task_json_from).await,
                None => empty_hr_page(),
            }
        }
        "progress" => {
            let mut query = progress_query().order_by(col("p.id").desc());
            if !scope.admin_like {
                let mut condition = col("p.user_id").eq(scope.user_id)
                    | col("t.assigned_by").eq(scope.user_id)
                    | col("p.user_id").is_in(subordinates_of(scope.user_id));
                if let Some(division_id) = scope.led_division_id {
                    condition = condition | col("t.division_id").eq(division_id);
                }
                query = query.filter(condition);
            }
            match apply_hr_filters(
                query,
                Some("p.status"),
                None,
                &["u.name", "p.status", "p.note"],
                filter,
            ) {
                Some(query) => {
                    fetch_hr_page::<ProgressRow>(query, filter, progress_json_from).await
                }
                None => empty_hr_page(),
            }
        }
        "announcements" => {
            let mut query = announcement_query()
                .order_by(col("a.pinned").desc())
                .order_by(col("a.id").desc());
            if !scope.admin_like {
                let mut condition = col("a.audience").eq("all");
                if scope.is_manager {
                    // Manager melihat pengumuman buatannya
                    // sendiri termasuk draf/arsip untuk dikelola.
                    condition = condition | col("a.created_by").eq(scope.user_id);
                }
                if let Some(division_id) = scope.division_id {
                    condition = condition
                        | (col("a.audience").eq("division") & col("a.division_id").eq(division_id));
                }
                if let Some(office_id) = scope.office_id {
                    condition = condition
                        | (col("a.audience").eq("office") & col("a.office_id").eq(office_id));
                }
                let publish_deadline = format!("{} 23:59:59", scope.today);
                let audience_visible = condition
                    & col("a.status").eq("published")
                    & (col("a.published_at").is_null()
                        | col("a.published_at").le(publish_deadline.as_str()))
                    & (col("a.expires_at").is_null()
                        | col("a.expires_at").ge(scope.today.as_str()));
                query = if scope.is_manager {
                    query.filter(audience_visible | col("a.created_by").eq(scope.user_id))
                } else {
                    query.filter(audience_visible)
                };
            }
            match apply_hr_filters(
                query,
                Some("a.status"),
                None,
                &["a.title", "a.body", "a.status"],
                filter,
            ) {
                Some(query) => {
                    fetch_hr_page::<AnnouncementRow>(query, filter, announcement_json_from).await
                }
                None => empty_hr_page(),
            }
        }
        "documents" => {
            let mut query = document_query().order_by(col("doc.id").desc());
            if !scope.admin_like {
                let mut condition =
                    col("doc.user_id").eq(scope.user_id) | col("doc.visibility").eq("company");
                if let Some(division_id) = scope.division_id {
                    condition = condition
                        | (col("doc.visibility").eq("division")
                            & col("doc.division_id").eq(division_id));
                }
                query = query.filter(condition);
            }
            match apply_hr_filters(
                query,
                None,
                None,
                &["doc.title", "doc.category", "u.name"],
                filter,
            ) {
                Some(query) => {
                    fetch_hr_page::<DocumentRow>(query, filter, document_json_from).await
                }
                None => empty_hr_page(),
            }
        }
        "reimbursements" => {
            let mut query = reimbursement_query().order_by(col("r.id").desc());
            if !scope.admin_like {
                let mut condition = col("r.user_id").eq(scope.user_id);
                if scope.can_approve {
                    let approver = if scope.approve_any {
                        col("r.status").is_in(["pending", "disetujui"])
                    } else {
                        col("r.status").is_in(["pending", "disetujui"])
                            & (col("r.user_id").is_in(subordinates_of(scope.user_id))
                                | col("r.user_id").is_in(division_members_of(scope.user_id))
                                | col("r.user_id").is_in(same_division_members_of(
                                    if scope.is_manager {
                                        scope.division_id.unwrap_or_default()
                                    } else {
                                        0
                                    },
                                )))
                    };
                    condition = condition | approver;
                }
                query = query.filter(condition);
            }
            match apply_hr_filters(
                query,
                Some("r.status"),
                None,
                &[
                    "r.title",
                    "r.category",
                    "r.description",
                    "r.status",
                    "u.name",
                ],
                filter,
            ) {
                Some(query) => {
                    fetch_hr_page::<ReimbursementRow>(query, filter, reimbursement_json_from).await
                }
                None => empty_hr_page(),
            }
        }
        "assets" => {
            let query = asset_query()
                .order_by(col("a.name").asc())
                .order_by(col("a.id").asc());
            match apply_hr_filters(
                query,
                Some("a.status"),
                None,
                &["a.name", "a.code", "a.category", "a.status", "a.notes"],
                filter,
            ) {
                Some(query) => fetch_hr_page::<AssetRow>(query, filter, asset_json_from).await,
                None => empty_hr_page(),
            }
        }
        "asset-loans" | "loans" => {
            let mut query = asset_loan_query().order_by(col("l.id").desc());
            if !scope.admin_like {
                // Peminjam sendiri + bawahan langsung untuk
                // atasan; manager divisi lewat bawahan/divisi
                // yang dipimpin sama seperti approval lain.
                let mut condition = col("l.user_id").eq(scope.user_id);
                if scope.can_approve {
                    condition = condition
                        | col("l.user_id").is_in(subordinates_of(scope.user_id))
                        | col("l.user_id").is_in(division_members_of(scope.user_id));
                    if scope.is_manager {
                        if let Some(division_id) = scope.division_id {
                            condition = condition
                                | col("l.user_id").is_in(same_division_members_of(division_id));
                        }
                    }
                }
                query = query.filter(condition);
            }
            match apply_hr_filters(
                query,
                Some("l.status"),
                None,
                &["a.name", "a.code", "u.name", "l.status", "l.notes"],
                filter,
            ) {
                Some(query) => {
                    let today = scope.today.clone();
                    let total = query.count().await.unwrap_or(0);
                    let items = query
                        .for_page(filter.page.max(1), filter.per_page.max(1))
                        .get::<AssetLoanRow>()
                        .await
                        .unwrap_or_default()
                        .into_iter()
                        .map(|r| asset_loan_json_from(r, &today))
                        .collect();
                    HrListPage { items, total }
                }
                None => empty_hr_page(),
            }
        }
        "surveys" => {
            let mut query = survey_query().order_by(col("s.id").desc());
            if !scope.admin_like {
                let active = col("s.status").eq("active")
                    & (col("s.starts_at").is_null() | col("s.starts_at").le(scope.today.as_str()))
                    & (col("s.ends_at").is_null() | col("s.ends_at").ge(scope.today.as_str()));
                // Manager mengelola survei buatannya (draf
                // termasuk); karyawan hanya survei aktif.
                query = if scope.is_manager {
                    query.filter(active | col("s.created_by").eq(scope.user_id))
                } else {
                    query.filter(active)
                };
            }
            match apply_hr_filters(
                query,
                Some("s.status"),
                None,
                &["s.title", "s.description", "s.status"],
                filter,
            ) {
                Some(query) => fetch_hr_page::<SurveyRow>(query, filter, survey_json_from).await,
                None => empty_hr_page(),
            }
        }
        "overtime-attendance" | "overtime-sessions" => {
            let mut query = overtime_session_query().order_by(col("s.id").desc());
            if !scope.admin_like {
                let mut condition = col("s.user_id").eq(scope.user_id);
                if scope.can_approve {
                    let approver = if scope.approve_any {
                        col("s.status").eq("pending")
                    } else {
                        col("s.status").eq("pending")
                            & (col("s.user_id").is_in(subordinates_of(scope.user_id))
                                | col("s.user_id").is_in(division_members_of(scope.user_id))
                                | col("s.user_id").is_in(same_division_members_of(
                                    if scope.is_manager {
                                        scope.division_id.unwrap_or_default()
                                    } else {
                                        0
                                    },
                                )))
                    };
                    condition = condition | approver;
                }
                query = query.filter(condition);
            }
            match apply_hr_filters(
                query,
                Some("s.status"),
                None,
                &["u.name", "s.status", "s.reason"],
                filter,
            ) {
                Some(query) => {
                    fetch_hr_page::<OvertimeSessionRow>(query, filter, overtime_session_json_from)
                        .await
                }
                None => empty_hr_page(),
            }
        }
        "overtime" => {
            // Lembur manual/pengajuan resmi (`overtimes`), beda
            // dari absen lembur sesi (`overtime-sessions`).
            let mut query =
                crate::repositories::leave_overtime::overtime_query().order_by(col("o.id").desc());
            if !scope.admin_like {
                let mut condition = col("o.user_id").eq(scope.user_id);
                if scope.can_approve {
                    let approver = if scope.approve_any {
                        col("o.status").eq("pending")
                    } else {
                        col("o.status").eq("pending")
                            & (col("o.user_id").is_in(subordinates_of(scope.user_id))
                                | col("o.user_id").is_in(division_members_of(scope.user_id))
                                | col("o.user_id").is_in(same_division_members_of(
                                    if scope.is_manager {
                                        scope.division_id.unwrap_or_default()
                                    } else {
                                        0
                                    },
                                )))
                    };
                    condition = condition | approver;
                }
                query = query.filter(condition);
            }
            match apply_hr_filters(
                query,
                Some("o.status"),
                None,
                &["u.name", "o.status", "o.reason", "o.date"],
                filter,
            ) {
                Some(query) => {
                    let total = query.count().await.unwrap_or(0);
                    let mut items = crate::repositories::leave_overtime::overtimes_from(
                        query.for_page(filter.page.max(1), filter.per_page.max(1)),
                    )
                    .await;
                    if !scope.admin_like {
                        items = items
                            .into_iter()
                            .map(crate::repositories::leave_overtime::strip_salary_snapshot)
                            .collect();
                    }
                    HrListPage { items, total }
                }
                None => empty_hr_page(),
            }
        }
        "leave" => {
            let mut query =
                crate::repositories::leave_overtime::leave_query().order_by(col("l.id").desc());
            if !scope.admin_like {
                let mut condition = col("l.user_id").eq(scope.user_id);
                if scope.can_approve {
                    let approver = if scope.approve_any {
                        col("l.status").eq("pending")
                    } else {
                        col("l.status").eq("pending")
                            & (col("l.user_id").is_in(subordinates_of(scope.user_id))
                                | col("l.user_id").is_in(division_members_of(scope.user_id))
                                | col("l.user_id").is_in(same_division_members_of(
                                    if scope.is_manager {
                                        scope.division_id.unwrap_or_default()
                                    } else {
                                        0
                                    },
                                )))
                    };
                    condition = condition | approver;
                }
                query = query.filter(condition);
            }
            match apply_hr_filters(
                query,
                Some("l.status"),
                None,
                &["u.name", "l.status", "l.reason", "l.type"],
                filter,
            ) {
                Some(query) => {
                    let total = query.count().await.unwrap_or(0);
                    let items = crate::repositories::leave_overtime::leaves_from(
                        query.for_page(filter.page.max(1), filter.per_page.max(1)),
                    )
                    .await;
                    HrListPage { items, total }
                }
                None => empty_hr_page(),
            }
        }
        "divisions" => {
            let query = division_query()
                .order_by(col("d.name").asc())
                .order_by(col("d.id").asc());
            match apply_hr_filters(
                query,
                Some("d.status"),
                None,
                &["d.name", "d.code", "d.description"],
                filter,
            ) {
                Some(query) => {
                    fetch_hr_page::<DivisionRow>(query, filter, division_json_from).await
                }
                None => empty_hr_page(),
            }
        }
        "payslips" => {
            let mut query = payslip_query()
                .order_by(col("p.period").desc())
                .order_by(col("u.name").asc())
                .order_by(col("p.id").desc());
            if !scope.admin_like {
                query = query.filter(
                    col("p.user_id").eq(scope.user_id)
                        & col("p.status").is_in(["published", "paid"]),
                );
            }
            // Filter status diterjemahkan issued -> published;
            // search tidak menyentuh nominal/komponen.
            let translated = HrListFilter {
                resource: filter.resource.clone(),
                extra: filter.extra.clone(),
                status: filter
                    .status
                    .as_deref()
                    .map(|s| payslip_status_filter(s).to_string()),
                action: filter.action.clone(),
                search: filter.search.clone(),
                page: filter.page,
                per_page: filter.per_page,
            };
            match apply_hr_filters(
                query,
                Some("p.status"),
                None,
                &["u.name", "p.period", "p.status"],
                &translated,
            ) {
                Some(query) => {
                    let mut page =
                        fetch_hr_page::<PayslipRow>(query, filter, payslip_json_from).await;
                    if !scope.admin_like {
                        // Non-admin: metadata terkunci saja;
                        // nominal hanya lewat unlock wajah+PIN.
                        page.items = page.items.into_iter().map(payslip_locked_json).collect();
                    }
                    page
                }
                None => empty_hr_page(),
            }
        }
        _ => return None,
    };
    Some(page)
}

// ---------- v0.2.3: unggahan terproteksi + options ----------

/// Kolom lampiran ter-resolusi siap simpan: `path` adalah
/// penanda `upload:{id}` (berkas privat) atau nama berkas lama
/// alur base64. Handler yang memvalidasi kepemilikan/purpose.
pub struct AttachmentCols<'a> {
    pub name: &'a str,
    pub path: &'a str,
    pub mime: &'a str,
    pub size: i64,
}

/// Pasang/ganti/hapus lampiran satu baris resource. Tabel +
/// kolom dibatasi whitelist di sini (nama kolom literal per
/// cabang, bukan dari masukan pengguna); tugas/progress memakai
/// kolom bukti lama `evidence_*` agar data lama satu tempat.
pub async fn set_attachment(table: &str, id: i64, attachment: Option<&AttachmentCols<'_>>) -> u64 {
    let (name, path, mime, size) = match attachment {
        Some(item) => (
            Some(item.name),
            Some(item.path),
            Some(item.mime),
            Some(item.size),
        ),
        None => (None, None, None, None),
    };
    let now = now_string();
    macro_rules! update_attachment {
        ($table:literal, $name:ident, $path:ident, $mime:ident, $size:ident) => {
            db::table($table)
                .filter(col("id").eq(id))
                .update(values! {
                    $name: name,
                    $path: path,
                    $mime: mime,
                    $size: size,
                    updated_at: now,
                })
                .await
                .unwrap_or(0)
        };
    }
    match table {
        "tasks" => update_attachment!(
            "tasks",
            evidence_name,
            evidence_path,
            evidence_mime,
            evidence_size
        ),
        "task_progress_reports" => update_attachment!(
            "task_progress_reports",
            evidence_name,
            evidence_path,
            evidence_mime,
            evidence_size
        ),
        "announcements" => update_attachment!(
            "announcements",
            attachment_name,
            attachment_path,
            attachment_mime,
            attachment_size
        ),
        "reimbursements" => update_attachment!(
            "reimbursements",
            attachment_name,
            attachment_path,
            attachment_mime,
            attachment_size
        ),
        "assets" => update_attachment!(
            "assets",
            attachment_name,
            attachment_path,
            attachment_mime,
            attachment_size
        ),
        "asset_loans" => update_attachment!(
            "asset_loans",
            attachment_name,
            attachment_path,
            attachment_mime,
            attachment_size
        ),
        "surveys" => update_attachment!(
            "surveys",
            attachment_name,
            attachment_path,
            attachment_mime,
            attachment_size
        ),
        "wfh_requests" => update_attachment!(
            "wfh_requests",
            attachment_name,
            attachment_path,
            attachment_mime,
            attachment_size
        ),
        "overtime_sessions" => update_attachment!(
            "overtime_sessions",
            attachment_name,
            attachment_path,
            attachment_mime,
            attachment_size
        ),
        "payslips" => update_attachment!(
            "payslips",
            attachment_name,
            attachment_path,
            attachment_mime,
            attachment_size
        ),
        "leave_requests" => update_attachment!(
            "leave_requests",
            attachment_name,
            attachment_path,
            attachment_mime,
            attachment_size
        ),
        "overtimes" => update_attachment!(
            "overtimes",
            attachment_name,
            attachment_path,
            attachment_mime,
            attachment_size
        ),
        "shift_swaps" => update_attachment!(
            "shift_swaps",
            attachment_name,
            attachment_path,
            attachment_mime,
            attachment_size
        ),
        "survey_responses" => update_attachment!(
            "survey_responses",
            attachment_name,
            attachment_path,
            attachment_mime,
            attachment_size
        ),
        _ => 0,
    }
}

row!(UploadRow {
    id: i64,
    user_id: i64,
    purpose: String,
    filename: String,
    stored_path: String,
    mime: String,
    size_bytes: i64,
    created_at: Option<String>,
});

const UPLOAD_COLUMNS: [&str; 8] = [
    "id",
    "user_id",
    "purpose",
    "filename",
    "stored_path",
    "mime",
    "size_bytes",
    "created_at",
];

pub async fn insert_upload(
    user_id: i64,
    purpose: &str,
    filename: &str,
    stored_path: &str,
    mime: &str,
    size_bytes: i64,
) -> Option<i64> {
    let now = now_string();
    db::table("uploads")
        .insert_get_id(
            values! {
                user_id: user_id,
                purpose: purpose,
                filename: filename,
                stored_path: stored_path,
                mime: mime,
                size_bytes: size_bytes,
                created_at: now.clone(),
                updated_at: now,
            },
            "id",
        )
        .await
        .ok()
}

/// Metadata unggahan untuk validasi lampiran/unduh. Berisi
/// `stored_path` internal — hanya untuk handler server, jangan
/// diteruskan mentah ke klien.
pub async fn upload_json(id: i64) -> Value {
    db::table("uploads")
        .select(UPLOAD_COLUMNS)
        .filter(col("id").eq(id))
        .first::<UploadRow>()
        .await
        .ok()
        .flatten()
        .map(UploadRow::into_json)
        .unwrap_or_else(|| json!(null))
}

/// Bukti tugas mentah untuk handler status/review (presenter
/// tidak lagi mengirim path internal).
pub async fn task_evidence(
    id: i64,
) -> (Option<String>, Option<String>, Option<String>, Option<i64>) {
    #[derive(db::FromRow)]
    struct Row {
        evidence_name: Option<String>,
        evidence_path: Option<String>,
        evidence_mime: Option<String>,
        evidence_size: Option<i64>,
    }
    match db::table("tasks")
        .select([
            "evidence_name",
            "evidence_path",
            "evidence_mime",
            "evidence_size",
        ])
        .filter(col("id").eq(id))
        .first::<Row>()
        .await
        .ok()
        .flatten()
    {
        Some(row) => (
            row.evidence_name,
            row.evidence_path,
            row.evidence_mime,
            row.evidence_size,
        ),
        None => (None, None, None, None),
    }
}

/// Lingkup karyawan untuk `GET /api/hr/options`: siapa yang
/// boleh dipilih aktor sebagai penerima tugas/pemilik dokumen/
/// peminjam aset. Owner/HR semua; manager divisinya +
/// bawahan; supervisor bawahan langsung + divisi yang
/// dipimpin; karyawan hanya diri sendiri. Selalu + diri
/// sendiri. Hanya karyawan approved, tanpa gaji/sensitif.
pub struct OptionsScope {
    pub user_id: i64,
    pub division_id: Option<i64>,
    pub led_division_id: Option<i64>,
    pub admin_like: bool,
    pub is_manager: bool,
    pub can_approve: bool,
}

row!(OptionEmployeeRow {
    id: i64,
    name: String,
    position: String,
    role: String,
    division_id: Option<i64>,
    division_name: Option<String>,
    office_id: Option<i64>,
    supervisor_id: Option<i64>,
});

pub async fn options_employees(scope: &OptionsScope) -> Vec<Value> {
    let mut query = db::table("users as u")
        .select([
            "u.id as id",
            "u.name as name",
            "u.position as position",
            "u.role as role",
            "u.division_id as division_id",
            "d.name as division_name",
            "u.office_id as office_id",
            "u.supervisor_id as supervisor_id",
        ])
        .left_join("divisions as d", col("d.id").eq(col("u.division_id")))
        .filter(col("u.account_status").eq("approved"))
        .order_by(col("u.name").asc())
        .limit(1000);
    if !scope.admin_like {
        let mut condition = col("u.id").eq(scope.user_id);
        if scope.can_approve {
            condition = condition | col("u.supervisor_id").eq(scope.user_id);
            condition = condition | col("u.id").is_in(division_members_of(scope.user_id));
        }
        if scope.is_manager {
            if let Some(division_id) = scope.division_id {
                condition = condition | col("u.division_id").eq(division_id);
            }
        }
        if let Some(division_id) = scope.led_division_id {
            condition = condition | col("u.division_id").eq(division_id);
        }
        query = query.filter(condition);
    }
    query
        .get::<OptionEmployeeRow>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|row| {
            let role = crate::domain::rbac::Role::parse(&row.role);
            let mut item = row.into_json();
            item["role"] = json!(role.as_str());
            item["role_label"] = json!(role.label());
            item["label"] = item["name"].clone();
            clean_item(item)
        })
        .collect()
}

/// Aset untuk pemilih peminjaman: semua karyawan boleh melihat
/// daftar aset (sama seperti `GET /api/assets`), tanpa data
/// sensitif; status + peminjam aktif ikut agar UI menonaktifkan
/// yang sedang dipinjam.
pub async fn options_assets() -> Vec<Value> {
    assets_list().await
}

/// Tugas untuk pemilih laporan progress: lingkup sama persis
/// daftar tugas aktor, diringkas ke field pemilih.
pub async fn options_tasks(
    user_id: i64,
    led_division_id: Option<i64>,
    see_all: bool,
) -> Vec<Value> {
    tasks_visible(user_id, led_division_id, see_all)
        .await
        .into_iter()
        .map(|task| {
            clean_item(json!({
                "id": task["id"],
                "title": task["title"],
                "label": task["title"],
                "status": task["status"],
                "status_label": task["status_label"],
                "priority": task["priority"],
                "assignee_id": task["assignee_id"],
                "assignee_name": task["assignee_name"],
                "division_id": task["division_id"],
                "division_name": task["division_name"],
                "due_at": task["due_at"],
            }))
        })
        .collect()
}

#[cfg(test)]
mod pagination_tests {
    use super::{clean_metadata, payslip_status_filter, total_pages};
    use serde_json::json;

    #[test]
    fn audit_metadata_null_and_empty_entries_removed() {
        let cleaned = clean_metadata(json!({
            "assignee_id": 2,
            "division_id": null,
            "title": "makN",
            "note": "",
            "anonymous": false,
            "amount": 0,
            "nested": {"office_id": null, "name": "Pusat"},
        }));
        assert_eq!(
            cleaned,
            json!({
                "assignee_id": 2,
                "title": "makN",
                "anonymous": false,
                "amount": 0,
                "nested": {"name": "Pusat"},
            })
        );
    }

    #[test]
    fn total_pages_from_true_total() {
        assert_eq!(total_pages(0, 50), 1);
        assert_eq!(total_pages(1, 50), 1);
        assert_eq!(total_pages(50, 50), 1);
        assert_eq!(total_pages(51, 50), 2);
        assert_eq!(total_pages(123, 50), 3);
        assert_eq!(total_pages(200, 200), 1);
        assert_eq!(total_pages(201, 200), 2);
        assert_eq!(total_pages(10, 0), 10);
    }

    #[test]
    fn payslip_issued_filter_maps_to_published() {
        assert_eq!(payslip_status_filter("issued"), "published");
        assert_eq!(payslip_status_filter("paid"), "paid");
        assert_eq!(payslip_status_filter("draft"), "draft");
    }
}

/// Field integrasi v0.2.3 yang dipilih lewat picker mobile/
/// dashboard. Setter terpisah menjaga signature insert lama dan
/// tetap memakai query builder bawaan Laravel-Rust.
pub async fn set_division_status(id: i64, status: &str) -> u64 {
    db::table("divisions")
        .filter(col("id").eq(id))
        .update(values! { status: status, updated_at: now_string() })
        .await
        .unwrap_or(0)
}

pub async fn set_wfh_owner(id: i64, user_id: i64) -> u64 {
    db::table("wfh_requests")
        .filter(col("id").eq(id))
        .update(values! { user_id: user_id, updated_at: now_string() })
        .await
        .unwrap_or(0)
}

pub async fn set_wfh_office(id: i64, office_id: Option<i64>) -> u64 {
    db::table("wfh_requests")
        .filter(col("id").eq(id))
        .update(values! { office_id: office_id, updated_at: now_string() })
        .await
        .unwrap_or(0)
}

pub async fn set_reimbursement_owner(id: i64, user_id: i64) -> u64 {
    db::table("reimbursements")
        .filter(col("id").eq(id))
        .update(values! { user_id: user_id, updated_at: now_string() })
        .await
        .unwrap_or(0)
}

pub async fn set_reimbursement_payment_method(id: i64, method: &str) -> u64 {
    db::table("reimbursements")
        .filter(col("id").eq(id))
        .update(values! { payment_method: method, updated_at: now_string() })
        .await
        .unwrap_or(0)
}

pub async fn set_asset_location(id: i64, location: &str) -> u64 {
    db::table("assets")
        .filter(col("id").eq(id))
        .update(values! { location: location, updated_at: now_string() })
        .await
        .unwrap_or(0)
}

/// Tambah catatan selesai ke alasan sesi (jejak finish note
/// Android tidak hilang; alasan awal dipertahankan).
pub async fn append_overtime_session_note(id: i64, note: &str) -> u64 {
    #[derive(db::FromRow)]
    struct Row {
        reason: String,
    }
    let Some(row) = db::table("overtime_sessions")
        .select(["reason"])
        .filter(col("id").eq(id))
        .first::<Row>()
        .await
        .ok()
        .flatten()
    else {
        return 0;
    };
    let reason = if row.reason.contains(note) {
        row.reason
    } else {
        format!("{} | Catatan selesai: {note}", row.reason)
    };
    db::table("overtime_sessions")
        .filter(col("id").eq(id))
        .update(values! { reason: reason, updated_at: now_string() })
        .await
        .unwrap_or(0)
}

pub async fn set_overtime_session_plan(
    id: i64,
    planned_date: Option<&str>,
    planned_start_time: Option<&str>,
    planned_end_time: Option<&str>,
    location_note: &str,
) -> u64 {
    db::table("overtime_sessions")
        .filter(col("id").eq(id))
        .update(values! {
            planned_date: planned_date,
            planned_start_time: planned_start_time,
            planned_end_time: planned_end_time,
            location_note: location_note,
            updated_at: now_string(),
        })
        .await
        .unwrap_or(0)
}

pub async fn set_document_division(id: i64, division_id: Option<i64>) -> u64 {
    db::table("employee_documents")
        .filter(col("id").eq(id))
        .update(values! { division_id: division_id, updated_at: now_string() })
        .await
        .unwrap_or(0)
}

pub async fn set_reimbursement_payment_proof(
    id: i64,
    attachment: Option<&AttachmentCols<'_>>,
) -> u64 {
    let (name, path, mime, size) = match attachment {
        Some(item) => (
            Some(item.name),
            Some(item.path),
            Some(item.mime),
            Some(item.size),
        ),
        None => (None, None, None, None),
    };
    db::table("reimbursements")
        .filter(col("id").eq(id))
        .update(values! {
            payment_proof_name: name,
            payment_proof_path: path,
            payment_proof_mime: mime,
            payment_proof_size: size,
            updated_at: now_string(),
        })
        .await
        .unwrap_or(0)
}

pub async fn set_asset_loan_return_attachment(
    id: i64,
    attachment: Option<&AttachmentCols<'_>>,
) -> u64 {
    let (name, path, mime, size) = match attachment {
        Some(item) => (
            Some(item.name),
            Some(item.path),
            Some(item.mime),
            Some(item.size),
        ),
        None => (None, None, None, None),
    };
    db::table("asset_loans")
        .filter(col("id").eq(id))
        .update(values! {
            return_attachment_name: name,
            return_attachment_path: path,
            return_attachment_mime: mime,
            return_attachment_size: size,
            updated_at: now_string(),
        })
        .await
        .unwrap_or(0)
}

/// Transisi status koreksi owner/HR. Handler wajib memeriksa
/// RBAC + transisi sah + audit; repository hanya menulis
/// status dan jejak reviewer agar tidak ada status diam-diam.
pub async fn set_wfh_status_reviewed(id: i64, status: &str, reviewer_id: i64, note: &str) -> u64 {
    let now = now_string();
    db::table("wfh_requests")
        .filter(col("id").eq(id))
        .update(values! {
            status: status,
            reviewed_by: reviewer_id,
            reviewed_at: now.clone(),
            review_note: note,
            updated_at: now,
        })
        .await
        .unwrap_or(0)
}

pub async fn set_reimbursement_status_reviewed(
    id: i64,
    status: &str,
    reviewer_id: i64,
    note: &str,
) -> u64 {
    let now = now_string();
    db::table("reimbursements")
        .filter(col("id").eq(id))
        .update(values! {
            status: status,
            reviewed_by: reviewer_id,
            reviewed_at: now.clone(),
            review_note: note,
            updated_at: now,
        })
        .await
        .unwrap_or(0)
}

/// Status laporan progress tanpa jejak reviewer (status awal
/// in_progress / kembali submitted sesudah revisi). Transisi
/// dinilai (disetujui/ditolak) memakai setter reviewed.
pub async fn set_progress_status(id: i64, status: &str) -> u64 {
    db::table("task_progress_reports")
        .filter(col("id").eq(id))
        .update(values! { status: status, updated_at: now_string() })
        .await
        .unwrap_or(0)
}

pub async fn set_progress_status_reviewed(
    id: i64,
    status: &str,
    reviewer_id: i64,
    note: &str,
) -> u64 {
    let now = now_string();
    db::table("task_progress_reports")
        .filter(col("id").eq(id))
        .update(values! {
            status: status,
            reviewed_by: reviewer_id,
            reviewed_at: now.clone(),
            review_note: note,
            updated_at: now,
        })
        .await
        .unwrap_or(0)
}

pub async fn pay_reimbursement_at(id: i64, payer_id: i64, note: &str, paid_at: &str) -> u64 {
    db::table("reimbursements")
        .filter(col("id").eq(id) & col("status").eq("disetujui"))
        .update(values! {
            status: "paid",
            paid_at: paid_at,
            paid_by: payer_id,
            payment_note: note,
            updated_at: now_string(),
        })
        .await
        .unwrap_or(0)
}

pub async fn set_payslip_paid(id: i64, pay_date: Option<&str>) -> u64 {
    let now = now_string();
    // pay_date absen tidak menghapus tanggal bayar lama.
    match pay_date {
        Some(pay_date) => db::table("payslips")
            .filter(col("id").eq(id) & col("status").is_in(["published", "paid"]))
            .update(values! {
                status: "paid",
                pay_date: pay_date,
                published_at: now.clone(),
                updated_at: now,
            })
            .await
            .unwrap_or(0),
        None => db::table("payslips")
            .filter(col("id").eq(id) & col("status").is_in(["published", "paid"]))
            .update(values! {
                status: "paid",
                published_at: now.clone(),
                updated_at: now,
            })
            .await
            .unwrap_or(0),
    }
}

pub async fn append_asset_loan_return_note(id: i64, note: &str) -> u64 {
    if note.trim().is_empty() {
        return 1;
    }
    #[derive(db::FromRow)]
    struct Row {
        notes: String,
    }
    let current = db::table("asset_loans")
        .select(["notes"])
        .filter(col("id").eq(id))
        .first::<Row>()
        .await
        .ok()
        .flatten()
        .map(|row| row.notes)
        .unwrap_or_default();
    let combined = if current.trim().is_empty() {
        format!("Pengembalian: {}", note.trim())
    } else {
        format!("{current}\nPengembalian: {}", note.trim())
    };
    db::table("asset_loans")
        .filter(col("id").eq(id))
        .update(values! { notes: combined, updated_at: now_string() })
        .await
        .unwrap_or(0)
}
