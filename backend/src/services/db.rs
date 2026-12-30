use rusqlite::{Connection, params};
use std::path::PathBuf;
use std::sync::Mutex;

pub fn db_path() -> PathBuf {
    std::env::var("EABSENSI_DB")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("data/e-absensi.sqlite"))
}

pub fn selfie_dir() -> PathBuf {
    std::env::var("EABSENSI_SELFIE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("data/selfies"))
}

pub fn conn() -> Connection {
    let path = db_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let c = Connection::open(&path).expect("buka database");
    let _ = c.execute_batch(
        "PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA foreign_keys=ON; PRAGMA busy_timeout=5000;",
    );
    c
}

static INIT: Mutex<bool> = Mutex::new(false);

/// Skema runtime (cermin database/migrations) + seed kantor/shift bawaan.
/// Idempoten: aman dijalankan tiap boot di atas database yang sudah ada.
pub fn init() {
    let mut done = INIT.lock().unwrap();
    if *done {
        return;
    }
    *done = true;
    let _ = std::fs::create_dir_all(selfie_dir());
    let c = conn();
    c.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS offices(
          id INTEGER PRIMARY KEY AUTOINCREMENT,
          name TEXT NOT NULL UNIQUE,
          address TEXT NOT NULL DEFAULT '',
          latitude REAL NOT NULL,
          longitude REAL NOT NULL,
          radius_m INTEGER NOT NULL DEFAULT 200,
          created_at TEXT, updated_at TEXT
        );
        CREATE TABLE IF NOT EXISTS shifts(
          id INTEGER PRIMARY KEY AUTOINCREMENT,
          name TEXT NOT NULL UNIQUE,
          start_time TEXT NOT NULL,
          end_time TEXT NOT NULL,
          late_tolerance_minutes INTEGER NOT NULL DEFAULT 15,
          break_start_time TEXT NOT NULL DEFAULT '12:00',
          break_end_time TEXT NOT NULL DEFAULT '13:00',
          break_duration_minutes INTEGER NOT NULL DEFAULT 60,
          created_at TEXT, updated_at TEXT
        );
        CREATE TABLE IF NOT EXISTS users(
          id INTEGER PRIMARY KEY AUTOINCREMENT,
          name TEXT NOT NULL,
          username TEXT NOT NULL UNIQUE,
          email TEXT,
          password_hash TEXT NOT NULL,
          google_sub TEXT,
          role TEXT NOT NULL DEFAULT 'karyawan',
          position TEXT NOT NULL DEFAULT 'Karyawan',
          office_id INTEGER REFERENCES offices(id),
          shift_id INTEGER REFERENCES shifts(id),
          base_salary INTEGER NOT NULL DEFAULT 5000000,
          device_id TEXT,
          device_bound_at TEXT,
          device_flagged INTEGER NOT NULL DEFAULT 0,
          created_at TEXT NOT NULL DEFAULT (datetime('now')),
          updated_at TEXT
        );
        CREATE UNIQUE INDEX IF NOT EXISTS users_email_unique ON users(email) WHERE email IS NOT NULL;
        CREATE UNIQUE INDEX IF NOT EXISTS users_google_sub_unique ON users(google_sub) WHERE google_sub IS NOT NULL;
        CREATE TABLE IF NOT EXISTS tokens(
          token_hash TEXT PRIMARY KEY,
          user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
          device_id TEXT,
          expires_at TEXT,
          created_at TEXT NOT NULL DEFAULT (datetime('now')),
          updated_at TEXT
        );
        CREATE TABLE IF NOT EXISTS attendances(
          id INTEGER PRIMARY KEY AUTOINCREMENT,
          user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
          office_id INTEGER NOT NULL REFERENCES offices(id),
          shift_id INTEGER,
          date TEXT NOT NULL,
          check_in_at TEXT, check_out_at TEXT,
          check_in_lat REAL, check_in_lng REAL, check_in_distance_m REAL,
          check_out_lat REAL, check_out_lng REAL, check_out_distance_m REAL,
          status TEXT NOT NULL DEFAULT 'hadir',
          late_minutes INTEGER NOT NULL DEFAULT 0,
          work_minutes INTEGER NOT NULL DEFAULT 0,
          selfie_in_path TEXT, selfie_in_hash TEXT,
          selfie_out_path TEXT, selfie_out_hash TEXT,
          break_start_at TEXT, break_end_at TEXT,
          break_minutes INTEGER NOT NULL DEFAULT 0,
          device_id TEXT,
          face_score REAL,
          face_verified INTEGER NOT NULL DEFAULT 0,
          created_at TEXT NOT NULL DEFAULT (datetime('now')),
          updated_at TEXT,
          UNIQUE(user_id, date)
        );
        CREATE TABLE IF NOT EXISTS leave_requests(
          id INTEGER PRIMARY KEY AUTOINCREMENT,
          user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
          type TEXT NOT NULL,
          start_date TEXT NOT NULL,
          end_date TEXT NOT NULL,
          reason TEXT NOT NULL DEFAULT '',
          status TEXT NOT NULL DEFAULT 'pending',
          reviewed_by INTEGER, reviewed_at TEXT, review_note TEXT,
          created_at TEXT NOT NULL DEFAULT (datetime('now')),
          updated_at TEXT
        );
        CREATE TABLE IF NOT EXISTS overtimes(
          id INTEGER PRIMARY KEY AUTOINCREMENT,
          user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
          date TEXT NOT NULL,
          start_time TEXT NOT NULL,
          end_time TEXT NOT NULL,
          hours REAL NOT NULL DEFAULT 0,
          reason TEXT NOT NULL DEFAULT '',
          status TEXT NOT NULL DEFAULT 'pending',
          amount INTEGER NOT NULL DEFAULT 0,
          reviewed_by INTEGER, reviewed_at TEXT, review_note TEXT,
          created_at TEXT NOT NULL DEFAULT (datetime('now')),
          updated_at TEXT
        );
        CREATE TABLE IF NOT EXISTS notifications(
          id INTEGER PRIMARY KEY AUTOINCREMENT,
          user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
          title TEXT NOT NULL,
          body TEXT NOT NULL DEFAULT '',
          type TEXT NOT NULL DEFAULT 'info',
          is_read INTEGER NOT NULL DEFAULT 0,
          created_at TEXT NOT NULL DEFAULT (datetime('now')),
          updated_at TEXT
        );
        CREATE TABLE IF NOT EXISTS face_templates(
          id INTEGER PRIMARY KEY AUTOINCREMENT,
          user_id INTEGER NOT NULL UNIQUE REFERENCES users(id) ON DELETE CASCADE,
          template TEXT NOT NULL,
          template_hash TEXT NOT NULL,
          selfie_hash TEXT,
          dimension INTEGER NOT NULL,
          mode TEXT NOT NULL DEFAULT 'landmark',
          template_version INTEGER NOT NULL DEFAULT 1,
          created_at TEXT NOT NULL DEFAULT (datetime('now')),
          updated_at TEXT
        );
        ",
    )
    .expect("init schema");
    // Database lama (v0.1.0): tambahkan kolom baru tanpa menghapus data.
    for (table, column, ddl) in [
        ("shifts", "break_start_time", "TEXT NOT NULL DEFAULT '12:00'"),
        ("shifts", "break_end_time", "TEXT NOT NULL DEFAULT '13:00'"),
        ("shifts", "break_duration_minutes", "INTEGER NOT NULL DEFAULT 60"),
        ("users", "device_id", "TEXT"),
        ("users", "device_bound_at", "TEXT"),
        ("users", "device_flagged", "INTEGER NOT NULL DEFAULT 0"),
        ("tokens", "device_id", "TEXT"),
        ("attendances", "break_start_at", "TEXT"),
        ("attendances", "break_end_at", "TEXT"),
        ("attendances", "break_minutes", "INTEGER NOT NULL DEFAULT 0"),
        ("attendances", "device_id", "TEXT"),
        ("attendances", "face_score", "REAL"),
        ("attendances", "face_verified", "INTEGER NOT NULL DEFAULT 0"),
        ("leave_requests", "reviewed_by", "INTEGER"),
        ("leave_requests", "reviewed_at", "TEXT"),
        ("leave_requests", "review_note", "TEXT"),
        ("overtimes", "reviewed_by", "INTEGER"),
        ("overtimes", "reviewed_at", "TEXT"),
        ("overtimes", "review_note", "TEXT"),
    ] {
        add_column_if_missing(&c, table, column, ddl);
    }
    c.execute_batch(
        "
        INSERT OR IGNORE INTO offices(name,address,latitude,longitude,radius_m,created_at,updated_at)
          VALUES('Kantor Pusat','Sumedang, Jawa Barat',-6.8579,107.9203,200,datetime('now'),datetime('now'));
        INSERT OR IGNORE INTO shifts(name,start_time,end_time,late_tolerance_minutes,break_start_time,break_end_time,break_duration_minutes,created_at,updated_at) VALUES
          ('Pagi','08:00','17:00',15,'12:00','13:00',60,datetime('now'),datetime('now')),
          ('Siang','13:00','21:00',15,'17:30','18:30',60,datetime('now'),datetime('now')),
          ('Malam','21:00','05:00',15,'00:00','01:00',60,datetime('now'),datetime('now'));
        ",
    )
    .expect("seed defaults");
    seed_admin(&c);
}

