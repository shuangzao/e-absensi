//! Aturan murni fitur HR v0.2.0: label persetujuan audit, cek
//! pakaian formal pendaftaran wajah, tumpang tindih WFH, transisi
//! status tugas, dan total komponen slip gaji. Tanpa DB/HTTP agar
//! bisa diuji unit.

use serde_json::{json, Value};

/// Format jejak persetujuan yang ditampilkan ke karyawan, mis.
/// "Disetujui oleh Budi Santoso (Manager Operasional)".
/// Jabatan kosong diganti label role agar tidak tampil "()".
pub fn decision_label(decision: &str, actor_name: &str, actor_position: &str) -> String {
    let verb = match decision {
        "approved" | "disetujui" | "approve" => "Disetujui",
        "rejected" | "ditolak" | "reject" => "Ditolak",
        "paid" | "dibayar" => "Dibayar",
        other => other,
    };
    let name = actor_name.trim();
    let name = if name.is_empty() { "Admin" } else { name };
    let position = actor_position.trim();
    if position.is_empty() {
        format!("{verb} oleh {name}")
    } else {
        format!("{verb} oleh {name} ({position})")
    }
}

fn flag(body: &Value, keys: &[&str]) -> Option<bool> {
    // Bentuk 1: objek formal_checks {formal_attire: true, ...}.
    // Bentuk 2: array formal_checks ["formal_attire", ...] = yang lolos.
    // Bentuk 3: flag di level atas body.
    if let Some(list) = body["formal_checks"].as_array() {
        let passed: Vec<&str> = list.iter().filter_map(Value::as_str).collect();
        // Absen dari array = belum diperiksa (None); cek wajib
        // yang absen tetap ditolak cabang required di pemanggil.
        return keys.iter().any(|k| passed.contains(k)).then_some(true);
    }
    for scope in [&body["formal_checks"], body] {
        for key in keys {
            if let Some(v) = scope[key].as_bool() {
                return Some(v);
            }
        }
    }
    None
}

/// Evaluasi cek formal dari klien (ML Kit di Android menilai
/// pakaian/latar; server menegakkan flag-nya, bukan menebak foto).
/// Wajib lolos: pakaian formal, latar polos, wajah di tengah,
/// pencahayaan baik. Tanpa topi/kacamata hitam/masker wajib lolos
/// bila klien mengirim flag-nya. Mengembalikan ringkasan cek untuk
/// disimpan, atau pesan penolakan bahasa Indonesia.
pub fn evaluate_formal_checks(body: &Value) -> Result<Value, String> {
    // Klien Android memvalidasi pose formal di kamera lalu mengirim
    // flag tunggal formal/formal_face. Terima sebagai ringkasan,
    // kecuali ada flag rinci yang eksplisit false di bawah.
    let formal_flag = body["formal"]
        .as_bool()
        .or_else(|| body["formal_face"].as_bool());
    if formal_flag == Some(false) {
        return Err(
            "Foto pendaftaran belum formal. Ikuti panduan pose formal lalu coba lagi.".to_string(),
        );
    }
    if formal_flag == Some(true) && body["formal_checks"].is_null() {
        return Ok(json!({"formal": true, "source": "client_formal_flag"}));
    }
    let checks: [(&str, &[&str], bool, &str); 7] = [
        (
            "formal_attire",
            &[
                "formal_attire",
                "pakaian_formal",
                "is_formal",
                "formal_clothing",
            ],
            true,
            "Pakaian belum formal. Pakai kemeja/blus formal lalu daftar wajah lagi.",
        ),
        (
            "plain_background",
            &["plain_background", "background_plain", "latar_polos"],
            true,
            "Latar belakang harus polos dan terang saat pendaftaran wajah.",
        ),
        (
            "face_centered",
            &["face_centered", "wajah_di_tengah", "centered"],
            true,
            "Posisikan wajah di tengah bingkai saat pendaftaran wajah.",
        ),
        (
            "good_lighting",
            &["good_lighting", "lighting_ok", "pencahayaan_baik"],
            true,
            "Pencahayaan kurang baik. Cari tempat terang lalu daftar wajah lagi.",
        ),
        (
            "no_hat",
            &["no_hat", "tanpa_topi"],
            false,
            "Lepas topi/penutup kepala non-religius saat pendaftaran wajah.",
        ),
        (
            "no_sunglasses",
            &["no_sunglasses", "tanpa_kacamata_hitam"],
            false,
            "Lepas kacamata hitam saat pendaftaran wajah.",
        ),
        (
            "no_mask",
            &["no_mask", "tanpa_masker"],
            false,
            "Lepas masker saat pendaftaran wajah.",
        ),
    ];
    let mut summary = serde_json::Map::new();
    for (name, keys, required, message) in checks {
        match flag(body, keys) {
            Some(true) => {
                summary.insert(name.to_string(), json!(true));
            }
            Some(false) => return Err(message.to_string()),
            None if required => {
                return Err("Pemeriksaan pakaian formal wajib untuk pendaftaran wajah. \
                     Perbarui aplikasi lalu daftar wajah dengan pakaian formal, latar polos, \
                     wajah di tengah, dan pencahayaan baik."
                    .to_string());
            }
            None => {
                summary.insert(name.to_string(), Value::Null);
            }
        }
    }
    Ok(Value::Object(summary))
}

/// Dua rentang tanggal inklusif tumpang tindih? (string YYYY-MM-DD
/// bisa dibandingkan leksikografis).
pub fn date_ranges_overlap(a_start: &str, a_end: &str, b_start: &str, b_end: &str) -> bool {
    a_start <= b_end && b_start <= a_end
}

