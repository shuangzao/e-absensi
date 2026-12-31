use laravel::db::Transaction;

/// v0.2.3 integrasi field mobile + dashboard Astryx:
/// status divisi, lokasi aset, metode pembayaran reimbursement,
/// kantor asal WFH, rencana + lokasi absen lembur, dan lampiran
/// tukar shift, bukti pembayaran, bukti pengembalian aset,
/// lampiran respons survei, dan snapshot divisi dokumen.
/// Semua idempoten dan nilai lama dipertahankan.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    let columns: &[(&str, &str, &str)] = &[
        ("divisions", "status", "string_default:active"),
        ("assets", "location", "text"),
        ("reimbursements", "payment_method", "string_default:transfer"),
        ("wfh_requests", "office_id", "integer"),
        ("overtime_sessions", "planned_date", "string"),
        ("overtime_sessions", "planned_start_time", "string"),
        ("overtime_sessions", "planned_end_time", "string"),
        ("overtime_sessions", "location_note", "text"),
        ("shift_swaps", "attachment_name", "string"),
        ("shift_swaps", "attachment_path", "string"),
        ("shift_swaps", "attachment_mime", "string"),
        ("shift_swaps", "attachment_size", "big"),
        ("employee_documents", "division_id", "integer"),
        ("reimbursements", "payment_proof_name", "string"),
        ("reimbursements", "payment_proof_path", "string"),
        ("reimbursements", "payment_proof_mime", "string"),
        ("reimbursements", "payment_proof_size", "big"),
        ("asset_loans", "return_attachment_name", "string"),
        ("asset_loans", "return_attachment_path", "string"),
        ("asset_loans", "return_attachment_mime", "string"),
        ("asset_loans", "return_attachment_size", "big"),
        ("survey_responses", "attachment_name", "string"),
        ("survey_responses", "attachment_path", "string"),
        ("survey_responses", "attachment_mime", "string"),
        ("survey_responses", "attachment_size", "big"),
    ];
    for (table_name, column, kind) in columns {
        if !tx.schema().has_table(*table_name).await?
            || tx.schema().has_column(*table_name, *column).await?
        {
            continue;
        }
        let column = *column;
        match *kind {
            "integer" => {
                tx.schema()
                    .alter(*table_name, |table| {
                        table.integer(column).nullable();
                    })
                    .await?;
            }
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
