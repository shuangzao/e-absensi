use laravel::db::Transaction;

/// Target deep link notifikasi: klik notifikasi membuka konteks
/// tujuan (detail pengajuan/absensi/HR), bukan daftar umum.
/// target_type mis. "attendance", "leave", "overtime",
/// "reimbursements", "announcements", "payslip", "shift_swap";
/// target_id id baris tujuannya. Nullable: notifikasi lama/sistem
/// tanpa target tetap valid, klien memakai type+judul sebagai
/// fallback routing. Idempoten.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    if tx.schema().has_table("notifications").await? {
        if !tx.schema().has_column("notifications", "target_type").await? {
            tx.schema()
                .alter("notifications", |table| {
                    table.string("target_type").nullable();
                })
                .await?;
        }
        if !tx.schema().has_column("notifications", "target_id").await? {
            tx.schema()
                .alter("notifications", |table| {
                    table.big_integer("target_id").nullable();
                })
                .await?;
        }
    }
    Ok(())
}
