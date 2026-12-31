use laravel::db::Transaction;

/// v0.2.0: divisi terstruktur, WFH, tugas + laporan progress,
/// pengumuman, dokumen karyawan, reimbursement, aset, survei,
/// slip gaji, absen lembur terpisah, jejak audit persetujuan,
/// antrean job/scheduler, sesi (last_seen/revoke), mode kerja
/// absensi, dan cek formal pendaftaran wajah.
///
/// Idempoten terhadap database production existing: tabel/kolom
/// hanya dibuat bila belum ada; teks `users.division` lama
/// di-backfill menjadi baris `divisions` + `users.division_id`
/// tanpa menghapus teks aslinya.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // ---------- Divisi ----------
    if !tx.schema().has_table("divisions").await? {
        tx.schema()
            .create("divisions", |table| {
                table.id();
                table.string("name").unique();
                table.string("code").nullable();
                table.text("description").default("");
                table.integer("supervisor_id").nullable();
                table.integer("created_by").nullable();
                table.timestamps();
            })
            .await?;
    }
    if !tx.schema().has_column("users", "division_id").await? {
        tx.schema()
            .alter("users", |table| {
                table.integer("division_id").nullable();
            })
            .await?;
    }
    // Kompleks: backfill divisi dari teks bebas lama tidak bisa
    // dinyatakan schema/query builder (INSERT..SELECT DISTINCT +
    // UPDATE korelasi), jadi DDL/DML raw lewat jalur bawaan
    // framework di migrasi ini saja. OR IGNORE + syarat IS NULL
    // menjaga idempotensi di database yang sudah ter-backfill.
    tx.query(
        "INSERT OR IGNORE INTO divisions(name, description, created_at, updated_at) \
         SELECT DISTINCT trim(division), '', datetime('now'), datetime('now') \
         FROM users WHERE trim(coalesce(division, '')) <> ''",
    )
    .statement()
    .await?;
    tx.query(
        "UPDATE users SET division_id = \
           (SELECT id FROM divisions WHERE divisions.name = trim(users.division)) \
         WHERE division_id IS NULL AND trim(coalesce(division, '')) <> ''",
    )
    .statement()
    .await?;

    // ---------- Sesi, mode kerja, wajah formal ----------
    if !tx.schema().has_column("tokens", "last_seen_at").await? {
        tx.schema()
            .alter("tokens", |table| {
                table.timestamp("last_seen_at").nullable();
                table.timestamp("revoked_at").nullable();
            })
            .await?;
    }
    if !tx.schema().has_column("attendances", "work_mode").await? {
        tx.schema()
            .alter("attendances", |table| {
                table.string("work_mode").default("office");
                table.integer("wfh_request_id").nullable();
            })
            .await?;
    }
    if !tx
        .schema()
        .has_column("face_change_requests", "formal_checks")
        .await?
    {
        tx.schema()
            .alter("face_change_requests", |table| {
                table.text("formal_checks").nullable();
            })
            .await?;
    }
    if !tx
        .schema()
        .has_column("face_templates", "formal_checks")
        .await?
    {
        tx.schema()
            .alter("face_templates", |table| {
                table.text("formal_checks").nullable();
                table.boolean("formal_verified").default(false);
            })
            .await?;
    }

    // ---------- WFH ----------
    if !tx.schema().has_table("wfh_requests").await? {
        tx.schema()
            .create("wfh_requests", |table| {
                table.id();
                table
                    .foreign_id("user_id")
                    .constrained()
                    .cascade_on_delete();
                table.string("start_date");
                table.string("end_date");
                table.text("reason").default("");
                table.string("location_note").default("");
                table.string("status").default("pending");
                table.integer("reviewed_by").nullable();
                table.timestamp("reviewed_at").nullable();
                table.text("review_note").nullable();
                table.timestamps();
                table
                    .index(["user_id", "start_date"])
                    .name("wfh_user_date_idx");
                table.index(["status", "id"]).name("wfh_status_idx");
            })
            .await?;
    }

    // ---------- Tugas + laporan progress ----------
    if !tx.schema().has_table("tasks").await? {
        tx.schema()
            .create("tasks", |table| {
                table.id();
                table.string("title");
                table.text("description").default("");
                table.integer("assigned_by").nullable();
                table.integer("assignee_id").nullable();
                table.integer("division_id").nullable();
                table.string("deadline").nullable();
                table.string("priority").default("normal");
                table.string("status").default("todo");
                table.integer("progress_percent").default(0);
                table.string("evidence_name").nullable();
                table.string("evidence_path").nullable();
                table.string("evidence_mime").nullable();
                table.timestamp("completed_at").nullable();
                table.integer("reviewed_by").nullable();
                table.timestamp("reviewed_at").nullable();
                table.text("review_note").nullable();
                table.integer("rating").nullable();
                table.timestamps();
                table
                    .index(["assignee_id", "status"])
                    .name("tasks_assignee_idx");
                table
                    .index(["division_id", "status"])
                    .name("tasks_division_idx");
            })
            .await?;
    }
    if !tx.schema().has_table("task_progress_reports").await? {
        tx.schema()
            .create("task_progress_reports", |table| {
                table.id();
                table
                    .foreign_id("task_id")
                    .constrained()
                    .cascade_on_delete();
                table
                    .foreign_id("user_id")
                    .constrained()
                    .cascade_on_delete();
                table.integer("progress_percent").default(0);
                table.text("note").default("");
                table.string("evidence_name").nullable();
                table.string("evidence_path").nullable();
                table.string("evidence_mime").nullable();
                table.string("status").default("submitted");
                table.integer("reviewed_by").nullable();
                table.timestamp("reviewed_at").nullable();
                table.text("review_note").nullable();
                table.integer("rating").nullable();
                table.timestamps();
                table
                    .index(["task_id", "id"])
                    .name("task_progress_task_idx");
            })
            .await?;
    }

    // ---------- Pengumuman & dokumen karyawan ----------
    if !tx.schema().has_table("announcements").await? {
        tx.schema()
            .create("announcements", |table| {
                table.id();
                table.string("title");
                table.text("body").default("");
                table.string("audience").default("all");
                table.integer("division_id").nullable();
                table.integer("created_by").nullable();
                table.boolean("pinned").default(false);
                table.string("status").default("published");
                table.timestamp("published_at").nullable();
                table.string("expires_at").nullable();
                table.timestamps();
                table
                    .index(["audience", "id"])
                    .name("announcements_audience_idx");
            })
            .await?;
    }
    if !tx.schema().has_table("employee_documents").await? {
        tx.schema()
            .create("employee_documents", |table| {
                table.id();
                table
                    .foreign_id("user_id")
                    .constrained()
                    .cascade_on_delete();
                table.string("title");
                table.string("category").default("umum");
                table.string("filename");
                table.string("file_path");
                table.string("mime").default("application/octet-stream");
                table.big_integer("size_bytes").default(0);
                table.integer("uploaded_by").nullable();
                table.string("expires_at").nullable();
                table.timestamps();
                table
                    .index(["user_id", "id"])
                    .name("employee_documents_user_idx");
            })
            .await?;
    }

    // ---------- Reimbursement ----------
    if !tx.schema().has_table("reimbursements").await? {
        tx.schema()
            .create("reimbursements", |table| {
                table.id();
                table
                    .foreign_id("user_id")
                    .constrained()
                    .cascade_on_delete();
                table.string("title");
                table.string("category").default("umum");
                table.big_integer("amount").default(0);
                table.string("expense_date");
                table.text("description").default("");
                table.string("attachment_name").nullable();
                table.string("attachment_path").nullable();
                table.string("attachment_mime").nullable();
                table.string("status").default("pending");
                table.integer("reviewed_by").nullable();
                table.timestamp("reviewed_at").nullable();
                table.text("review_note").nullable();
                table.timestamp("paid_at").nullable();
                table.integer("paid_by").nullable();
                table.text("payment_note").nullable();
                table.timestamps();
                table
                    .index(["user_id", "status"])
                    .name("reimbursements_user_idx");
            })
            .await?;
    }

    // ---------- Aset & peminjaman ----------
    if !tx.schema().has_table("assets").await? {
        tx.schema()
            .create("assets", |table| {
                table.id();
                table.string("code").unique();
                table.string("name");
                table.string("category").default("umum");
                table.string("serial_number").default("");
                table.string("condition").default("baik");
                table.string("status").default("available");
                table.text("notes").default("");
                table.integer("created_by").nullable();
                table.timestamps();
            })
            .await?;
    }
    if !tx.schema().has_table("asset_loans").await? {
        tx.schema()
            .create("asset_loans", |table| {
                table.id();
                table
                    .foreign_id("asset_id")
                    .constrained()
                    .cascade_on_delete();
                table
                    .foreign_id("user_id")
                    .constrained()
                    .cascade_on_delete();
                table.timestamp("borrowed_at").nullable();
                table.string("due_at").nullable();
                table.timestamp("returned_at").nullable();
                table.string("condition_out").default("baik");
                table.string("condition_in").nullable();
                table.text("notes").default("");
                table.string("status").default("borrowed");
                table.integer("approved_by").nullable();
                table.timestamps();
                table
                    .index(["asset_id", "status"])
                    .name("asset_loans_asset_idx");
                table
                    .index(["user_id", "status"])
                    .name("asset_loans_user_idx");
            })
            .await?;
    }

    // ---------- Survei ----------
    if !tx.schema().has_table("surveys").await? {
        tx.schema()
            .create("surveys", |table| {
                table.id();
                table.string("title");
                table.text("description").default("");
                table.text("questions_json").default("[]");
                table.boolean("anonymous").default(false);
                table.string("status").default("draft");
                table.string("starts_at").nullable();
                table.string("ends_at").nullable();
                table.integer("created_by").nullable();
                table.timestamps();
            })
            .await?;
    }
    if !tx.schema().has_table("survey_responses").await? {
        tx.schema()
            .create("survey_responses", |table| {
                table.id();
                table
                    .foreign_id("survey_id")
                    .constrained()
                    .cascade_on_delete();
                table.integer("user_id").nullable();
                table.text("answers_json").default("{}");
                table.boolean("anonymous").default(false);
                table.timestamps();
                table
                    .index(["survey_id", "id"])
                    .name("survey_responses_survey_idx");
            })
            .await?;
    }
    // Kompleks: indeks unik PARSIAL (satu respons per pengguna,
    // respons anonim user_id NULL tidak ikut) tidak bisa dinyatakan
    // schema builder bawaan; DDL raw IF NOT EXISTS di migrasi ini.
    tx.query(
        "CREATE UNIQUE INDEX IF NOT EXISTS survey_responses_user_unique \
         ON survey_responses(survey_id, user_id) WHERE user_id IS NOT NULL",
    )
    .statement()
    .await?;

    // ---------- Slip gaji ----------
    if !tx.schema().has_table("payslips").await? {
        tx.schema()
            .create("payslips", |table| {
                table.id();
                table
                    .foreign_id("user_id")
                    .constrained()
                    .cascade_on_delete();
                table.string("period");
                table.text("components_json").default("[]");
                table.big_integer("gross_amount").default(0);
                table.big_integer("deduction_amount").default(0);
                table.big_integer("net_amount").default(0);
                table.string("status").default("draft");
                table.string("pay_date").nullable();
                table.integer("created_by").nullable();
                table.timestamp("published_at").nullable();
                table.timestamps();
                table
                    .index(["user_id", "period"])
                    .name("payslips_user_period_idx");
            })
            .await?;
    }
    tx.query(
        "CREATE UNIQUE INDEX IF NOT EXISTS payslips_user_period_unique \
         ON payslips(user_id, period)",
    )
    .statement()
    .await?;

    // ---------- Absen lembur terpisah ----------
    if !tx.schema().has_table("overtime_sessions").await? {
        tx.schema()
            .create("overtime_sessions", |table| {
                table.id();
                table
                    .foreign_id("user_id")
                    .constrained()
                    .cascade_on_delete();
                table.string("date");
                table.timestamp("started_at").nullable();
                table.timestamp("finished_at").nullable();
                table.double("start_lat").nullable();
                table.double("start_lng").nullable();
                table.double("finish_lat").nullable();
                table.double("finish_lng").nullable();
                table.string("start_selfie_path").nullable();
                table.string("start_selfie_hash").nullable();
                table.string("finish_selfie_path").nullable();
                table.string("finish_selfie_hash").nullable();
                table.text("reason").default("");
                table.string("status").default("active");
                table.integer("minutes").default(0);
                table.big_integer("amount").default(0);
                table.integer("overtime_id").nullable();
                table.integer("reviewed_by").nullable();
                table.timestamp("reviewed_at").nullable();
                table.text("review_note").nullable();
                table.timestamps();
                table
                    .index(["user_id", "status"])
                    .name("overtime_sessions_user_idx");
            })
            .await?;
    }

    // ---------- Jejak audit & antrean job ----------
    if !tx.schema().has_table("audit_logs").await? {
        tx.schema()
            .create("audit_logs", |table| {
                table.id();
                table.integer("actor_id").nullable();
                table.string("actor_name").default("");
                table.string("actor_position").default("");
                table.string("action");
                table.string("entity_type");
                table.integer("entity_id").nullable();
                table.string("decision").default("");
                table.text("note").default("");
                table.text("metadata_json").default("{}");
                table.timestamps();
                table
                    .index(["entity_type", "entity_id"])
                    .name("audit_logs_entity_idx");
                table.index(["actor_id", "id"]).name("audit_logs_actor_idx");
            })
            .await?;
    }
    if !tx.schema().has_table("jobs").await? {
        tx.schema()
            .create("jobs", |table| {
                table.id();
                table.string("queue").default("default");
                table.string("type");
                table.text("payload_json").default("{}");
                table.string("status").default("pending");
                table.integer("attempts").default(0);
                table.timestamp("available_at").nullable();
                table.timestamp("locked_at").nullable();
                table.timestamp("finished_at").nullable();
                table.text("last_error").nullable();
                table.timestamps();
                table
                    .index(["status", "available_at"])
                    .name("jobs_status_idx");
            })
            .await?;
    }
    Ok(())
}
