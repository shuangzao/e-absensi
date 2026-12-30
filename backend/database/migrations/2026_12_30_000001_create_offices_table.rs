use laravel::db::Transaction;
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    if !tx.schema().has_table("offices").await? {
        tx.schema().create("offices", |table| {
            table.id();
            table.string("name").unique();
            table.string("address").default("");
            table.double("latitude");
            table.double("longitude");
            table.integer("radius_m").default(200);
            table.timestamps();
        }).await?;
    }
    Ok(())
}
