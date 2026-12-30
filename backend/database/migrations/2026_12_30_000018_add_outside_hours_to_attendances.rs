use laravel::db::Transaction;
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    if !tx.schema().has_column("attendances", "outside_reason").await? {
        tx.schema().alter("attendances", |table| {
            table.text("note").nullable();
            table.text("outside_reason").nullable();
            table.string("outside_kind").nullable();
            table.integer("outside_minutes").default(0);
            table.boolean("is_outside_hours").default(false);
        }).await?;
    }
    Ok(())
}
