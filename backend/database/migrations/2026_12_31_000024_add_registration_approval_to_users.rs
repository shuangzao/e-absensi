use laravel::db::Transaction;

/// Pendaftaran akun menunggu persetujuan admin. Akun lama bawaan
/// `approved` agar upgrade tidak mengunci karyawan yang sudah aktif.
/// Nomor 000024: 000023 dipakai paritas skema ORM bawaan.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    if !tx.schema().has_column("users", "account_status").await? {
        tx.schema()
            .alter("users", |table| {
                table.string("account_status").default("approved");
                table.integer("registration_reviewed_by").nullable();
                table.timestamp("registration_reviewed_at").nullable();
                table.text("registration_review_note").nullable();
            })
            .await?;
    }
    let existing = tx.schema().indexes("users").await?;
    if !existing
        .iter()
        .any(|index| index.name == "users_account_status_idx")
    {
        tx.schema()
            .alter("users", |table| {
                table
                    .index(["account_status", "id"])
                    .name("users_account_status_idx");
            })
            .await?;
    }
    Ok(())
}
