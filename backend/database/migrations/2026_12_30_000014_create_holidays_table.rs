use laravel::db::Transaction;
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    if !tx.schema().has_table("holidays").await? {
        tx.schema().create("holidays", |table| {
            table.id();
            table.string("date").unique();
            table.string("name");
            table.text("description").default("");
            table.integer("created_by").nullable();
            table.timestamps();
        }).await?;
    }
    Ok(())
}
