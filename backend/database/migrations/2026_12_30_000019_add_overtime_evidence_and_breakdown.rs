use laravel::db::Transaction;
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    if !tx.schema().has_column("overtimes", "source").await? {
        tx.schema().alter("overtimes", |table| {
            table.string("source").default("manual");
            table.integer("attendance_id").nullable();
            table.integer("minutes").default(0);
            table.string("evidence_selfie_path").nullable();
            table.string("evidence_selfie_hash").nullable();
            table.double("evidence_lat").nullable();
            table.double("evidence_lng").nullable();
            table.big_integer("base_salary_snapshot").default(0);
            table.double("rate_divisor").default(173.0);
            table.double("first_multiplier").default(1.5);
            table.double("next_multiplier").default(2.0);
            table.double("hourly_rate").default(0.0);
            table.double("first_hours").default(0.0);
            table.double("next_hours").default(0.0);
            table.big_integer("first_amount").default(0);
            table.big_integer("next_amount").default(0);
        }).await?;
    }
    Ok(())
}
