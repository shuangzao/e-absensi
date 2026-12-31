//! Repository presenter pengajuan ganti wajah (JOIN nama pegawai).

use laravel::db::{self, col};
use serde_json::{Value, json};

#[derive(db::FromRow)]
struct FaceChangeRow {
    id: i64,
    user_id: i64,
    employee_name: String,
    dimension: i64,
    mode: String,
    template_version: i64,
    selfie_hash: Option<String>,
    status: String,
    reviewed_by: Option<i64>,
    reviewed_at: Option<String>,
    review_note: Option<String>,
    created_at: Option<String>,
}

impl FaceChangeRow {
    fn into_json(self) -> Value {
        json!({
            "id": self.id,
            "kind": "face-change",
            "user_id": self.user_id,
            "employee_name": self.employee_name,
            "dimension": self.dimension,
            "mode": self.mode,
            "template_version": self.template_version,
            "selfie_hash": self.selfie_hash,
            "status": self.status,
            "reviewed_by": self.reviewed_by,
            "reviewed_at": self.reviewed_at,
            "review_note": self.review_note,
            "created_at": self.created_at,
        })
    }
}

pub fn face_change_query() -> db::Builder {
    db::table("face_change_requests as f")
        .select([
            "f.id as id", "f.user_id as user_id",
            "u.name as employee_name", "f.dimension as dimension",
            "f.mode as mode",
            "f.template_version as template_version",
            "f.selfie_hash as selfie_hash", "f.status as status",
            "f.reviewed_by as reviewed_by",
            "f.reviewed_at as reviewed_at",
            "f.review_note as review_note",
            "f.created_at as created_at",
        ])
        .join("users as u", col("u.id").eq(col("f.user_id")))
}

pub async fn face_changes_from(query: db::Builder) -> Vec<Value> {
    query
        .get::<FaceChangeRow>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(FaceChangeRow::into_json)
        .collect()
}

pub async fn face_change_json(id: i64) -> Value {
    face_change_query()
        .filter(col("f.id").eq(id))
        .first::<FaceChangeRow>()
        .await
        .ok()
        .flatten()
        .map(FaceChangeRow::into_json)
        .unwrap_or_else(|| json!(null))
}

/// Pengajuan pending (hanya admin yang berhak; pemanggil menjaga).
pub async fn pending_face_changes() -> Vec<Value> {
    face_changes_from(
        face_change_query()
            .filter(col("f.status").eq("pending"))
            .order_by(col("f.id").desc())
            .limit(100),
    )
    .await
}

pub async fn face_changes_pending_first() -> Vec<Value> {
    face_changes_from(
        face_change_query()
            .in_order_of("f.status", ["pending"])
            .order_by(col("f.id").desc())
            .limit(100),
    )
    .await
}
