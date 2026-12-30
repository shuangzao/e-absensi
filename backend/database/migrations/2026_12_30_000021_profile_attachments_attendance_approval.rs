use laravel::db::Transaction;

/// Profil karyawan (nomor pegawai otomatis EMP-YYYY-NNNN, avatar,
/// telepon, alamat, divisi), lampiran izin/lembur, surat hari
/// libur, approval absensi luar jam, dan indeks kolom yang sering
/// difilter. Cermin skema runtime idempoten di src/services/db.rs;
/// nomor pegawai pengguna lama diisi saat boot (backfill urut id).
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    if !tx.schema().has_column("users", "employee_number").await? {
        tx.schema().alter("users", |table| {
            table.string("employee_number").nullable();
            table.string("avatar_path").nullable();
            table.string("phone").default("");
            table.text("address").default("");
            table.string("division").default("");
        }).await?;
    }
    if !tx.schema().has_column("leave_requests", "attachment_name").await? {
        tx.schema().alter("leave_requests", |table| {
            table.string("attachment_name").nullable();
            table.string("attachment_path").nullable();
            table.string("attachment_mime").nullable();
        }).await?;
    }
    if !tx.schema().has_column("overtimes", "attachment_name").await? {
        tx.schema().alter("overtimes", |table| {
            table.string("attachment_name").nullable();
            table.string("attachment_path").nullable();
            table.string("attachment_mime").nullable();
        }).await?;
    }
    if !tx.schema().has_column("holidays", "letter_name").await? {
        tx.schema().alter("holidays", |table| {
            table.string("letter_name").nullable();
            table.string("letter_url").nullable();
            table.string("letter_path").nullable();
        }).await?;
    }
    if !tx.schema().has_column("attendances", "approval_status").await? {
        tx.schema().alter("attendances", |table| {
            // Baris lama bawaan 'approved' (sudah final & terhitung);
            // absen luar jam baru menjadi 'pending'.
            table.string("approval_status").default("approved");
            table.integer("reviewed_by").nullable();
            table.timestamp("reviewed_at").nullable();
            table.text("review_note").nullable();
        }).await?;
    }

    // Indeks: hanya dibuat bila namanya belum ada (runtime boot
    // mungkin sudah membuatnya lebih dulu).
    let indexes: &[(&str, &str, &[&str], bool)] = &[
        ("users", "users_employee_number_unique", &["employee_number"], true),
        ("users", "users_supervisor_idx", &["supervisor_id"], false),
        ("users", "users_role_idx", &["role"], false),
        ("users", "users_office_idx", &["office_id"], false),
        ("users", "users_shift_idx", &["shift_id"], false),
        ("attendances", "attendances_user_date_idx", &["user_id", "date"], false),
        ("attendances", "attendances_date_approval_idx", &["date", "approval_status"], false),
        ("attendances", "attendances_approval_date_idx", &["approval_status", "date"], false),
        ("attendances", "attendances_user_approval_date_idx", &["user_id", "approval_status", "date"], false),
        ("leave_requests", "leave_user_status_idx", &["user_id", "status"], false),
        ("leave_requests", "leave_status_dates_idx", &["status", "start_date", "end_date"], false),
        ("leave_requests", "leave_user_dates_idx", &["user_id", "start_date", "end_date"], false),
        ("overtimes", "overtimes_user_status_date_idx", &["user_id", "status", "date"], false),
        ("overtimes", "overtimes_status_date_idx", &["status", "date"], false),
        ("overtimes", "overtimes_attendance_idx", &["attendance_id"], false),
        ("notifications", "notifications_user_read_idx", &["user_id", "is_read", "id"], false),
        ("tokens", "tokens_user_idx", &["user_id"], false),
        ("shift_swaps", "shift_swaps_requester_status_idx", &["requester_id", "status"], false),
        ("shift_swaps", "shift_swaps_target_status_idx", &["target_user_id", "status"], false),
        ("face_change_requests", "face_change_status_idx", &["status", "id"], false),
    ];
    for (table_name, index_name, columns, unique) in indexes {
        if !tx.schema().has_table(*table_name).await? {
            continue;
        }
        let existing = tx.schema().indexes(*table_name).await?;
        if existing.iter().any(|index| index.name == *index_name) {
            continue;
        }
        let columns: Vec<String> = columns.iter().map(|c| c.to_string()).collect();
        let index_name = index_name.to_string();
        tx.schema().alter(*table_name, |table| {
            if *unique {
                table.unique(columns).name(index_name);
            } else {
                table.index(columns).name(index_name);
            }
        }).await?;
    }
    Ok(())
}