fn add_column_if_missing(c: &Connection, table: &str, column: &str, ddl: &str) {
    let exists: bool = c
        .prepare(&format!("PRAGMA table_info({table})"))
        .and_then(|mut stmt| {
            stmt.query_map([], |r| r.get::<_, String>(1))
                .map(|rows| rows.filter_map(|r| r.ok()).any(|name| name == column))
        })
        .unwrap_or(false);
    if !exists {
        let _ = c.execute_batch(&format!("ALTER TABLE {table} ADD COLUMN {column} {ddl}"));
    }
}

/// Admin awal hanya dari env ADMIN_USERNAME/ADMIN_PASSWORD (tidak ada
/// kata sandi bawaan yang tertanam di kode/binary).
fn seed_admin(c: &Connection) {
    let username = std::env::var("ADMIN_USERNAME").unwrap_or_default();
    let password = std::env::var("ADMIN_PASSWORD").unwrap_or_default();
    if username.trim().len() < 3 || password.len() < 8 {
        return;
    }
    // Upsert: mengganti ADMIN_PASSWORD di env lalu restart = rotasi
    // kata sandi admin. Username env yang berganti membuat admin baru;
    // admin lama tidak dihapus otomatis (hapus manual bila perlu).
    let hash = crate::services::auth::hash_password(&password);
    let _ = c.execute(
        "INSERT INTO users(name,username,password_hash,role,position,office_id,shift_id,base_salary,created_at,updated_at)
         VALUES('Administrator',?1,?2,'admin','Administrator',
           (SELECT id FROM offices ORDER BY id LIMIT 1),
           (SELECT id FROM shifts ORDER BY id LIMIT 1),
           ?3,datetime('now'),datetime('now'))
         ON CONFLICT(username) DO UPDATE SET
           password_hash=excluded.password_hash, role='admin',
           updated_at=datetime('now')",
        params![username.trim(), hash, default_base_salary()],
    );
}

