//! Repository pengguna + token sesi: presenter JSON pengguna (satu
//! query JOIN untuk satuan maupun daftar), ikatan perangkat, token
//! Bearer, nomor pegawai, dan pencarian login.

use laravel::db::{self, col, values};
use serde_json::{json, Value};

use super::now_string;
use crate::domain::rbac::Role;
use crate::models::{FaceTemplate, Token, User};
use crate::services::{auth as authsvc, clock, files};

// ---------- Presenter JSON pengguna ----------

#[derive(db::FromRow)]
struct UserRow {
    id: i64,
    name: String,
    username: String,
    email: Option<String>,
    role: String,
    position: String,
    office_id: Option<i64>,
    shift_id: Option<i64>,
    base_salary: i64,
    device_id: Option<String>,
    device_flagged: i64,
    face_template_id: Option<i64>,
    supervisor_id: Option<i64>,
    subordinate_count: Option<i64>,
    pin_hash: Option<String>,
    pending_face_change_count: Option<i64>,
    employee_number: Option<String>,
    avatar_path: Option<String>,
    phone: String,
    address: String,
    division: String,
    division_id: Option<i64>,
    division_name: Option<String>,
    sup_id: Option<i64>,
    sup_name: Option<String>,
    sup_username: Option<String>,
    sup_position: Option<String>,
    sup_role: Option<String>,
    sup_employee_number: Option<String>,
    sup_avatar_path: Option<String>,
    office_name: Option<String>,
    shift_name: Option<String>,
    account_status: String,
    registration_reviewed_at: Option<String>,
    registration_review_note: Option<String>,
}

impl UserRow {
    fn into_json(self) -> Value {
        let subordinate_count = self.subordinate_count.unwrap_or(0);
        let supervisor = match self.sup_id {
            Some(id) => json!({
                "id": id,
                "name": self.sup_name,
                "username": self.sup_username,
                "position": self.sup_position,
                "role": self.sup_role,
                "employee_number": self.sup_employee_number,
                "avatar_url": files::url_of("avatars", self.sup_avatar_path.as_deref())
            }),
            None => json!(null),
        };
        json!({
            "id": self.id, "name": self.name,
            "username": self.username, "email": self.email,
            "role": self.role.clone(), "position": self.position,
            "office_id": self.office_id, "shift_id": self.shift_id,
            "base_salary": self.base_salary,
            "device_bound": self.device_id.is_some(),
            "device_flagged": self.device_flagged == 1,
            "face_enrolled": self.face_template_id.is_some(),
            "supervisor_id": self.supervisor_id,
            "subordinate_count": subordinate_count,
            "is_supervisor": subordinate_count > 0
                || Role::parse(&self.role).can_approve(),
            "role_canonical": Role::parse(&self.role).as_str(),
            "permissions": Role::parse(&self.role).permissions(),
            "face_pin_set": self.pin_hash.is_some(),
            "pending_face_change": self.pending_face_change_count.unwrap_or(0) > 0,
            "employee_number": self.employee_number,
            "avatar_url": files::url_of("avatars", self.avatar_path.as_deref()),
            "phone": self.phone,
            "address": self.address,
            "division": self.division_name.clone().unwrap_or_else(|| self.division.clone()),
            "division_id": self.division_id,
            "division_name": self.division_name,
            "supervisor_name": supervisor["name"].clone(),
            "supervisor": supervisor,
            "office_name": self.office_name,
            "shift_name": self.shift_name,
            "account_status": self.account_status,
            "registration_reviewed_at": self.registration_reviewed_at,
            "registration_review_note": self.registration_review_note
        })
    }
}

