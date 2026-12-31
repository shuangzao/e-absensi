use laravel::db::Transaction;

/// v0.2.1 keamanan backend (audit v0.2.0):
/// - pengumuman audiens kantor (`office_id`) agar tidak bocor ke semua;
/// - dedup respons survei anonim lewat hash pengguna (identitas
///   tidak disimpan, tetapi satu orang tetap satu respons);
/// - indeks unik parsial: satu peminjaman aktif per aset, satu
///   sesi lembur aktif per pengguna, satu baris lembur per sesi;
/// - token unlock slip gaji sekali pakai (hash saja yang disimpan);
/// - penghitung percobaan gagal (PIN/login) untuk rate-limit +
///   lockout yang bertahan restart proses.
/// Semua idempoten terhadap database production existing.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    if tx.schema().has_table("announcements").await?
        && !tx.schema().has_column("announcements", "office_id").await?
    {
        tx.schema()
            .alter("announcements", |table| {
                table.integer("office_id").nullable();
            })
            .await?;
    }
    if tx.schema().has_table("survey_responses").await?
        && !tx
            .schema()
            .has_column("survey_responses", "dedup_hash")
            .await?
    {
        tx.schema()
            .alter("survey_responses", |table| {
                table.string("dedup_hash").nullable();
            })
            .await?;
    }
    // Kompleks: indeks unik PARSIAL tidak bisa dinyatakan schema
    // builder bawaan; DDL raw IF NOT EXISTS di migrasi ini saja.
    // Baris ganda lama (bila ada) membuat pembuatan indeks gagal:
    // bersihkan duplikat aktif tertua dipertahankan lebih dulu agar
    // migrasi tidak menggantung di database production.
    for statement in [
        "UPDATE asset_loans SET status='returned', returned_at=datetime('now') \
         WHERE status='borrowed' AND id NOT IN \
           (SELECT MIN(id) FROM asset_loans WHERE status='borrowed' GROUP BY asset_id)",
        "CREATE UNIQUE INDEX IF NOT EXISTS asset_loans_active_unique \
         ON asset_loans(asset_id) WHERE status='borrowed'",
        "UPDATE overtime_sessions SET status='cancelled' \
         WHERE status='active' AND id NOT IN \
           (SELECT MIN(id) FROM overtime_sessions WHERE status='active' GROUP BY user_id)",
        "CREATE UNIQUE INDEX IF NOT EXISTS overtime_sessions_active_unique \
         ON overtime_sessions(user_id) WHERE status='active'",
        "CREATE UNIQUE INDEX IF NOT EXISTS overtime_sessions_overtime_unique \
         ON overtime_sessions(overtime_id) WHERE overtime_id IS NOT NULL",
        "CREATE UNIQUE INDEX IF NOT EXISTS survey_responses_dedup_unique \
         ON survey_responses(survey_id, dedup_hash) WHERE dedup_hash IS NOT NULL",
    ] {
        tx.query(statement).statement().await?;
    }

    if !tx.schema().has_table("payslip_unlock_tokens").await? {
        tx.schema()
            .create("payslip_unlock_tokens", |table| {
                table.id();
                table
                    .foreign_id("user_id")
                    .constrained()
                    .cascade_on_delete();
                table
                    .foreign_id("payslip_id")
                    .constrained()
                    .cascade_on_delete();
                // Hash SHA-256 token acak; token mentah tidak disimpan.
                table.string("token_hash").unique();
                // Hash token sesi pemilik saat unlock diterbitkan.
                table.string("session_hash");
                table.timestamp("expires_at");
                table.timestamp("used_at").nullable();
                table.timestamps();
                table
                    .index(["user_id", "payslip_id"])
                    .name("payslip_unlock_user_idx");
            })
            .await?;
    }
    if !tx.schema().has_table("security_attempts").await? {
        tx.schema()
            .create("security_attempts", |table| {
                table.id();
                // Hash SHA-256 kunci (scope+user/IP/identitas);
                // identitas mentah tidak disimpan.
                table.string("key_hash").unique();
                table.integer("failures").default(0);
                table.timestamp("window_started_at").nullable();
                table.timestamp("locked_until").nullable();
                table.timestamps();
            })
            .await?;
    }
    Ok(())
}
