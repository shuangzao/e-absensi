use laravel::db::Transaction;
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // Anti titip absen: satu akun terikat satu perangkat.
    if !tx.schema().has_column("users", "device_id").await? {
        tx.schema().alter("users", |table| {
            table.string("device_id").nullable();
            table.timestamp("device_bound_at").nullable();
            table.boolean("device_flagged").default(false);
        }).await?;
    }
    if !tx.schema().has_column("tokens", "device_id").await? {
        tx.schema().alter("tokens", |table| {
            table.string("device_id").nullable();
        }).await?;
    }
    if !tx.schema().has_column("attendances", "device_id").await? {
        tx.schema().alter("attendances", |table| {
            table.string("device_id").nullable();
        }).await?;
    }
    Ok(())
}
