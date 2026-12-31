use rusqlite::Connection;
use std::path::PathBuf;

use crate::repositories::{Insert, Select, Update, col, now, query, raw};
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

/// Pool koneksi SQLite persisten.
///
/// Sebelumnya tiap request membuka koneksi baru dan menjalankan
/// batch PRAGMA (termasuk `journal_mode=WAL` yang butuh kunci),
/// lalu menutupnya — penutupan koneksi terakhir WAL memicu
/// checkpoint + fsync. Terukur lokal: dashboard 2,9 ms sendiri,
/// tetapi 20 klien bersamaan rata-rata 79 ms (231 req/s) karena
/// buka/tutup koneksi saling mengunci. Sekarang koneksi dipakai
/// ulang dari pool; PRAGMA hanya dijalankan saat koneksi dibuat.
///
/// `PooledConn` Deref ke `Connection`, jadi pemanggil lama
/// (`let c = db::conn(); f(&c)`) tidak berubah.
/// Pool penuh -> koneksi overflow sementara (tidak diblokir),
/// agar checkout bersarang tidak pernah deadlock.
pub struct PooledConn {
    conn: Option<Connection>,
    pooled: bool,
}

impl std::ops::Deref for PooledConn {
    type Target = Connection;
    fn deref(&self) -> &Connection {
        self.conn.as_ref().expect("koneksi pool")
    }
}

impl Drop for PooledConn {
    fn drop(&mut self) {
        if !self.pooled {
            return;
        }
        if let Some(c) = self.conn.take() {
            // Transaksi yang tertinggal terbuka tidak boleh bocor
            // ke pemakai berikutnya.
            if !c.is_autocommit() {
                // Kompleks: perintah transaksi, bukan query data.
                let _ = query::complex_execute(&c, "ROLLBACK", &[]);
            }
            let mut pool = POOL.lock().unwrap();
            if pool.0 == db_path() && pool.1.len() < POOL_MAX {
                pool.1.push(c);
            }
        }
    }
}

const POOL_MAX: usize = 8;
static POOL: Mutex<(PathBuf, Vec<Connection>)> =
    Mutex::new((PathBuf::new(), Vec::new()));

fn open_conn() -> Connection {
    let path = db_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let c = Connection::open(&path).expect("buka database");
    // WAL + synchronous NORMAL: baca tidak memblokir tulis dan
    // sebaliknya, aman untuk beban absensi harian. Cache 8 MB,
    // mmap 64 MB, tabel sementara di memori: cukup untuk VPS kecil
    // tanpa mengorbankan ketahanan (WAL tetap di disk).
    // PRAGMA batch per koneksi: execute_batch memang untuk ini.
    let _ = c.execute_batch(
        "PRAGMA journal_mode=WAL;
         PRAGMA synchronous=NORMAL;
         PRAGMA foreign_keys=ON;
         PRAGMA busy_timeout=5000;
         PRAGMA cache_size=-8000;
         PRAGMA temp_store=MEMORY;
         PRAGMA mmap_size=67108864;
         PRAGMA wal_autocheckpoint=1000;",
    );
    c.set_prepared_statement_cache_capacity(64);
    c
}

