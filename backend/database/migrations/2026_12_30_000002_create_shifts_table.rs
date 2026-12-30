use laravel::db::Transaction;
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    if !tx.schema().has_table("shifts").await? {
        tx.schema().create("shifts", |table| {
            table.id();
            table.string("name").unique();
            table.string("start_time");
            table.string("end_time");
            table.integer("late_tolerance_minutes").default(15);
            table.timestamps();
        }).await?;
    }
    Ok(())
}
