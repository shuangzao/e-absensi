use laravel::db::Transaction;
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    if !tx.schema().has_table("attendances").await? {
        tx.schema().create("attendances", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("office_id").constrained();
            table.integer("shift_id").nullable();
            table.string("date");
            table.timestamp("check_in_at").nullable();
            table.timestamp("check_out_at").nullable();
            table.double("check_in_lat").nullable();
            table.double("check_in_lng").nullable();
            table.double("check_in_distance_m").nullable();
            table.double("check_out_lat").nullable();
            table.double("check_out_lng").nullable();
            table.double("check_out_distance_m").nullable();
            table.string("status").default("hadir");
            table.integer("late_minutes").default(0);
            table.integer("work_minutes").default(0);
            table.string("selfie_in_path").nullable();
            table.string("selfie_in_hash").nullable();
            table.string("selfie_out_path").nullable();
            table.string("selfie_out_hash").nullable();
            table.unique(["user_id", "date"]);
            table.timestamps();
        }).await?;
    }
    Ok(())
}
