use laravel::db::Transaction;

/// Workflow persetujuan bertingkat: definisi alur per jenis
/// pengajuan, langkah peninjau (atasan langsung / kepala divisi /
/// peran / karyawan tertentu, boleh bersyarat nominal/hari, SLA +
/// eskalasi), instance alur per pengajuan, tugas peninjau per
/// langkah, dan delegasi persetujuan antar-karyawan.
///
/// Idempoten terhadap database production existing: tabel hanya
/// dibuat bila belum ada, data lama tidak disentuh. Pengajuan lama
/// tanpa instance tetap diputuskan jalur satu tingkat lama.
/// Definisi bawaan di-seed aplikasi saat boot (idempoten, hanya
/// bila tabel definisi kosong) agar perusahaan bisa mengubahnya
/// dari dashboard tanpa tertimpa seed berikutnya.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    if !tx.schema().has_table("workflow_definitions").await? {
        tx.schema()
            .create("workflow_definitions", |table| {
                table.id();
                table.string("kind").unique();
                table.string("name");
                // sequential | parallel_all | parallel_any
                table.string("mode").default("sequential");
                table.boolean("is_active").default(true);
                table.integer("created_by").nullable();
                table.integer("updated_by").nullable();
                table.timestamps();
            })
            .await?;
    }
    if !tx.schema().has_table("workflow_steps").await? {
        tx.schema()
            .create("workflow_steps", |table| {
                table.id();
                table.integer("definition_id");
                table.integer("position");
                // supervisor | division_head | role | user
                table.string("approver_type").default("supervisor");
                table.string("approver_role").nullable();
                table.integer("approver_user_id").nullable();
                // Syarat langkah ikut alur (null = selalu ikut).
                table.integer("condition_min_amount").nullable();
                table.integer("condition_min_days").nullable();
                // Batas waktu langkah; lewat = eskalasi.
                table.integer("sla_hours").nullable();
                table.string("escalate_to_role").nullable();
                table.integer("escalate_to_user_id").nullable();
                table.timestamps();
                table
                    .index(["definition_id", "position"])
                    .name("workflow_steps_def_pos_idx");
            })
            .await?;
    }
    if !tx.schema().has_table("workflow_instances").await? {
        tx.schema()
            .create("workflow_instances", |table| {
                table.id();
                table.string("kind");
                table.integer("subject_id");
                table.integer("requester_id");
                table.integer("definition_id").nullable();
                // Snapshot mode saat alur dimulai; mengubah definisi
                // tidak mengubah alur yang sedang berjalan.
                table.string("mode").default("sequential");
                // pending | approved | rejected | cancelled
                table.string("status").default("pending");
                table.integer("current_position").default(1);
                table.integer("total_steps").default(0);
                table.integer("amount").nullable();
                table.integer("days").nullable();
                table.timestamp("completed_at").nullable();
                table.timestamps();
                table.unique(["kind", "subject_id"]);
                table
                    .index(["status", "id"])
                    .name("workflow_instances_status_idx");
                table
                    .index(["requester_id", "status"])
                    .name("workflow_instances_requester_idx");
            })
            .await?;
    }
    if !tx.schema().has_table("workflow_tasks").await? {
        tx.schema()
            .create("workflow_tasks", |table| {
                table.id();
                table.integer("instance_id");
                table.integer("step_id").nullable();
                table.integer("position");
                // waiting (belum giliran, mode berurutan) | pending |
                // approved | rejected | skipped
                table.string("status").default("pending");
                table.integer("assignee_id").nullable();
                table.string("assignee_role").nullable();
                table.timestamp("due_at").nullable();
                table.integer("sla_hours").nullable();
                table.string("escalate_to_role").nullable();
                table.integer("escalate_to_user_id").nullable();
                table.timestamp("escalated_at").nullable();
                table.integer("escalated_to_id").nullable();
                table.string("escalated_to_role").nullable();
                table.integer("decided_by").nullable();
                // Diisi bila diputuskan delegasi atas nama peninjau.
                table.integer("on_behalf_of_id").nullable();
                table.timestamp("decided_at").nullable();
                table.text("note").nullable();
                table.timestamps();
                table
                    .index(["instance_id", "position"])
                    .name("workflow_tasks_instance_idx");
                table
                    .index(["status", "assignee_id"])
                    .name("workflow_tasks_assignee_idx");
                table
                    .index(["status", "due_at"])
                    .name("workflow_tasks_due_idx");
            })
            .await?;
    }
    if !tx.schema().has_table("workflow_delegations").await? {
        tx.schema()
            .create("workflow_delegations", |table| {
                table.id();
                table.integer("delegator_id");
                table.integer("delegate_id");
                // Tanggal WIB inklusif "YYYY-MM-DD".
                table.string("starts_at");
                table.string("ends_at");
                table.text("reason").default("");
                table.boolean("is_active").default(true);
                table.integer("created_by").nullable();
                table.timestamps();
                table
                    .index(["delegator_id", "is_active"])
                    .name("workflow_delegations_delegator_idx");
                table
                    .index(["delegate_id", "is_active"])
                    .name("workflow_delegations_delegate_idx");
            })
            .await?;
    }
    Ok(())
}