pub fn conn() -> PooledConn {
    {
        let mut pool = POOL.lock().unwrap();
        if pool.0 != db_path() {
            // Path database berganti (mis. tes): buang pool lama.
            pool.0 = db_path();
            pool.1.clear();
        }
        if let Some(c) = pool.1.pop() {
            return PooledConn { conn: Some(c), pooled: true };
        }
    }
    // Pool kosong: buat baru. Tetap ditandai pooled; batas jumlah
    // yang disimpan ditegakkan saat Drop.
    PooledConn { conn: Some(open_conn()), pooled: true }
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
    for kind in ["avatars", "attachments", "letters"] {
        let _ = std::fs::create_dir_all(crate::services::files::upload_dir().join(kind));
    }
    let c = conn();
    // DDL skema batch: execute_batch memang untuk ini.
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
          employee_number TEXT,
          avatar_path TEXT,
          phone TEXT NOT NULL DEFAULT '',
          address TEXT NOT NULL DEFAULT '',
          division TEXT NOT NULL DEFAULT '',
          office_id INTEGER REFERENCES offices(id),
          shift_id INTEGER REFERENCES shifts(id),
          base_salary INTEGER NOT NULL DEFAULT 5000000,
          device_id TEXT,
          device_bound_at TEXT,
          device_flagged INTEGER NOT NULL DEFAULT 0,
          account_status TEXT NOT NULL DEFAULT 'approved',
          registration_reviewed_by INTEGER,
          registration_reviewed_at TEXT,
          registration_review_note TEXT,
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
          approval_status TEXT NOT NULL DEFAULT 'approved',
          reviewed_by INTEGER, reviewed_at TEXT, review_note TEXT,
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
          attachment_name TEXT, attachment_path TEXT, attachment_mime TEXT,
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
          attachment_name TEXT, attachment_path TEXT, attachment_mime TEXT,
          reviewed_by INTEGER, reviewed_at TEXT, review_note TEXT,
          created_at TEXT NOT NULL DEFAULT (datetime('now')),
          updated_at TEXT
        );
        CREATE TABLE IF NOT EXISTS notifications(
          id INTEGER PRIMARY KEY AUTOINCREMENT,
          user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
          title TEXT NOT NULL,
          body TEXT NOT NULL DEFAULT '',
          type TEXT NOT NULL DEFAULT 'system',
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
          pin_hash TEXT,
          created_at TEXT NOT NULL DEFAULT (datetime('now')),
          updated_at TEXT
        );
        CREATE TABLE IF NOT EXISTS holidays(
          id INTEGER PRIMARY KEY AUTOINCREMENT,
          date TEXT NOT NULL UNIQUE,
          name TEXT NOT NULL,
          description TEXT NOT NULL DEFAULT '',
          letter_name TEXT, letter_url TEXT, letter_path TEXT,
          created_by INTEGER,
          created_at TEXT NOT NULL DEFAULT (datetime('now')),
          updated_at TEXT
        );
        CREATE TABLE IF NOT EXISTS face_change_requests(
          id INTEGER PRIMARY KEY AUTOINCREMENT,
          user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
          new_template TEXT NOT NULL,
          new_template_hash TEXT NOT NULL,
          selfie_hash TEXT,
          dimension INTEGER NOT NULL DEFAULT 0,
          mode TEXT NOT NULL DEFAULT 'landmark',
          template_version INTEGER NOT NULL DEFAULT 1,
          status TEXT NOT NULL DEFAULT 'pending',
          reviewed_by INTEGER, reviewed_at TEXT, review_note TEXT,
          created_at TEXT NOT NULL DEFAULT (datetime('now')),
          updated_at TEXT
        );
        CREATE TABLE IF NOT EXISTS shift_swaps(
          id INTEGER PRIMARY KEY AUTOINCREMENT,
          requester_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
          target_user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
          date TEXT NOT NULL,
          requester_shift_id INTEGER,
          target_shift_id INTEGER,
          reason TEXT NOT NULL DEFAULT '',
          status TEXT NOT NULL DEFAULT 'pending_target',
          target_responded_at TEXT,
          reviewed_by INTEGER, reviewed_at TEXT, review_note TEXT,
          created_at TEXT NOT NULL DEFAULT (datetime('now')),
          updated_at TEXT
        );
        CREATE TABLE IF NOT EXISTS shift_assignments(
          id INTEGER PRIMARY KEY AUTOINCREMENT,
          user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
          date TEXT NOT NULL,
          shift_id INTEGER NOT NULL REFERENCES shifts(id),
          source TEXT NOT NULL DEFAULT 'shift_swap',
          swap_id INTEGER,
          created_at TEXT NOT NULL DEFAULT (datetime('now')),
          updated_at TEXT,
          UNIQUE(user_id, date)
        );
        CREATE TABLE IF NOT EXISTS app_settings(
          key TEXT PRIMARY KEY,
          value TEXT NOT NULL,
          created_at TEXT NOT NULL DEFAULT (datetime('now')),
          updated_at TEXT
        );
        CREATE TABLE IF NOT EXISTS push_tokens(
          id INTEGER PRIMARY KEY AUTOINCREMENT,
          user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
          token TEXT NOT NULL UNIQUE,
          platform TEXT NOT NULL DEFAULT 'android',
          device_id TEXT,
          created_at TEXT NOT NULL DEFAULT (datetime('now')),
          updated_at TEXT
        );
        CREATE TABLE IF NOT EXISTS attendance_sync_events(
          id INTEGER PRIMARY KEY AUTOINCREMENT,
          user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
          client_event_id TEXT NOT NULL,
          kind TEXT NOT NULL,
          recorded_at TEXT NOT NULL,
          status TEXT NOT NULL,
          result TEXT NOT NULL DEFAULT '{}',
          attendance_id INTEGER,
          created_at TEXT NOT NULL DEFAULT (datetime('now')),
          updated_at TEXT,
          UNIQUE(user_id, client_event_id)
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
        // Hash template absen masuk/pulang: template persis sama
        // dipakai ulang = replay, ditolak server.
        ("attendances", "face_template_hash_in", "TEXT"),
        ("attendances", "face_template_hash_out", "TEXT"),
        ("leave_requests", "reviewed_by", "INTEGER"),
        ("leave_requests", "reviewed_at", "TEXT"),
        ("leave_requests", "review_note", "TEXT"),
        ("overtimes", "reviewed_by", "INTEGER"),
        ("overtimes", "reviewed_at", "TEXT"),
        ("overtimes", "review_note", "TEXT"),
        // Jabatan & atasan langsung.
        ("users", "supervisor_id", "INTEGER"),
        // PIN wajah 6 digit (hash) dibuat saat enroll pertama.
        ("face_templates", "pin_hash", "TEXT"),
        // Absen di luar jam kerja + alasan.
        ("attendances", "note", "TEXT"),
        ("attendances", "outside_reason", "TEXT"),
        ("attendances", "outside_kind", "TEXT"),
        ("attendances", "outside_minutes", "INTEGER NOT NULL DEFAULT 0"),
        ("attendances", "is_outside_hours", "INTEGER NOT NULL DEFAULT 0"),
        // Lembur: sumber, bukti luar jam, snapshot breakdown tarif.
        ("overtimes", "source", "TEXT NOT NULL DEFAULT 'manual'"),
        ("overtimes", "attendance_id", "INTEGER"),
        ("overtimes", "minutes", "INTEGER NOT NULL DEFAULT 0"),
        ("overtimes", "evidence_selfie_path", "TEXT"),
        ("overtimes", "evidence_selfie_hash", "TEXT"),
        ("overtimes", "evidence_lat", "REAL"),
        ("overtimes", "evidence_lng", "REAL"),
        ("overtimes", "base_salary_snapshot", "INTEGER NOT NULL DEFAULT 0"),
        ("overtimes", "rate_divisor", "REAL NOT NULL DEFAULT 173"),
        ("overtimes", "first_multiplier", "REAL NOT NULL DEFAULT 1.5"),
        ("overtimes", "next_multiplier", "REAL NOT NULL DEFAULT 2"),
        ("overtimes", "hourly_rate", "REAL NOT NULL DEFAULT 0"),
        ("overtimes", "first_hours", "REAL NOT NULL DEFAULT 0"),
        ("overtimes", "next_hours", "REAL NOT NULL DEFAULT 0"),
        ("overtimes", "first_amount", "INTEGER NOT NULL DEFAULT 0"),
        ("overtimes", "next_amount", "INTEGER NOT NULL DEFAULT 0"),
        // Profil karyawan: nomor pegawai otomatis, avatar, kontak, divisi.
        ("users", "employee_number", "TEXT"),
        ("users", "avatar_path", "TEXT"),
        ("users", "phone", "TEXT NOT NULL DEFAULT ''"),
        ("users", "address", "TEXT NOT NULL DEFAULT ''"),
        ("users", "division", "TEXT NOT NULL DEFAULT ''"),
        // Lampiran pengajuan izin/cuti dan lembur.
        ("leave_requests", "attachment_name", "TEXT"),
        ("leave_requests", "attachment_path", "TEXT"),
        ("leave_requests", "attachment_mime", "TEXT"),
        ("overtimes", "attachment_name", "TEXT"),
        ("overtimes", "attachment_path", "TEXT"),
        ("overtimes", "attachment_mime", "TEXT"),
        // Surat keterangan hari libur.
        ("holidays", "letter_name", "TEXT"),
        ("holidays", "letter_url", "TEXT"),
        ("holidays", "letter_path", "TEXT"),
        // Absen luar jam tidak final sampai diputuskan atasan/admin.
        // Baris lama bawaan 'approved' (sudah final & terhitung).
        ("attendances", "approval_status", "TEXT NOT NULL DEFAULT 'approved'"),
        ("attendances", "reviewed_by", "INTEGER"),
        ("attendances", "reviewed_at", "TEXT"),
        ("attendances", "review_note", "TEXT"),
        // Pendaftaran baru menunggu persetujuan admin; akun lama
        // bawaan 'approved' agar tidak terkunci setelah upgrade.
        ("users", "account_status", "TEXT NOT NULL DEFAULT 'approved'"),
        ("users", "registration_reviewed_by", "INTEGER"),
        ("users", "registration_reviewed_at", "TEXT"),
        ("users", "registration_review_note", "TEXT"),
    ] {
        add_column_if_missing(&c, table, column, ddl);
    }
    // Indeks idempoten: satu lembur luar jam per absensi (anti dobel),
    // pencarian bawahan/approval/rekap. DDL + seed pengaturan batch:
    // execute_batch memang untuk ini.
    c.execute_batch(
        "
        CREATE UNIQUE INDEX IF NOT EXISTS overtimes_outside_attendance_unique
          ON overtimes(attendance_id) WHERE source='outside_hours' AND attendance_id IS NOT NULL;
        CREATE UNIQUE INDEX IF NOT EXISTS users_employee_number_unique
          ON users(employee_number) WHERE employee_number IS NOT NULL;
        CREATE INDEX IF NOT EXISTS users_supervisor_idx ON users(supervisor_id);
        CREATE INDEX IF NOT EXISTS users_role_idx ON users(role);
        CREATE INDEX IF NOT EXISTS users_account_status_idx ON users(account_status,id);
        CREATE INDEX IF NOT EXISTS users_office_idx ON users(office_id);
        CREATE INDEX IF NOT EXISTS users_shift_idx ON users(shift_id);
        CREATE INDEX IF NOT EXISTS holidays_date_idx ON holidays(date);
        CREATE INDEX IF NOT EXISTS face_change_user_status_idx
          ON face_change_requests(user_id,status);
        CREATE INDEX IF NOT EXISTS face_change_status_idx
          ON face_change_requests(status,id);
        CREATE INDEX IF NOT EXISTS shift_swaps_status_idx ON shift_swaps(status);
        CREATE INDEX IF NOT EXISTS shift_swaps_requester_status_idx
          ON shift_swaps(requester_id,status);
        CREATE INDEX IF NOT EXISTS shift_swaps_target_status_idx
          ON shift_swaps(target_user_id,status);
        -- Kolom yang sering difilter dashboard/approval/rekap/laporan.
        CREATE INDEX IF NOT EXISTS attendances_user_date_idx
          ON attendances(user_id,date);
        CREATE INDEX IF NOT EXISTS attendances_date_approval_idx
          ON attendances(date,approval_status);
        CREATE INDEX IF NOT EXISTS attendances_approval_date_idx
          ON attendances(approval_status,date);
        CREATE INDEX IF NOT EXISTS attendances_user_approval_date_idx
          ON attendances(user_id,approval_status,date);
        CREATE INDEX IF NOT EXISTS leave_user_status_idx
          ON leave_requests(user_id,status);
        CREATE INDEX IF NOT EXISTS leave_status_dates_idx
          ON leave_requests(status,start_date,end_date);
        CREATE INDEX IF NOT EXISTS leave_user_dates_idx
          ON leave_requests(user_id,start_date,end_date);
        CREATE INDEX IF NOT EXISTS overtimes_user_status_date_idx
          ON overtimes(user_id,status,date);
        CREATE INDEX IF NOT EXISTS overtimes_status_date_idx
          ON overtimes(status,date);
        CREATE INDEX IF NOT EXISTS overtimes_attendance_idx
          ON overtimes(attendance_id);
        CREATE INDEX IF NOT EXISTS notifications_user_read_idx
          ON notifications(user_id,is_read,id);
        CREATE INDEX IF NOT EXISTS tokens_user_idx ON tokens(user_id);
        CREATE INDEX IF NOT EXISTS push_tokens_user_idx
          ON push_tokens(user_id);
        CREATE INDEX IF NOT EXISTS push_tokens_user_device_idx
          ON push_tokens(user_id,device_id);
        -- Daftar per pengguna urut id DESC (riwayat pengajuan,
        -- notifikasi, tukar shift) + absensi admin per tanggal.
        CREATE INDEX IF NOT EXISTS leave_user_id_idx
          ON leave_requests(user_id,id);
        CREATE INDEX IF NOT EXISTS overtimes_user_id_idx
          ON overtimes(user_id,id);
        CREATE INDEX IF NOT EXISTS notifications_user_id_idx
          ON notifications(user_id,id);
        CREATE INDEX IF NOT EXISTS shift_swaps_requester_id_idx
          ON shift_swaps(requester_id,id);
        CREATE INDEX IF NOT EXISTS shift_swaps_target_id_idx
          ON shift_swaps(target_user_id,id);
        CREATE INDEX IF NOT EXISTS attendances_date_checkin_idx
          ON attendances(date,check_in_at);
        -- Type notifikasi lama di luar kontrak dipetakan ke 'system'.
        UPDATE notifications SET type='system'
          WHERE type NOT IN ('attendance','leave','overtime','shift_swap','face','approval','system','registration','registration_approved','registration_rejected');
        INSERT OR IGNORE INTO app_settings(key,value,created_at,updated_at) VALUES
          ('overtime_divisor','173',datetime('now'),datetime('now')),
          ('overtime_first_multiplier','1.5',datetime('now'),datetime('now')),
          ('overtime_next_multiplier','2',datetime('now'),datetime('now'));
        ",
    )
    .expect("init indexes/settings");
    // Seed kantor/shift bawaan batch: execute_batch memang untuk ini.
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
    // Pengguna lama yang belum punya nomor pegawai diisi sekarang
    // (urut id, tahun dari created_at) agar formatnya seragam.
    backfill_employee_numbers(&c);
    // PRAGMA pemeliharaan: execute_batch memang untuk ini.
    let _ = c.execute_batch("PRAGMA optimize;");
}

