use laravel::db::Transaction;
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // Jejak approval admin atas pengajuan izin/cuti dan lembur.
    if !tx.schema().has_column("leave_requests", "reviewed_by").await? {
        tx.schema().alter("leave_requests", |table| {
            table.integer("reviewed_by").nullable();
            table.timestamp("reviewed_at").nullable();
            table.text("review_note").nullable();
        }).await?;
    }
    if !tx.schema().has_column("overtimes", "reviewed_by").await? {
        tx.schema().alter("overtimes", |table| {
            table.integer("reviewed_by").nullable();
            table.timestamp("reviewed_at").nullable();
            table.text("review_note").nullable();
        }).await?;
    }
    Ok(())
}
