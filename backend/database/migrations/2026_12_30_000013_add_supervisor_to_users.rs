use laravel::db::Transaction;
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // Jabatan (position) + atasan langsung; role: admin/atasan/karyawan.
    if !tx.schema().has_column("users", "supervisor_id").await? {
        tx.schema().alter("users", |table| {
            table.integer("supervisor_id").nullable();
        }).await?;
    }
    Ok(())
}