/// Nomor pegawai standar `EMP-YYYY-NNNN`: YYYY tahun akun dibuat,
/// NNNN urutan per tahun. Mengembalikan nomor yang tersimpan
/// (yang sudah ada tidak pernah diubah).
pub fn ensure_employee_number(c: &Connection, user_id: i64) -> Option<String> {
    let (existing, created_at): (Option<String>, Option<String>) =
        Select::table("users")
            .columns(vec![col("employee_number"), col("created_at")])
            .where_eq("id", user_id)
            .first(c, |r| Ok((r.get(0)?, r.get(1)?)))
            .ok()?;
    if let Some(number) = existing.filter(|v| !v.trim().is_empty()) {
        return Some(number);
    }
    let year = created_at
        .as_deref()
        .and_then(|v| v.get(..4))
        .filter(|y| y.chars().all(|ch| ch.is_ascii_digit()))
        .map(str::to_string)
        .unwrap_or_else(|| crate::services::clock::now_wib().0[..4].to_string());
    // Indeks unik menjaga tabrakan antar proses; coba ulang dengan
    // urutan berikutnya bila nomor yang dihitung sudah diambil.
    for _ in 0..50 {
        let prefix = format!("EMP-{year}-");
        let max_seq: i64 = Select::table("users")
            .columns(vec![raw(
                "COALESCE(MAX(CAST(substr(employee_number,10) AS INTEGER)),0)",
            )])
            .where_op("employee_number", " LIKE ", format!("{prefix}%"))
            .first(c, |r| r.get(0))
            .unwrap_or(0);
        let candidate = format!("{prefix}{:04}", max_seq + 1);
        match Update::table("users")
            .set("employee_number", candidate.as_str())
            .where_eq("id", user_id)
            .where_expr("(employee_number IS NULL OR employee_number='')")
            .execute(c)
        {
            Ok(1) => return Some(candidate),
            Ok(_) => {
                // Sudah diisi proses lain; baca yang tersimpan.
                return Select::table("users")
                    .columns(vec![col("employee_number")])
                    .where_eq("id", user_id)
                    .first(c, |r| r.get::<_, Option<String>>(0))
                    .ok()
                    .flatten();
            }
            Err(_) => continue,
        }
    }
    None
}