/// Query presenter pengguna: JOIN wajah/atasan/kantor/shift +
/// subquery hitung bawahan dan pengajuan ganti wajah pending,
/// semua lewat query builder bawaan (join + db::sub).
fn user_query() -> db::Builder {
    let subordinates = db::table("users")
        .select(("supervisor_id", col("*").count().alias("cnt")))
        .filter(col("supervisor_id").is_not_null())
        .group_by(["supervisor_id"]);
    let pending_face = db::table("face_change_requests")
        .select(("user_id", col("*").count().alias("cnt")))
        .filter(col("status").eq("pending"))
        .group_by(["user_id"]);
    db::table("users as u")
        .select([
            "u.id as id",
            "u.name as name",
            "u.username as username",
            "u.email as email",
            "u.role as role",
            "u.position as position",
            "u.office_id as office_id",
            "u.shift_id as shift_id",
            "u.base_salary as base_salary",
            "u.device_id as device_id",
            "u.device_flagged as device_flagged",
            "ft.id as face_template_id",
            "u.supervisor_id as supervisor_id",
            "sub.cnt as subordinate_count",
            "ft.pin_hash as pin_hash",
            "pfc.cnt as pending_face_change_count",
            "u.employee_number as employee_number",
            "u.avatar_path as avatar_path",
            "u.phone as phone",
            "u.address as address",
            "u.division as division",
            "u.division_id as division_id",
            "div.name as division_name",
            "sup.id as sup_id",
            "sup.name as sup_name",
            "sup.username as sup_username",
            "sup.position as sup_position",
            "sup.role as sup_role",
            "sup.employee_number as sup_employee_number",
            "sup.avatar_path as sup_avatar_path",
            "o.name as office_name",
            "s.name as shift_name",
            "u.account_status as account_status",
            "u.registration_reviewed_at as registration_reviewed_at",
            "u.registration_review_note as registration_review_note",
        ])
        .left_join("face_templates as ft", col("ft.user_id").eq(col("u.id")))
        .left_join(
            db::sub(subordinates, "sub"),
            col("sub.supervisor_id").eq(col("u.id")),
        )
        .left_join(
            db::sub(pending_face, "pfc"),
            col("pfc.user_id").eq(col("u.id")),
        )
        .left_join("users as sup", col("sup.id").eq(col("u.supervisor_id")))
        .left_join("divisions as div", col("div.id").eq(col("u.division_id")))
        .left_join("offices as o", col("o.id").eq(col("u.office_id")))
        .left_join("shifts as s", col("s.id").eq(col("u.shift_id")))
}

pub async fn user_json(id: i64) -> Value {
    // Query dulu: nomor pegawai hampir selalu sudah ada, jadi
    // ensure_employee_number (query tambahan) hanya jalan bila
    // memang kosong — bukan di setiap request.
    let mut user = user_query()
        .filter(col("u.id").eq(id))
        .first::<UserRow>()
        .await
        .ok()
        .flatten()
        .map(UserRow::into_json)
        .unwrap_or_else(|| json!(null));
    if user["id"].as_i64().is_some()
        && user["account_status"].as_str() == Some("approved")
        && user["employee_number"]
            .as_str()
            .is_none_or(|v| v.trim().is_empty())
    {
        user["employee_number"] = json!(ensure_employee_number(id).await);
    }
    user
}

/// Semua pengguna dalam satu query. `order` hanya dari daftar putih
/// internal (bukan masukan pengguna).
pub async fn users_json(order: &str) -> Vec<Value> {
    backfill_employee_numbers().await;
    let query = match order {
        "name" => user_query().order_by(col("u.name").asc()),
        _ => user_query()
            .order_by(col("u.role").desc())
            .order_by(col("u.name").asc()),
    };
    query
        .get::<UserRow>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(UserRow::into_json)
        .collect()
}

/// Buang gaji pokok dari JSON pengguna untuk batas non-admin:
/// nominal gaji hanya slip unlock wajah+PIN / panel owner-HR.
pub fn strip_base_salary(mut user: Value) -> Value {
    if let Some(obj) = user.as_object_mut() {
        obj.remove("base_salary");
    }
    user
}

pub async fn user_name(id: i64) -> String {
    User::query()
        .filter(User::id.eq(id))
        .value(User::name)
        .await
        .ok()
        .flatten()
        .unwrap_or_default()
}