/// Transisi status tugas yang sah dari sisi karyawan/atasan.
/// Status: todo -> in_progress -> submitted -> done / revision;
/// revision -> in_progress/submitted; cancelled dari mana pun
/// kecuali done (hanya pemberi tugas, dicek handler).
pub fn task_transition_allowed(from: &str, to: &str) -> bool {
    matches!(
        (from, to),
        ("todo", "in_progress")
            | ("todo", "submitted")
            | ("in_progress", "submitted")
            | ("in_progress", "todo")
            | ("submitted", "done")
            | ("submitted", "revision")
            | ("revision", "in_progress")
            | ("revision", "submitted")
            | (_, "cancelled")
    ) && from != "done"
}

/// Batas nominal satu komponen / total slip (rupiah): jauh di
/// atas gaji wajar, jauh di bawah overflow i64.
pub const PAYSLIP_COMPONENT_MAX: i64 = 1_000_000_000_000;
pub const PAYSLIP_TOTAL_MAX: i64 = 10_000_000_000_000;

/// Total komponen slip gaji: komponen bertipe earning menambah,
/// deduction mengurangi. Mengembalikan (gross, deduction, net),
/// atau None bila nominal tidak sah / overflow (checked
/// arithmetic; handler menolak dengan 422, bukan wrap/panic).
pub fn payslip_totals(components: &Value) -> Option<(i64, i64, i64)> {
    let items = components.as_array()?;
    if items.is_empty() || items.len() > 100 {
        return None;
    }
    let mut gross = 0i64;
    let mut deduction = 0i64;
    for item in items {
        let amount = item["amount"].as_i64()?;
        if !(0..=PAYSLIP_COMPONENT_MAX).contains(&amount) {
            return None;
        }
        match item["type"].as_str().unwrap_or("earning") {
            "deduction" | "potongan" => {
                deduction = deduction.checked_add(amount)?;
            }
            "earning" | "pendapatan" => {
                gross = gross.checked_add(amount)?;
            }
            _ => return None,
        }
        if gross > PAYSLIP_TOTAL_MAX || deduction > PAYSLIP_TOTAL_MAX {
            return None;
        }
    }
    let net = gross.checked_sub(deduction)?;
    Some((gross, deduction, net))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn label_persetujuan_memuat_nama_dan_jabatan() {
        assert_eq!(
            decision_label("disetujui", "Budi Santoso", "Manager Operasional"),
            "Disetujui oleh Budi Santoso (Manager Operasional)"
        );
        assert_eq!(decision_label("ditolak", "Sari", ""), "Ditolak oleh Sari");
        assert_eq!(
            decision_label("approved", "", "HR"),
            "Disetujui oleh Admin (HR)"
        );
    }

    #[test]
    fn formal_lengkap_lolos_kurang_ditolak() {
        let ok = json!({"formal_checks": {
            "formal_attire": true, "plain_background": true,
            "face_centered": true, "good_lighting": true, "no_mask": true
        }});
        assert!(evaluate_formal_checks(&ok).is_ok());
        let kasual = json!({"formal_checks": {
            "formal_attire": false, "plain_background": true,
            "face_centered": true, "good_lighting": true
        }});
        assert!(evaluate_formal_checks(&kasual).is_err());
        // Tanpa flag sama sekali (klien lama) juga ditolak.
        assert!(evaluate_formal_checks(&json!({})).is_err());
        let array = json!({"formal_checks": [
            "formal_attire", "plain_background", "face_centered", "good_lighting"
        ]});
        assert!(evaluate_formal_checks(&array).is_ok());
        assert!(evaluate_formal_checks(&json!({"formal": true, "formal_face": true})).is_ok());
        assert!(evaluate_formal_checks(&json!({"formal": false})).is_err());
    }

    #[test]
    fn wfh_overlap_dan_transisi_tugas() {
        assert!(date_ranges_overlap(
            "2027-01-04",
            "2027-01-05",
            "2027-01-05",
            "2027-01-06"
        ));
        assert!(!date_ranges_overlap(
            "2027-01-04",
            "2027-01-05",
            "2027-01-06",
            "2027-01-07"
        ));
        assert!(task_transition_allowed("todo", "in_progress"));
        assert!(task_transition_allowed("submitted", "done"));
        assert!(!task_transition_allowed("done", "in_progress"));
        assert!(!task_transition_allowed("todo", "done"));
    }

    #[test]
    fn total_slip_gaji() {
        let components = json!([
            {"name": "Gaji pokok", "type": "earning", "amount": 5_000_000},
            {"name": "Tunjangan", "type": "earning", "amount": 500_000},
            {"name": "BPJS", "type": "deduction", "amount": 100_000}
        ]);
        assert_eq!(
            payslip_totals(&components),
            Some((5_500_000, 100_000, 5_400_000))
        );
    }

    #[test]
    fn total_slip_overflow_dan_nominal_aneh_ditolak() {
        let huge = json!([
            {"type": "earning", "amount": i64::MAX},
            {"type": "earning", "amount": i64::MAX}
        ]);
        assert_eq!(payslip_totals(&huge), None);
        assert_eq!(
            payslip_totals(&json!([{"type":"earning","amount":-1}])),
            None
        );
        assert_eq!(
            payslip_totals(&json!([{"type":"misterius","amount":1}])),
            None
        );
        assert_eq!(payslip_totals(&json!([])), None);
    }
}
