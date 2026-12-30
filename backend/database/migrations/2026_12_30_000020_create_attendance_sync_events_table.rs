use laravel::db::Transaction;
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // Sinkronisasi offline idempoten per client_event_id.
    if !tx.schema().has_table("attendance_sync_events").await? {
        tx.schema().create("attendance_sync_events", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("client_event_id");
            table.string("kind");
            table.string("recorded_at");
            table.string("status");
            table.text("result").default("{}");
            table.integer("attendance_id").nullable();
            table.unique(["user_id", "client_event_id"]);
            table.timestamps();
        }).await?;
    }
    Ok(())
}