pub async fn user_exists(id: i64) -> bool {
    User::query()
        .filter(User::id.eq(id))
        .exists()
        .await
        .unwrap_or(false)
}

/// Id semua pengguna approved (broadcast admin; pendaftar
/// pending/ditolak tidak menerima broadcast).
pub async fn all_user_ids() -> Vec<i64> {
    User::query()
        .filter(User::account_status.eq("approved"))
        .order_by(User::id)
        .pluck(User::id)
        .await
        .unwrap_or_default()
}

/// Ganti hash kata sandi (upgrade KDF transparan saat login).
pub async fn set_password_hash(user_id: i64, password_hash: &str) {
    let _ = db::table("users")
        .filter(col("id").eq(user_id))
        .update(values! {
            password_hash: password_hash,
            updated_at: now_string(),
        })
        .await;
}

pub async fn base_salary_of(user_id: i64) -> Option<i64> {
    User::query()
        .filter(User::id.eq(user_id))
        .value(User::base_salary)
        .await
        .ok()
        .flatten()
}

/// Id pengguna menurut kolom unik (`google_sub`/`email`, internal).
pub async fn user_id_by_google_sub(sub: &str) -> Option<i64> {
    User::query()
        .filter(User::google_sub.eq(sub))
        .value(User::id)
        .await
        .ok()
        .flatten()
}

pub async fn user_id_by_email(email: &str) -> Option<i64> {
    User::query()
        .filter(User::email.eq(email))
        .value(User::id)
        .await
        .ok()
        .flatten()
}

/// Username yang sudah dipakai dengan awalan sama, satu query.
pub async fn usernames_with_prefix(base: &str) -> Vec<String> {
    User::query()
        .filter(User::username.like(format!("{base}%")))
        .pluck(User::username)
        .await
        .unwrap_or_default()
}

/// Pengguna untuk login menurut username ATAU email:
/// (id, password_hash, role).
pub async fn find_login_user(ident: &str) -> Option<(i64, String, String)> {
    #[derive(db::FromRow)]
    struct Row {
        id: i64,
        password_hash: String,
        role: String,
    }
    db::table("users")
        .select(["id", "password_hash", "role"])
        .filter(col("username").eq(ident) | col("email").eq(ident))
        .first::<Row>()
        .await
        .ok()
        .flatten()
        .map(|r| (r.id, r.password_hash, r.role))
}

// ---------- Tulis pengguna ----------

pub struct NewUser<'a> {
    pub name: &'a str,
    pub username: &'a str,
    pub email: Option<&'a str>,
    pub password_hash: &'a str,
    pub google_sub: Option<&'a str>,
    pub role: &'a str,
    pub position: &'a str,
    pub phone: &'a str,
    pub address: &'a str,
    pub division: &'a str,
    pub office_id: Option<i64>,
    pub shift_id: Option<i64>,
    pub base_salary: i64,
    pub account_status: &'a str,
}

/// Sisipkan pengguna baru; None bila gagal (username/email dipakai).
pub async fn insert_user(item: &NewUser<'_>) -> Option<i64> {
    let now = now_string();
    db::table("users")
        .insert_get_id(
            values! {
                name: item.name,
                username: item.username,
                email: item.email,
                password_hash: item.password_hash,
                google_sub: item.google_sub,
                role: item.role,
                position: item.position,
                phone: item.phone,
                address: item.address,
                division: item.division,
                office_id: item.office_id,
                shift_id: item.shift_id,
                base_salary: item.base_salary,
                account_status: item.account_status,
                created_at: now.clone(),
                updated_at: now,
            },
            "id",
        )
        .await
        .ok()
}

/// Tautkan akun Google ke pengguna yang sudah ada.
pub async fn link_google_account(id: i64, sub: &str, email: &str) {
    let _ = db::table("users")
        .filter(col("id").eq(id))
        .update(values! {
            google_sub: sub,
            email: email,
            updated_at: now_string(),
        })
        .await;
}