pub fn backfill_employee_numbers(c: &Connection) {
    // Jalur cepat: tidak ada yang kosong -> satu query EXISTS,
    // bukan memindai daftar id di setiap pemanggilan daftar user.
    let missing = Select::table("users")
        .where_eq("account_status", "approved")
        .where_expr("(employee_number IS NULL OR employee_number='')")
        .exists(c);
    if !missing {
        return;
    }
    let ids: Vec<i64> = Select::table("users")
        .columns(vec![col("id")])
        .where_eq("account_status", "approved")
        .where_expr("(employee_number IS NULL OR employee_number='')")
        .order_by("id ASC")
        .get(c, |r| r.get::<_, i64>(0));
    for id in ids {
        ensure_employee_number(c, id);
    }
}

fn add_column_if_missing(c: &Connection, table: &str, column: &str, ddl: &str) {
    // Kompleks: PRAGMA/DDL dengan nama tabel dinamis (internal tetap,
    // bukan masukan pengguna) tidak bisa lewat builder.
    let exists = query::complex_get(
        c,
        &format!("PRAGMA table_info({table})"),
        &[],
        |r| r.get::<_, String>(1),
    )
    .iter()
    .any(|name| name == column);
    if !exists {
        let _ = query::complex_execute(
            c,
            &format!("ALTER TABLE {table} ADD COLUMN {column} {ddl}"),
            &[],
        );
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
    let _ = Insert::into("users")
        .value("name", "Administrator")
        .value("username", username.trim())
        .value("password_hash", hash.as_str())
        .value("role", "admin")
        .value("position", "Administrator")
        .expr("office_id", raw("(SELECT id FROM offices ORDER BY id LIMIT 1)"))
        .expr("shift_id", raw("(SELECT id FROM shifts ORDER BY id LIMIT 1)"))
        .value("base_salary", default_base_salary())
        .expr("created_at", now())
        .expr("updated_at", now())
        .on_conflict(
            "ON CONFLICT(username) DO UPDATE SET \
             password_hash=excluded.password_hash, role='admin', account_status='approved', \
             updated_at=datetime('now')",
        )
        .execute(c);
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
    // Kompleks: JOIN token-pengguna + subquery hitung bawahan.
    let mut user = query::complex_first(
        &c,
        "SELECT u.id,u.name,u.username,u.email,u.role,u.position,u.office_id,u.shift_id,u.base_salary,u.device_id,u.device_flagged,u.supervisor_id,
                (SELECT COUNT(*) FROM users s WHERE s.supervisor_id=u.id),
                u.employee_number,u.avatar_path,u.phone,u.address,u.division,u.account_status
         FROM tokens t JOIN users u ON u.id=t.user_id
         WHERE t.token_hash=?1 AND u.account_status='approved' AND (t.expires_at IS NULL OR t.expires_at > datetime('now'))",
        &[&hash],
        |r| {
            let role = r.get::<_, String>(4)?;
            let subordinate_count = r.get::<_, i64>(12)?;
            Ok(serde_json::json!({
                "id": r.get::<_, i64>(0)?, "name": r.get::<_, String>(1)?,
                "username": r.get::<_, String>(2)?, "email": r.get::<_, Option<String>>(3)?,
                "role": role.clone(), "position": r.get::<_, String>(5)?,
                "office_id": r.get::<_, Option<i64>>(6)?, "shift_id": r.get::<_, Option<i64>>(7)?,
                "base_salary": r.get::<_, i64>(8)?,
                "device_bound": r.get::<_, Option<String>>(9)?.is_some(),
                "device_flagged": r.get::<_, i64>(10)? == 1,
                "supervisor_id": r.get::<_, Option<i64>>(11)?,
                "subordinate_count": subordinate_count,
                "is_supervisor": subordinate_count > 0 || role == "atasan",
                "employee_number": r.get::<_, Option<String>>(13)?,
                "avatar_url": crate::services::files::url_of(
                    "avatars", r.get::<_, Option<String>>(14)?.as_deref()),
                "phone": r.get::<_, String>(15)?,
                "address": r.get::<_, String>(16)?,
                "division": r.get::<_, String>(17)?,
                "account_status": r.get::<_, String>(18)?
            }))
        },
    )
    .ok()?;
    // Akun yang dibuat sebelum nomor pegawai ada (atau lewat jalur
    // lain) dilengkapi di sini agar JSON pengguna selalu utuh.
    if user["employee_number"].as_str().is_none_or(|v| v.trim().is_empty()) {
        let id = user["id"].as_i64().unwrap_or_default();
        user["employee_number"] = serde_json::json!(ensure_employee_number(&c, id));
    }
    Some(user)
}

/// Type notifikasi kontrak: attendance, leave, overtime,
/// shift_swap, face, approval, system. Nilai lain (mis. "info"
/// lama) dipetakan ke "system" agar klien tidak menerima type
/// di luar kontrak.
pub fn notification_type(kind: &str) -> &'static str {
    match kind {
        "attendance" => "attendance",
        "leave" => "leave",
        "overtime" => "overtime",
        "shift_swap" => "shift_swap",
        "face" => "face",
        "approval" => "approval",
        "registration" => "registration",
        "registration_approved" => "registration_approved",
        "registration_rejected" => "registration_rejected",
        _ => "system",
    }
}

pub fn notify(c: &Connection, user_id: i64, title: &str, body: &str, kind: &str) {
    let inserted = Insert::into("notifications")
        .value("user_id", user_id)
        .value("title", title)
        .value("body", body)
        .value("type", notification_type(kind))
        .expr("created_at", now())
        .expr("updated_at", now())
        .execute(c);
    if inserted.is_ok() {
        // Push FCM diantrekan ke thread pekerja (non-blocking);
        // belum dikonfigurasi = langsung kembali tanpa biaya.
        crate::services::push::dispatch(
            vec![user_id],
            title,
            body,
            notification_type(kind),
        );
    }
}
