use laravel::db::Transaction;

/// v0.2.3 kontrak field HR + unggahan terproteksi:
/// - tabel `uploads`: metadata unggahan `POST /api/uploads`
///   (pemilik, purpose, nama tampil, berkas privat, mime, ukuran)
///   agar `attachment_url` bisa divalidasi milik pengguna +
///   purpose terkait, bukan URL eksternal/path sembarang;
/// - kolom lampiran seragam `attachment_name/path/mime/size`
///   pada resource yang belum punya (pengumuman, aset, pinjaman
///   aset, survei, WFH, sesi lembur, slip gaji) dan
///   `attachment_size`/`evidence_size` pada yang sudah punya
///   nama/path/mime (reimbursement, izin, lembur manual, tugas,
///   progress) agar kontrak `attachment_*` lengkap;
/// - field kontrak yang belum ada kolomnya: prioritas
///   pengumuman, deskripsi/tanggal berlaku/visibilitas dokumen,
///   tanggal + hasil laporan progress.
///
/// Semua idempoten: tabel/kolom hanya dibuat bila belum ada,
/// aman dijalankan ulang di database production existing.
/// Nilai lama tidak diubah; kolom baru nullable/default kosong
/// sehingga baris lama tetap terbaca (presenter membersihkan
/// null/kosong dari respons).
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    if !tx.schema().has_table("uploads").await? {
        tx.schema()
            .create("uploads", |table| {
                table.id();
                table
                    .foreign_id("user_id")
                    .constrained()
                    .cascade_on_delete();
                table.string("purpose").default("attachment");
                table.string("filename");
                // Nama berkas privat di storage existing
                // (`private/uploads/...`), unik, acak, tidak
                // pernah dikirim mentah ke klien.
                table.string("stored_path").unique();
                table.string("mime").default("application/octet-stream");
                table.big_integer("size_bytes").default(0);
                table.timestamps();
                table
                    .index(["user_id", "purpose"])
                    .name("uploads_user_purpose_idx");
            })
            .await?;
    }

    // (tabel, kolom, jenis) — jenis: "string" nullable,
    // "text" default "", "big" nullable, "string_default:<v>".
    let columns: &[(&str, &str, &str)] = &[
        // Tugas + progress: bukti lama evidence_* menjadi
        // attachment_* di presenter; tinggal ukurannya.
        ("tasks", "evidence_size", "big"),
        ("task_progress_reports", "evidence_size", "big"),
        ("task_progress_reports", "report_date", "string"),
        ("task_progress_reports", "result", "text"),
        // Pengumuman: prioritas + lampiran.
        ("announcements", "priority", "string_default:normal"),
        ("announcements", "attachment_name", "string"),
        ("announcements", "attachment_path", "string"),
        ("announcements", "attachment_mime", "string"),
        ("announcements", "attachment_size", "big"),
        // Dokumen karyawan: deskripsi, tanggal berlaku,
        // visibilitas (private|company).
        ("employee_documents", "description", "text"),
        ("employee_documents", "effective_at", "string"),
        ("employee_documents", "visibility", "string_default:private"),
        // Reimbursement / izin / lembur manual: ukuran lampiran.
        ("reimbursements", "attachment_size", "big"),
        ("leave_requests", "attachment_size", "big"),
        ("overtimes", "attachment_size", "big"),
        // Aset + peminjaman: lampiran (foto/kondisi/serah terima).
        ("assets", "attachment_name", "string"),
        ("assets", "attachment_path", "string"),
        ("assets", "attachment_mime", "string"),
        ("assets", "attachment_size", "big"),
        ("asset_loans", "attachment_name", "string"),
        ("asset_loans", "attachment_path", "string"),
        ("asset_loans", "attachment_mime", "string"),
        ("asset_loans", "attachment_size", "big"),
        // Survei, WFH, sesi lembur, slip gaji: lampiran.
        ("surveys", "attachment_name", "string"),
        ("surveys", "attachment_path", "string"),
        ("surveys", "attachment_mime", "string"),
        ("surveys", "attachment_size", "big"),
        ("wfh_requests", "attachment_name", "string"),
        ("wfh_requests", "attachment_path", "string"),
        ("wfh_requests", "attachment_mime", "string"),
        ("wfh_requests", "attachment_size", "big"),
        ("overtime_sessions", "attachment_name", "string"),
        ("overtime_sessions", "attachment_path", "string"),
        ("overtime_sessions", "attachment_mime", "string"),
        ("overtime_sessions", "attachment_size", "big"),
        ("payslips", "attachment_name", "string"),
        ("payslips", "attachment_path", "string"),
        ("payslips", "attachment_mime", "string"),
        ("payslips", "attachment_size", "big"),
    ];
    for (table_name, column, kind) in columns {
        if !tx.schema().has_table(*table_name).await?
            || tx.schema().has_column(*table_name, *column).await?
        {
            continue;
        }
        let column = *column;
        match *kind {
            "big" => {
                tx.schema()
                    .alter(*table_name, |table| {
                        table.big_integer(column).nullable();
                    })
                    .await?;
            }
            "text" => {
                tx.schema()
                    .alter(*table_name, |table| {
                        table.text(column).default("");
                    })
                    .await?;
            }
            other if other.starts_with("string_default:") => {
                let default = other.trim_start_matches("string_default:").to_string();
                tx.schema()
                    .alter(*table_name, |table| {
                        table.string(column).default(default.as_str());
                    })
                    .await?;
            }
            _ => {
                tx.schema()
                    .alter(*table_name, |table| {
                        table.string(column).nullable();
                    })
                    .await?;
            }
        }
    }
    Ok(())
}