/// Ubah profil sendiri (name/phone/address sudah divalidasi handler).
pub async fn update_profile(id: i64, name: &str, phone: &str, address: &str) {
    let _ = db::table("users")
        .filter(col("id").eq(id))
        .update(values! {
            name: name,
            phone: phone,
            address: address,
            updated_at: now_string(),
        })
        .await;
}

pub async fn avatar_path_of(id: i64) -> Option<String> {
    User::query()
        .filter(User::id.eq(id))
        .value(User::avatar_path)
        .await
        .ok()
        .flatten()
        .flatten()
}

pub async fn set_avatar_path(id: i64, filename: &str) {
    let _ = db::table("users")
        .filter(col("id").eq(id))
        .update(values! {
            avatar_path: filename,
            updated_at: now_string(),
        })
        .await;
}

pub struct EmployeeUpdate<'a> {
    pub name: &'a str,
    pub position: &'a str,
    pub role: &'a str,
    pub office_id: Option<i64>,
    pub shift_id: Option<i64>,
    pub base_salary: i64,
    pub supervisor_id: Option<i64>,
    pub division: &'a str,
    pub division_id: Option<i64>,
    pub phone: &'a str,
    pub address: &'a str,
}

pub async fn update_employee(id: i64, item: &EmployeeUpdate<'_>) {
    let _ = db::table("users")
        .filter(col("id").eq(id))
        .update(values! {
            name: item.name,
            position: item.position,
            role: item.role,
            office_id: item.office_id,
            shift_id: item.shift_id,
            base_salary: item.base_salary,
            supervisor_id: item.supervisor_id,
            division: item.division,
            division_id: item.division_id,
            phone: item.phone,
            address: item.address,
            updated_at: now_string(),
        })
        .await;
}

/// Siklus rantai atasan: true bila `employee_id` muncul di rantai
/// atasan `supervisor_id` (termasuk dirinya).
pub async fn supervisor_chain_contains(supervisor_id: i64, employee_id: i64) -> bool {
    // Kompleks: CTE rekursif rantai supervisor tidak bisa dinyatakan
    // query builder bawaan; jalur raw bawaan framework (db::query!)
    // dengan binding terparameterisasi.
    db::query!(
        "WITH RECURSIVE chain(id, supervisor_id, depth) AS (
           SELECT id, supervisor_id, 0 FROM users WHERE id = {supervisor_id}
           UNION ALL
           SELECT u.id, u.supervisor_id, chain.depth + 1
           FROM users u JOIN chain ON u.id = chain.supervisor_id
           WHERE chain.depth < 100
         )
         SELECT COUNT(*) FROM chain WHERE id = {employee_id}"
    )
    .scalar::<i64>()
    .await
    .ok()
    .flatten()
    .is_some_and(|n| n > 0)
}

/// Reset ikatan perangkat oleh admin.
pub async fn reset_device(id: i64) {
    let _ = db::table("users")
        .filter(col("id").eq(id))
        .update(values! {
            device_id: Option::<String>::None,
            device_bound_at: Option::<String>::None,
            device_flagged: 0i64,
            updated_at: now_string(),
        })
        .await;
}

// ---------- Ikatan perangkat (anti titip absen) ----------

/// Perangkat terikat pengguna (None = pengguna tidak ditemukan,
/// Some(None) = belum terikat).
pub async fn bound_device(user_id: i64) -> Option<Option<String>> {
    User::query()
        .filter(User::id.eq(user_id))
        .value(User::device_id)
        .await
        .ok()
        .flatten()
}

/// Tandai perangkat asing.
pub async fn flag_device(user_id: i64) {
    let _ = db::table("users")
        .filter(col("id").eq(user_id))
        .update(values! {
            device_flagged: 1i64,
            updated_at: now_string(),
        })
        .await;
}

/// Ikat perangkat pertama pengguna.
pub async fn bind_device(user_id: i64, device: &str) {
    let now = now_string();
    let _ = db::table("users")
        .filter(col("id").eq(user_id))
        .update(values! {
            device_id: device,
            device_bound_at: now.clone(),
            updated_at: now,
        })
        .await;
}

