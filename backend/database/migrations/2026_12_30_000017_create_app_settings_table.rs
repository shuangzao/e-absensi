use laravel::db::Transaction;
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // Tarif lembur yang bisa diubah admin (divisor/pengali).
    if !tx.schema().has_table("app_settings").await? {
        tx.schema().create("app_settings", |table| {
            table.string("key").primary();
            table.string("value");
            table.timestamps();
        }).await?;
    }
    Ok(())
}
