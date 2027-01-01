use laravel::db::Transaction;

/// Lifecycle karyawan (diekstrak dari branch payroll v0.2.3
/// TANPA PPh 21/BPJS/THR — dicatat saja atas perintah Dadan):
/// - kolom identitas + status kepegawaian di users (NIK, tempat/
///   tanggal lahir, jenis kelamin, status perkawinan, agama,
///   tanggal bergabung, jenis hubungan kerja, kontrak, masa
///   percobaan, tanggal keluar, status kepegawaian);
/// - tabel keluarga, pendidikan, riwayat peristiwa lifecycle.
/// Idempoten terhadap database production existing.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // ---------- users: identitas + lifecycle ----------
    let user_columns: &[&str] = &[
        "nik",
        "birth_place",
        "birth_date",
        "gender",
        "marital_status",
        "religion",
        "join_date",
        "contract_start",
        "contract_end",
        "probation_end",
        "resign_date",
    ];
    for name in user_columns {
        if tx.schema().has_table("users").await? && !tx.schema().has_column("users", *name).await? {
            let name = (*name).to_string();
            tx.schema()
                .alter("users", move |table| {
                    table.string(&name).nullable();
                })
                .await?;
        }
    }
    for (name, default) in [("employment_type", "pkwtt"), ("employment_status", "aktif")] {
        if tx.schema().has_table("users").await? && !tx.schema().has_column("users", name).await? {
            let (name, default) = (name.to_string(), default.to_string());
            tx.schema()
                .alter("users", move |table| {
                    table.string(&name).default(&default);
                })
                .await?;
        }
    }

    // ---------- keluarga / pendidikan / riwayat lifecycle ----------
    if !tx.schema().has_table("employee_family").await? {
        tx.schema()
            .create("employee_family", |table| {
                table.id();
                table
                    .foreign_id("user_id")
                    .constrained()
                    .cascade_on_delete();
                table.string("name");
                table.string("relation").default("anak");
                table.string("birth_date").nullable();
                table.string("occupation").nullable();
                table.boolean("is_dependent").default(false);
                table.timestamps();
                table.index(["user_id"]).name("employee_family_user_idx");
            })
            .await?;
    }
    if !tx.schema().has_table("employee_education").await? {
        tx.schema()
            .create("employee_education", |table| {
                table.id();
                table
                    .foreign_id("user_id")
                    .constrained()
                    .cascade_on_delete();
                table.string("level").default("s1");
                table.string("institution").default("");
                table.string("major").nullable();
                table.integer("graduation_year").nullable();
                table.timestamps();
                table.index(["user_id"]).name("employee_education_user_idx");
            })
            .await?;
    }
    if !tx.schema().has_table("employee_lifecycle_events").await? {
        tx.schema()
            .create("employee_lifecycle_events", |table| {
                table.id();
                table
                    .foreign_id("user_id")
                    .constrained()
                    .cascade_on_delete();
                table.string("event_type");
                table.string("effective_date");
                table.string("from_value").nullable();
                table.string("to_value").nullable();
                table.text("note").nullable();
                table.integer("created_by").nullable();
                table.timestamps();
                table
                    .index(["user_id", "effective_date"])
                    .name("lifecycle_events_user_idx");
            })
            .await?;
    }
    Ok(())
}