// ---------- Token sesi ----------

/// Terbitkan token Bearer acak 256-bit; yang disimpan hanya
/// hash-nya, kedaluwarsa 30 hari.
pub async fn issue_token(user_id: i64, device: Option<&str>) -> String {
    let token = authsvc::random_token();
    let now = now_string();
    let expires = clock::format_unix_utc(clock::now_unix() + 30 * 24 * 3600);
    let _ = db::table("tokens")
        .insert(values! {
            token_hash: authsvc::sha256_hex(&token),
            user_id: user_id,
            device_id: device,
            expires_at: expires,
            created_at: now.clone(),
            updated_at: now,
        })
        .await;
    token
}

pub async fn delete_token(token: &str) {
    let _ = Token::query()
        .filter(Token::token_hash.eq(authsvc::sha256_hex(token.trim())))
        .delete()
        .await;
}

/// Pengguna pemilik token Bearer yang belum kedaluwarsa, sebagai
/// JSON ringkas untuk guard auth.
pub async fn user_by_token(token: &str) -> Option<Value> {
    let hash = authsvc::sha256_hex(token);
    #[derive(db::FromRow)]
    struct Row {
        id: i64,
        name: String,
        username: String,
        email: Option<String>,
        role: String,
        position: String,
        office_id: Option<i64>,
        shift_id: Option<i64>,
        base_salary: i64,
        device_id: Option<String>,
        device_flagged: i64,
        supervisor_id: Option<i64>,
        employee_number: Option<String>,
        avatar_path: Option<String>,
        phone: String,
        address: String,
        division: String,
        division_id: Option<i64>,
        division_name: Option<String>,
        account_status: String,
        last_seen_at: Option<String>,
    }
    let now = now_string();
    let row = db::table("tokens as t")
        .select([
            "u.id as id",
            "u.name as name",
            "u.username as username",
            "u.email as email",
            "u.role as role",
            "u.position as position",
            "u.office_id as office_id",
            "u.shift_id as shift_id",
            "u.base_salary as base_salary",
            "u.device_id as device_id",
            "u.device_flagged as device_flagged",
            "u.supervisor_id as supervisor_id",
            "u.employee_number as employee_number",
            "u.avatar_path as avatar_path",
            "u.phone as phone",
            "u.address as address",
            "u.division as division",
            "u.division_id as division_id",
            "div.name as division_name",
            "u.account_status as account_status",
            "t.last_seen_at as last_seen_at",
        ])
        .join("users as u", col("u.id").eq(col("t.user_id")))
        .left_join("divisions as div", col("div.id").eq(col("u.division_id")))
        .filter(
            col("t.token_hash").eq(hash.clone())
                & col("t.revoked_at").is_null()
                & col("u.account_status").eq("approved")
                & (col("t.expires_at").is_null() | col("t.expires_at").gt(now)),
        )
        .first::<Row>()
        .await
        .ok()
        .flatten()?;
    let subordinate_count = User::query()
        .filter(User::supervisor_id.eq(row.id))
        .count()
        .await
        .unwrap_or(0) as i64;
    let mut user = json!({
        "id": row.id, "name": row.name,
        "username": row.username, "email": row.email,
        "role": row.role.clone(), "position": row.position,
        "office_id": row.office_id, "shift_id": row.shift_id,
        "base_salary": row.base_salary,
        "device_bound": row.device_id.is_some(),
        "device_flagged": row.device_flagged == 1,
        "supervisor_id": row.supervisor_id,
        "subordinate_count": subordinate_count,
        "is_supervisor": subordinate_count > 0
            || Role::parse(&row.role).can_approve(),
        "role_canonical": Role::parse(&row.role).as_str(),
        "permissions": Role::parse(&row.role).permissions(),
        "employee_number": row.employee_number,
        "avatar_url": files::url_of("avatars", row.avatar_path.as_deref()),
        "phone": row.phone,
        "address": row.address,
        "division": row.division_name.clone().unwrap_or_else(|| row.division.clone()),
        "division_id": row.division_id,
        "division_name": row.division_name,
        "account_status": row.account_status
    });
    // last_seen sesi diperbarui paling sering 5 menit sekali agar
    // guard auth tidak menulis di setiap request.
    let stale_before = clock::format_unix_utc(clock::now_unix() - 300);
    if row
        .last_seen_at
        .as_deref()
        .is_none_or(|v| v < stale_before.as_str())
    {
        super::v020::touch_token(&hash).await;
    }
    // Akun yang dibuat sebelum nomor pegawai ada (atau lewat jalur
    // lain) dilengkapi di sini agar JSON pengguna selalu utuh.
    if user["employee_number"]
        .as_str()
        .is_none_or(|v| v.trim().is_empty())
    {
        user["employee_number"] = json!(ensure_employee_number(row.id).await);
    }
    Some(user)
}

