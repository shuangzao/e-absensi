use laravel::db::Transaction;
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    if !tx.schema().has_table("leave_requests").await? {
        tx.schema().create("leave_requests", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("type");
            table.string("start_date");
            table.string("end_date");
            table.text("reason").default("");
            table.string("status").default("pending");
            table.timestamps();
        }).await?;
    }
    Ok(())
}