pub fn default_base_salary() -> i64 {
    std::env::var("DEFAULT_BASE_SALARY")
        .ok()
        .and_then(|v| v.trim().parse::<i64>().ok())
        .filter(|v| *v > 0)
        .unwrap_or(5_000_000)
}

pub fn user_by_token(token: &str) -> Option<serde_json::Value> {
    let hash = crate::services::auth::sha256_hex(token);
    let c = conn();
    c.query_row(
        "SELECT u.id,u.name,u.username,u.email,u.role,u.position,u.office_id,u.shift_id,u.base_salary,u.device_id,u.device_flagged
         FROM tokens t JOIN users u ON u.id=t.user_id
         WHERE t.token_hash=?1 AND (t.expires_at IS NULL OR t.expires_at > datetime('now'))",
        params![hash],
        |r| {
            Ok(serde_json::json!({
                "id": r.get::<_, i64>(0)?, "name": r.get::<_, String>(1)?,
                "username": r.get::<_, String>(2)?, "email": r.get::<_, Option<String>>(3)?,
                "role": r.get::<_, String>(4)?, "position": r.get::<_, String>(5)?,
                "office_id": r.get::<_, Option<i64>>(6)?, "shift_id": r.get::<_, Option<i64>>(7)?,
                "base_salary": r.get::<_, i64>(8)?,
                "device_bound": r.get::<_, Option<String>>(9)?.is_some(),
                "device_flagged": r.get::<_, i64>(10)? == 1
            }))
        },
    )
    .ok()
}

pub fn notify(c: &Connection, user_id: i64, title: &str, body: &str, kind: &str) {
    let _ = c.execute(
        "INSERT INTO notifications(user_id,title,body,type,created_at,updated_at)
         VALUES(?1,?2,?3,?4,datetime('now'),datetime('now'))",
        params![user_id, title, body, kind],
    );
}
