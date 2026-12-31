use laravel::db::{col, values, Transaction};

/// Paritas skema runtime lama untuk konversi ORM/query builder
/// bawaan: kolom hash template absensi, indeks yang dulu hanya
/// dibuat init runtime, indeks unik parsial, dan backfill
/// timestamp NULL agar baris lama aman dibaca model ORM.
///
/// Idempoten terhadap database production existing: kolom/indeks
/// hanya dibuat bila belum ada, tidak ada tabel/kolom yang diubah
/// namanya, dan tidak ada data yang dihapus.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    if !tx.schema().has_column("attendances", "face_template_hash_in").await? {
        tx.schema().alter("attendances", |table| {
            // Hash template absen masuk/pulang: template persis sama
            // dipakai ulang = replay, ditolak server.
            table.string("face_template_hash_in").nullable();
            table.string("face_template_hash_out").nullable();
        }).await?;
    }

    // Indeks biasa yang dulu hanya ada di init runtime.
    let indexes: &[(&str, &str, &[&str])] = &[
        ("shift_swaps", "shift_swaps_status_idx", &["status"]),
        ("face_change_requests", "face_change_user_status_idx", &["user_id", "status"]),
        ("holidays", "holidays_date_idx", &["date"]),
        ("leave_requests", "leave_user_id_idx", &["user_id", "id"]),
        ("overtimes", "overtimes_user_id_idx", &["user_id", "id"]),
        ("notifications", "notifications_user_id_idx", &["user_id", "id"]),
        ("shift_swaps", "shift_swaps_requester_id_idx", &["requester_id", "id"]),
        ("shift_swaps", "shift_swaps_target_id_idx", &["target_user_id", "id"]),
        ("attendances", "attendances_date_checkin_idx", &["date", "check_in_at"]),
    ];
    for (table_name, index_name, columns) in indexes {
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
            table.index(columns).name(index_name);
        }).await?;
    }

    // Kompleks: indeks unik PARSIAL tidak bisa dinyatakan schema
    // builder bawaan (tidak ada predikat WHERE pada definisi
    // indeks), jadi DDL raw lewat jalur bawaan framework di
    // migrasi ini saja. Nama + definisi sama persis dengan yang
    // dulu dibuat init runtime, IF NOT EXISTS menjaga database
    // lama yang sudah memilikinya.
    for ddl in [
        "CREATE UNIQUE INDEX IF NOT EXISTS users_email_unique \
         ON users(email) WHERE email IS NOT NULL",
        "CREATE UNIQUE INDEX IF NOT EXISTS users_google_sub_unique \
         ON users(google_sub) WHERE google_sub IS NOT NULL",
        "CREATE UNIQUE INDEX IF NOT EXISTS overtimes_outside_attendance_unique \
         ON overtimes(attendance_id) \
         WHERE source = 'outside_hours' AND attendance_id IS NOT NULL",
    ] {
        tx.query(ddl).statement().await?;
    }

    // Backfill timestamp NULL baris lama (updated_at dulu boleh
    // NULL; model ORM membaca Timestamp non-null). Format string
    // lama dipertahankan.
    let now = laravel::now().strftime("%Y-%m-%d %H:%M:%S").to_string();
    for table in [
        "offices", "shifts", "users", "tokens", "attendances",
        "leave_requests", "overtimes", "notifications",
        "face_templates", "holidays", "face_change_requests",
        "shift_swaps", "shift_assignments", "app_settings",
        "push_tokens", "attendance_sync_events",
    ] {
        if !tx.schema().has_table(table).await? {
            continue;
        }
        laravel::db::table(table)
            .filter(col("updated_at").is_null() & col("created_at").is_not_null())
            .update(values! { updated_at: col("created_at") })
            .await?;
        laravel::db::table(table)
            .filter(col("created_at").is_null() & col("updated_at").is_not_null())
            .update(values! { created_at: col("updated_at") })
            .await?;
        laravel::db::table(table)
            .filter(col("created_at").is_null())
            .update(values! { created_at: now.clone(), updated_at: now.clone() })
            .await?;
    }
    Ok(())
}
