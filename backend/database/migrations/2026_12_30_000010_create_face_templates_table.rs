use laravel::db::Transaction;
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    if !tx.schema().has_table("face_templates").await? {
        tx.schema().create("face_templates", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.text("template");
            table.string("template_hash");
            table.string("selfie_hash").nullable();
            table.integer("dimension").default(0);
            table.string("mode").default("landmark");
            table.integer("template_version").default(1);
            table.unique(["user_id"]);
            table.timestamps();
        }).await?;
    }
    if !tx.schema().has_column("attendances", "face_score").await? {
        tx.schema().alter("attendances", |table| {
            table.double("face_score").nullable();
            table.boolean("face_verified").default(false);
        }).await?;
    }
    Ok(())
}
