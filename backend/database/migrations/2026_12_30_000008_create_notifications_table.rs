use laravel::db::Transaction;
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    if !tx.schema().has_table("notifications").await? {
        tx.schema().create("notifications", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("title");
            table.text("body").default("");
            table.string("type").default("info");
            table.boolean("is_read").default(false);
            table.timestamps();
        }).await?;
    }
    Ok(())
}
