use laravel::db::Transaction;

/// Token perangkat FCM per pengguna (push notification). Token unik
/// global: perangkat yang berganti akun memindahkan kepemilikan,
/// rotasi token di perangkat yang sama membuang baris lama.
/// Cermin skema runtime idempoten di src/services/db.rs.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    if !tx.schema().has_table("push_tokens").await? {
        tx.schema().create("push_tokens", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.text("token").unique();
            table.string("platform").default("android");
            table.string("device_id").nullable();
            table.timestamps();
            table.index(["user_id"]).name("push_tokens_user_idx");
            table
                .index(["user_id", "device_id"])
                .name("push_tokens_user_device_idx");
        }).await?;
    }
    Ok(())
}
