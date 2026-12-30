use laravel::db::Transaction;
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    if !tx.schema().has_table("overtimes").await? {
        tx.schema().create("overtimes", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("date");
            table.string("start_time");
            table.string("end_time");
            table.double("hours").default(0);
            table.text("reason").default("");
            table.string("status").default("pending");
            table.big_integer("amount").default(0);
            table.timestamps();
        }).await?;
    }
    Ok(())
}
