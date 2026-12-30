use laravel::db::Transaction;
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    if !tx.schema().has_table("shift_swaps").await? {
        tx.schema().create("shift_swaps", |table| {
            table.id();
            table.foreign_id("requester_id").references("users").cascade_on_delete();
            table.foreign_id("target_user_id").references("users").cascade_on_delete();
            table.string("date");
            table.integer("requester_shift_id").nullable();
            table.integer("target_shift_id").nullable();
            table.text("reason").default("");
            table.string("status").default("pending_target");
            table.timestamp("target_responded_at").nullable();
            table.integer("reviewed_by").nullable();
            table.timestamp("reviewed_at").nullable();
            table.text("review_note").nullable();
            table.timestamps();
        }).await?;
    }
    if !tx.schema().has_table("shift_assignments").await? {
        tx.schema().create("shift_assignments", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("date");
            table.foreign_id("shift_id").constrained();
            table.string("source").default("shift_swap");
            table.integer("swap_id").nullable();
            table.unique(["user_id", "date"]);
            table.timestamps();
        }).await?;
    }
    Ok(())
}