// ---------- Nomor pegawai ----------

/// Nomor pegawai standar `EMP-YYYY-NNNN`: YYYY tahun akun dibuat,
/// NNNN urutan per tahun. Mengembalikan nomor yang tersimpan
/// (yang sudah ada tidak pernah diubah).
pub async fn ensure_employee_number(user_id: i64) -> Option<String> {
    #[derive(db::FromRow)]
    struct Row {
        employee_number: Option<String>,
        created_at: Option<String>,
    }
    let row = db::table("users")
        .select(["employee_number", "created_at"])
        .filter(col("id").eq(user_id))
        .first::<Row>()
        .await
        .ok()
        .flatten()?;
    if let Some(number) = row.employee_number.filter(|v| !v.trim().is_empty()) {
        return Some(number);
    }
    let year = row
        .created_at
        .as_deref()
        .and_then(|v| v.get(..4))
        .filter(|y| y.chars().all(|ch| ch.is_ascii_digit()))
        .map(str::to_string)
        .unwrap_or_else(|| clock::now_wib().0[..4].to_string());
    // Indeks unik menjaga tabrakan antar proses; coba ulang dengan
    // urutan berikutnya bila nomor yang dihitung sudah diambil.
    for _ in 0..50 {
        let prefix = format!("EMP-{year}-");
        let existing: Vec<Option<String>> = User::query()
            .filter(User::employee_number.like(format!("{prefix}%")))
            .pluck(User::employee_number)
            .await
            .unwrap_or_default();
        let max_seq = existing
            .iter()
            .flatten()
            .filter_map(|n| n.get(9..).and_then(|s| s.parse::<i64>().ok()))
            .max()
            .unwrap_or(0);
        let candidate = format!("{prefix}{:04}", max_seq + 1);
        let updated = db::table("users")
            .filter(
                col("id").eq(user_id)
                    & (col("employee_number").is_null() | col("employee_number").eq("")),
            )
            .update(values! { employee_number: candidate.clone() })
            .await;
        match updated {
            Ok(1) => return Some(candidate),
            Ok(_) => {
                // Sudah diisi proses lain; baca yang tersimpan.
                return User::query()
                    .filter(User::id.eq(user_id))
                    .value(User::employee_number)
                    .await
                    .ok()
                    .flatten()
                    .flatten();
            }
            Err(_) => continue,
        }
    }
    None
}

pub async fn backfill_employee_numbers() {
    // Jalur cepat: tidak ada yang kosong -> satu query EXISTS,
    // bukan memindai daftar id di setiap pemanggilan daftar user.
    let missing = User::query()
        .filter(
            User::account_status.eq("approved")
                & (User::employee_number.is_null() | User::employee_number.eq("")),
        )
        .exists()
        .await
        .unwrap_or(false);
    if !missing {
        return;
    }
    let ids: Vec<i64> = User::query()
        .filter(
            User::account_status.eq("approved")
                & (User::employee_number.is_null() | User::employee_number.eq("")),
        )
        .order_by(User::id)
        .pluck(User::id)
        .await
        .unwrap_or_default();
    for id in ids {
        ensure_employee_number(id).await;
    }
}

