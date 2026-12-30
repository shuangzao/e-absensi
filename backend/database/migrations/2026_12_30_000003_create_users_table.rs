use laravel::db::Transaction;
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    if !tx.schema().has_table("users").await? {
        tx.schema().create("users", |table| {
            table.id();
            table.string("name");
            table.string("username").unique();
            table.string("email").nullable();
            table.string("password_hash");
            table.string("google_sub").nullable();
            table.string("role").default("karyawan");
            table.string("position").default("Karyawan");
            table.integer("office_id").nullable();
            table.integer("shift_id").nullable();
            table.big_integer("base_salary").default(5000000);
            table.timestamps();
        }).await?;
    }
    Ok(())
}
