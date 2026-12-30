use laravel::db::Transaction;
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // PIN wajah 6 digit (hash) + pengajuan ganti wajah pending admin.
    if !tx.schema().has_column("face_templates", "pin_hash").await? {
        tx.schema().alter("face_templates", |table| {
            table.string("pin_hash").nullable();
        }).await?;
    }
    if !tx.schema().has_table("face_change_requests").await? {
        tx.schema().create("face_change_requests", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.text("new_template");
            table.string("new_template_hash");
            table.string("selfie_hash").nullable();
            table.integer("dimension").default(0);
            table.string("mode").default("landmark");
            table.integer("template_version").default(1);
            table.string("status").default("pending");
            table.integer("reviewed_by").nullable();
            table.timestamp("reviewed_at").nullable();
            table.text("review_note").nullable();
            table.timestamps();
        }).await?;
    }
    Ok(())
}
