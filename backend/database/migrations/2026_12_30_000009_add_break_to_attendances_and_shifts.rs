use laravel::db::Transaction;
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // Jam istirahat: jendela + durasi baku per shift, realisasi per absensi.
    if !tx.schema().has_column("shifts", "break_start_time").await? {
        tx.schema().alter("shifts", |table| {
            table.string("break_start_time").default("12:00");
            table.string("break_end_time").default("13:00");
            table.integer("break_duration_minutes").default(60);
        }).await?;
    }
    if !tx.schema().has_column("attendances", "break_start_at").await? {
        tx.schema().alter("attendances", |table| {
            table.timestamp("break_start_at").nullable();
            table.timestamp("break_end_at").nullable();
            table.integer("break_minutes").default(0);
        }).await?;
    }
    Ok(())
}
