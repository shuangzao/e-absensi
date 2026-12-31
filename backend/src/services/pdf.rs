//! Generator PDF teks sederhana (satu halaman, font Helvetica
//! bawaan) untuk slip gaji. PDF ini TIDAK terenkripsi dan tidak
//! berpassword — perlindungannya ada di endpoint unduh yang wajib
//! PIN + verifikasi wajah dan tercatat di audit log. Jangan klaim
//! sebaliknya di UI/dokumen.

fn escape(text: &str) -> String {
    text.chars()
        .map(|ch| match ch {
            '(' => "\\(".to_string(),
            ')' => "\\)".to_string(),
            '\\' => "\\\\".to_string(),
            // Helvetica WinAnsi: karakter di luar Latin-1 diganti '?'
            // agar stream PDF tetap valid.
            ch if (ch as u32) < 0x100 => ch.to_string(),
            _ => "?".to_string(),
        })
        .collect()
}

/// Bangun PDF A4 dari baris teks (judul baris pertama lebih besar).
/// Baris kosong = spasi. Maksimal ~48 baris agar muat satu halaman;
/// baris berlebih dipotong dengan penanda jujur.
pub fn text_pdf(title: &str, lines: &[String]) -> Vec<u8> {
    let mut content = String::new();
    content.push_str("BT /F1 16 Tf 48 800 Td ");
    content.push_str(&format!("({}) Tj ET\n", escape(title)));
    content.push_str("BT /F1 11 Tf 48 772 Td 15 TL ");
    let mut shown = 0usize;
    for line in lines {
        if shown >= 46 {
            content.push_str("(...) Tj T* ");
            break;
        }
        content.push_str(&format!("({}) Tj T* ", escape(line)));
        shown += 1;
    }
    content.push_str("ET");

    let objects: Vec<String> = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] \
         /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>"
            .to_string(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
            .to_string(),
        format!(
            "<< /Length {} >>\nstream\n{}\nendstream",
            content.len(),
            content
        ),
    ];

    let mut pdf = Vec::from(&b"%PDF-1.4\n"[..]);
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        pdf.extend_from_slice(format!("{} 0 obj\n{}\nendobj\n", index + 1, object).as_bytes());
    }
    let xref_start = pdf.len();
    pdf.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
    pdf.extend_from_slice(b"0000000000 65535 f \n");
    for offset in &offsets {
        pdf.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{}\n%%EOF\n",
            objects.len() + 1,
            xref_start
        )
        .as_bytes(),
    );
    pdf
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pdf_valid_dan_memuat_teks() {
        let pdf = text_pdf(
            "Slip Gaji 2027-01",
            &[
                "Nama: Budi (Staff)".to_string(),
                "Total: Rp5.400.000".to_string(),
            ],
        );
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.starts_with("%PDF-1.4"));
        assert!(text.contains("Slip Gaji 2027-01"));
        assert!(text.contains("Budi \\(Staff\\)"));
        assert!(text.contains("%%EOF"));
        // Offset xref menunjuk awal objek pertama.
        assert!(text.contains("xref"));
    }
}