/// Wajah terdaftar pengguna ini?
pub async fn face_enrolled(user_id: i64) -> bool {
    FaceTemplate::query()
        .filter(FaceTemplate::user_id.eq(user_id))
        .exists()
        .await
        .unwrap_or(false)
}

/// Penerima notifikasi approval: atasan langsung pemilik + semua
/// admin (kecuali pemilik sendiri). `admin_only` untuk ganti wajah.
pub async fn approver_ids(owner_id: i64, admin_only: bool) -> Vec<i64> {
    let supervisor = if admin_only {
        None
    } else {
        User::query()
            .filter(User::id.eq(owner_id))
            .value(User::supervisor_id)
            .await
            .ok()
            .flatten()
            .flatten()
    };
    let mut query =
        User::query().filter(User::id.ne(owner_id) & User::account_status.eq("approved"));
    query = match supervisor {
        Some(supervisor_id) => query.filter(
            User::role.eq("admin")
                | User::role.eq("owner")
                | User::role.eq("hr")
                | User::id.eq(supervisor_id),
        ),
        None => query.filter(User::role.eq("admin") | User::role.eq("owner") | User::role.eq("hr")),
    };
    query.pluck(User::id).await.unwrap_or_default()
}

/// Upsert admin awal dari env (rotasi kata sandi = ganti env +
/// restart). Kantor/shift bawaan = baris pertama.
pub async fn upsert_admin(
    username: &str,
    password_hash: &str,
    office_id: Option<i64>,
    shift_id: Option<i64>,
    base_salary: i64,
) {
    let now = now_string();
    let _ = db::table("users")
        .upsert(
            values! {
                name: "Administrator",
                username: username,
                password_hash: password_hash,
                role: "admin",
                position: "Administrator",
                office_id: office_id,
                shift_id: shift_id,
                base_salary: base_salary,
                account_status: "approved",
                created_at: now.clone(),
                updated_at: now.clone(),
            },
            ["username"],
            values! {
                password_hash: db::excluded("password_hash"),
                role: "admin",
                account_status: "approved",
                updated_at: now,
            },
        )
        .await;
}

// ---------- Persetujuan pendaftaran ----------

/// Status akun (approved/pending/rejected); tidak ditemukan
/// diperlakukan pending agar gerbang login tertutup.
pub async fn account_status_of(user_id: i64) -> String {
    User::query()
        .filter(User::id.eq(user_id))
        .value(User::account_status)
        .await
        .ok()
        .flatten()
        .unwrap_or_else(|| "pending".to_string())
}

/// Admin approved penerima notifikasi pendaftaran baru.
pub async fn approved_admin_ids() -> Vec<i64> {
    User::query()
        .filter(
            (User::role.eq("admin") | User::role.eq("owner") | User::role.eq("hr"))
                & User::account_status.eq("approved"),
        )
        .order_by(User::id)
        .pluck(User::id)
        .await
        .unwrap_or_default()
}

/// Jumlah pendaftar menunggu persetujuan (dashboard admin).
pub async fn pending_registrations_count() -> i64 {
    User::query()
        .filter(User::account_status.eq("pending"))
        .count()
        .await
        .unwrap_or(0) as i64
}

/// Putuskan pendaftaran pending (hanya pending yang berubah);
/// ditolak = semua token sesi dicabut. True bila terputuskan.
pub async fn decide_registration(id: i64, approve: bool, admin_id: i64, note: &str) -> bool {
    let status = if approve { "approved" } else { "rejected" };
    let now = now_string();
    let updated = db::table("users")
        .filter(col("id").eq(id) & col("account_status").eq("pending"))
        .update(values! {
            account_status: status,
            registration_reviewed_by: admin_id,
            registration_reviewed_at: now.clone(),
            registration_review_note: note,
            updated_at: now,
        })
        .await
        .unwrap_or(0);
    if updated == 0 {
        return false;
    }
    if approve {
        ensure_employee_number(id).await;
    } else {
        let _ = Token::query().filter(Token::user_id.eq(id)).delete().await;
    }
    true
}
