//! Kontrak field HR v0.2.3 (murni, tanpa DB/HTTP): enum
//! kategori/status/prioritas/audiens/purpose unggahan beserta
//! label manusiawi Indonesia, pembersihan metadata
//! null/kosong/mentah dari respons, dan parsing
//! `attachment_url` yang hanya menerima unggahan server ini.
//!
//! Tujuannya: mobile + dashboard tidak mengetik ID manual dan
//! tidak menampilkan metadata mentah/null — pilihan datang dari
//! `GET /api/hr/options`, label datang dari presenter.

use serde_json::{Map, Value, json};

use super::rbac::Role;

/// Satu pilihan enum untuk dropdown: nilai tersimpan + label.
pub fn option(value: &str, label: &str) -> Value {
    json!({"value": value, "label": label})
}

pub fn options(pairs: &[(&str, &str)]) -> Vec<Value> {
    pairs.iter().map(|(v, l)| option(v, l)).collect()
}

// ---------- Prioritas ----------

pub const PRIORITIES: [(&str, &str); 4] = [
    ("low", "Rendah"),
    ("normal", "Normal"),
    ("high", "Tinggi"),
    ("urgent", "Mendesak"),
];

pub fn valid_priority(value: &str) -> bool {
    PRIORITIES.iter().any(|(v, _)| *v == value)
}

pub fn priority_label(value: &str) -> &str {
    PRIORITIES
        .iter()
        .find(|(v, _)| *v == value)
        .map(|(_, l)| *l)
        .unwrap_or("Normal")
}

// ---------- Audiens pengumuman ----------

pub const AUDIENCES: [(&str, &str); 3] = [
    ("all", "Semua Karyawan"),
    ("division", "Divisi"),
    ("office", "Kantor"),
];

pub fn valid_audience(value: &str) -> bool {
    AUDIENCES.iter().any(|(v, _)| *v == value)
}

pub fn audience_label(value: &str) -> &str {
    AUDIENCES
        .iter()
        .find(|(v, _)| *v == value)
        .map(|(_, l)| *l)
        .unwrap_or("Semua Karyawan")
}

// ---------- Kategori per resource ----------

pub const DOCUMENT_CATEGORIES: [(&str, &str); 7] = [
    ("umum", "Umum"),
    ("identitas", "Identitas"),
    ("kontrak_kerja", "Kontrak Kerja"),
    ("sertifikat", "Sertifikat"),
    ("kebijakan", "Kebijakan Perusahaan"),
    ("surat", "Surat"),
    ("lainnya", "Lainnya"),
];

pub const REIMBURSEMENT_CATEGORIES: [(&str, &str); 8] = [
    ("umum", "Umum"),
    ("transportasi", "Transportasi"),
    ("makan", "Makan"),
    ("akomodasi", "Akomodasi"),
    ("kesehatan", "Kesehatan"),
    ("komunikasi", "Komunikasi"),
    ("perlengkapan", "Perlengkapan"),
    ("lainnya", "Lainnya"),
];

pub const ASSET_CATEGORIES: [(&str, &str); 6] = [
    ("umum", "Umum"),
    ("elektronik", "Elektronik"),
    ("kendaraan", "Kendaraan"),
    ("furnitur", "Furnitur"),
    ("peralatan", "Peralatan"),
    ("lainnya", "Lainnya"),
];

/// Daftar kategori kanonik resource; kosong = resource tidak
/// memakai kategori.
pub fn categories_for(resource: &str) -> &'static [(&'static str, &'static str)] {
    match resource {
        "documents" => &DOCUMENT_CATEGORIES,
        "reimbursements" => &REIMBURSEMENT_CATEGORIES,
        "assets" => &ASSET_CATEGORIES,
        _ => &[],
    }
}

/// Normalisasi kategori kiriman klien: trim + huruf kecil +
/// spasi/strip menjadi `_`. Mengembalikan nilai kanonik bila
/// dikenal resource itu, selain itu `None` (handler menolak
/// 422; kategori bebas lama di database tetap terbaca, hanya
/// kiriman baru yang wajib kanonik).
pub fn normalize_category(resource: &str, raw: &str) -> Option<&'static str> {
    let normalized: String = raw
        .trim()
        .to_lowercase()
        .chars()
        .map(|ch| if ch == ' ' || ch == '-' { '_' } else { ch })
        .collect();
    if let Some(found) = categories_for(resource)
        .iter()
        .find(|(v, _)| *v == normalized)
        .map(|(v, _)| *v)
    {
        return Some(found);
    }
    // Alias klien lama (dashboard/Android sebelum options
    // kanonik) dipetakan ke kategori kanonik terdekat, bukan
    // ditolak/dihilangkan diam-diam.
    match (resource, normalized.as_str()) {
        ("documents", "ktp" | "kk" | "npwp" | "kartu_keluarga") => Some("identitas"),
        ("documents", "ijazah") => Some("sertifikat"),
        ("documents", "kontrak") => Some("kontrak_kerja"),
        ("reimbursements", "transport") => Some("transportasi"),
        ("reimbursements", "konsumsi") => Some("makan"),
        ("reimbursements", "penginapan") => Some("akomodasi"),
        ("reimbursements", "peralatan") => Some("perlengkapan"),
        ("reimbursements", "operasional") => Some("umum"),
        ("assets", "peralatan_it" | "peralatan_kantor" | "mesin_peralatan" | "mesin") => {
            Some("peralatan")
        }
        ("assets", "perabotan") => Some("furnitur"),
        _ => None,
    }
}

pub fn category_label(resource: &str, value: &str) -> String {
    categories_for(resource)
        .iter()
        .find(|(v, _)| *v == value)
        .map(|(_, l)| (*l).to_string())
        .unwrap_or_else(|| {
            // Kategori lama bebas: tampilkan apa adanya dengan
            // huruf awal besar, bukan mentah snake_case.
            let text = value.replace('_', " ");
            let mut chars = text.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => "Umum".to_string(),
            }
        })
}

// ---------- Status per resource ----------

pub fn statuses_for(resource: &str) -> Vec<Value> {
    match resource {
        "tasks" => options(&[
            ("todo", "Belum Dikerjakan"),
            ("in_progress", "Sedang Dikerjakan"),
            ("submitted", "Menunggu Review"),
            ("done", "Selesai"),
            ("revision", "Perlu Revisi"),
            ("cancelled", "Dibatalkan"),
        ]),
        "progress" => options(&[
            ("in_progress", "Berjalan"),
            ("submitted", "Menunggu Review"),
            ("disetujui", "Disetujui"),
            ("ditolak", "Ditolak"),
        ]),
        "announcements" => options(&[
            ("draft", "Draf"),
            ("published", "Diterbitkan"),
            ("archived", "Diarsipkan"),
        ]),
        "wfh" | "overtime-sessions" | "overtime" | "leave" => options(&[
            ("pending", "Menunggu Persetujuan"),
            ("disetujui", "Disetujui"),
            ("ditolak", "Ditolak"),
        ]),
        "reimbursements" => options(&[
            ("pending", "Menunggu Persetujuan"),
            ("disetujui", "Disetujui"),
            ("ditolak", "Ditolak"),
            ("paid", "Dibayar"),
        ]),
        "assets" => options(&[
            ("available", "Tersedia"),
            ("borrowed", "Sedang Dipinjam"),
            ("maintenance", "Perawatan"),
            ("retired", "Pensiun"),
        ]),
        "asset-loans" => options(&[
            ("borrowed", "Sedang Dipinjam"),
            ("returned", "Sudah Dikembalikan"),
        ]),
        "surveys" => options(&[
            ("draft", "Draf"),
            ("active", "Aktif"),
            ("closed", "Ditutup"),
        ]),
        "payslips" => options(&[
            ("draft", "Draf"),
            ("published", "Diterbitkan"),
            ("paid", "Dibayar"),
        ]),
        "divisions" => options(&[("active", "Aktif"), ("inactive", "Nonaktif")]),
        _ => Vec::new(),
    }
}

/// Label manusiawi status apa pun yang dikenal kontrak.
pub fn status_label(status: &str) -> String {
    let label = match status {
        "todo" => "Belum Dikerjakan",
        "in_progress" => "Sedang Dikerjakan",
        "submitted" => "Menunggu Review",
        "done" => "Selesai",
        "revision" => "Perlu Revisi",
        "cancelled" => "Dibatalkan",
        "pending" | "menunggu" => "Menunggu Persetujuan",
        "disetujui" | "approved" => "Disetujui",
        "ditolak" | "rejected" => "Ditolak",
        "draft" => "Draf",
        "published" | "issued" => "Diterbitkan",
        "archived" => "Diarsipkan",
        "available" => "Tersedia",
        "borrowed" => "Sedang Dipinjam",
        "maintenance" => "Perawatan",
        "retired" => "Pensiun",
        "returned" => "Sudah Dikembalikan",
        "active" => "Aktif",
        "inactive" => "Nonaktif",
        "closed" => "Ditutup",
        "paid" | "dibayar" => "Dibayar",
        other => return category_label("", other),
    };
    label.to_string()
}

pub const ASSET_CONDITIONS: [(&str, &str); 4] = [
    ("baik", "Baik"),
    ("rusak_ringan", "Rusak Ringan"),
    ("rusak_berat", "Rusak Berat"),
    ("hilang", "Hilang"),
];

pub fn valid_asset_condition(value: &str) -> bool {
    ASSET_CONDITIONS.iter().any(|(v, _)| *v == value)
}

/// Kondisi aset kanonik; alias dashboard lama `cukup`/`rusak`
/// dipetakan, nilai lain ditolak handler.
pub fn normalize_asset_condition(value: &str) -> Option<&'static str> {
    match value.trim().to_ascii_lowercase().as_str() {
        "baik" => Some("baik"),
        "cukup" | "rusak_ringan" => Some("rusak_ringan"),
        "rusak" | "rusak_berat" => Some("rusak_berat"),
        "hilang" => Some("hilang"),
        _ => None,
    }
}

pub const DOCUMENT_VISIBILITIES: [(&str, &str); 3] = [
    ("private", "Pribadi (pemilik + HR)"),
    ("division", "Divisi (anggota divisi pemilik)"),
    ("company", "Perusahaan (semua karyawan)"),
];

pub const PAYMENT_METHODS: [(&str, &str); 4] = [
    ("transfer", "Transfer Bank"),
    ("cash", "Tunai"),
    ("ewallet", "Dompet Digital"),
    // Pilihan nyata di form Android: digabung pembayaran gaji.
    ("payroll", "Digabung Gaji"),
];

pub fn normalize_payment_method(value: &str) -> Option<&'static str> {
    match value.trim().to_ascii_lowercase().as_str() {
        "transfer" | "bank_transfer" | "transfer_bank" => Some("transfer"),
        "cash" | "tunai" => Some("cash"),
        "ewallet" | "e_wallet" | "dompet_digital" => Some("ewallet"),
        "payroll" | "digabung_gaji" | "gaji" => Some("payroll"),
        _ => None,
    }
}

pub fn payment_method_label(value: &str) -> String {
    PAYMENT_METHODS
        .iter()
        .find(|(v, _)| *v == value)
        .map(|(_, l)| (*l).to_string())
        .unwrap_or_else(|| category_label("", value))
}

pub fn valid_document_visibility(value: &str) -> bool {
    DOCUMENT_VISIBILITIES.iter().any(|(v, _)| *v == value)
}

/// Visibilitas dokumen kanonik (private/division/company);
/// alias Android lama `hr` -> private, `all` -> company.
pub fn normalize_document_visibility(value: &str) -> Option<&'static str> {
    match value.trim().to_ascii_lowercase().as_str() {
        "private" | "hr" | "pribadi" => Some("private"),
        "division" | "divisi" => Some("division"),
        "company" | "all" | "perusahaan" | "semua" => Some("company"),
        _ => None,
    }
}

pub const SURVEY_QUESTION_TYPES: [(&str, &str); 6] = [
    ("text", "Teks Bebas"),
    ("choice", "Pilihan Tunggal"),
    ("multiple_choice", "Pilihan Ganda"),
    ("scale", "Skala"),
    ("rating", "Rating"),
    ("yes_no", "Ya/Tidak"),
];

// ---------- Purpose unggahan ----------

/// Purpose `POST /api/uploads` yang dikenal. Purpose mengikat
/// unggahan ke menu yang boleh memakainya sebagai lampiran.
pub const UPLOAD_PURPOSES: [&str; 16] = [
    "attachment",
    "task",
    "progress",
    "announcement",
    "document",
    "reimbursement",
    "asset",
    "asset-loan",
    "survey",
    "wfh",
    "overtime",
    "overtime-session",
    "payslip",
    "leave",
    "shift-swap",
    "chat",
];

pub fn valid_purpose(value: &str) -> bool {
    UPLOAD_PURPOSES.contains(&value)
}

/// Purpose kanonik dari kiriman klien. Android lama mengirim
/// nama resource jamak / alias aksi (`tasks`, `asset-borrow`,
/// `overtime-attendance`, `survey-responses`); semuanya
/// dipetakan ke purpose kanonik yang sama agar unggahan tidak
/// ditolak hanya karena nama resource-nya.
pub fn normalize_purpose(value: &str) -> Option<&'static str> {
    let normalized = value.trim().to_ascii_lowercase();
    if let Some(found) = UPLOAD_PURPOSES.iter().find(|v| **v == normalized) {
        return Some(found);
    }
    match normalized.as_str() {
        "tasks" => Some("task"),
        "announcements" => Some("announcement"),
        "documents" => Some("document"),
        "reimbursements" => Some("reimbursement"),
        "assets" => Some("asset"),
        "asset-borrow" | "asset-return" | "asset-loans" => Some("asset-loan"),
        "surveys" | "survey-responses" | "survey-response" => Some("survey"),
        "payslips" => Some("payslip"),
        "overtime-attendance" | "overtime-sessions" => Some("overtime-session"),
        "shift-swaps" => Some("shift-swap"),
        "hr-attachment" => Some("attachment"),
        _ => None,
    }
}

/// Purpose yang boleh dipakai resource HR sebagai lampiran:
/// purpose resource itu sendiri, atau generik `attachment`.
pub fn purpose_allowed_for(resource_purpose: &str, upload_purpose: &str) -> bool {
    upload_purpose == resource_purpose || upload_purpose == "attachment"
}

/// RBAC unggah per purpose, selaras RBAC create resource-nya:
/// slip/survei/aset owner/HR, pengumuman pengelola konten,
/// sisanya semua karyawan masuk (lampiran pribadi/chat).
pub fn upload_purpose_allowed(role: Role, purpose: &str) -> bool {
    match purpose {
        "payslip" => role.is_admin_like(),
        // Dashboard manager-up mengelola pengumuman/aset/survei.
        "announcement" | "survey" | "asset" => role.can_manage_content(),
        _ => true,
    }
}

/// Ekstensi berkas yang diterima purpose unggahan. Chat menerima
/// audio/video pendek; menu HR hanya dokumen/gambar.
pub fn upload_extensions_for(purpose: &str) -> &'static [&'static str] {
    if purpose == "chat" {
        &[
            "pdf", "docx", "jpg", "png", "webp", "mp3", "ogg", "wav", "m4a", "mp4",
        ]
    } else {
        &["pdf", "docx", "jpg", "png", "webp"]
    }
}

/// Tipe pertanyaan kanonik; alias dashboard `multiple` dan
/// klien lama dipetakan ke `multiple_choice`.
pub fn normalize_survey_question_type(value: &str) -> Option<&'static str> {
    match value.trim().to_ascii_lowercase().as_str() {
        "text" | "teks" => Some("text"),
        "choice" | "single_choice" => Some("choice"),
        "multiple" | "multiple_choice" | "checkbox" => Some("multiple_choice"),
        "scale" | "skala" => Some("scale"),
        "rating" => Some("rating"),
        "yes_no" | "yesno" | "boolean" => Some("yes_no"),
        _ => None,
    }
}

/// Normalisasi pertanyaan survei sebelum disimpan: tipe
/// kanonik, teks/options ter-trim, `required` eksplisit
/// (default true), id/min/max yang sah dipertahankan.
/// Mengembalikan pertanyaan siap simpan atau pesan Indonesia.
pub fn normalize_survey_questions(questions: &Value) -> Result<Value, String> {
    let Some(items) = questions
        .as_array()
        .filter(|items| !items.is_empty() && items.len() <= 100)
    else {
        return Err("Survei wajib punya 1-100 pertanyaan (questions).".to_string());
    };
    let mut out = Vec::new();
    for item in items {
        // Pertanyaan string polos (form lama) = teks bebas.
        let item = if let Some(text) = item.as_str() {
            json!({"text": text, "type": "text"})
        } else {
            item.clone()
        };
        let text = item["text"]
            .as_str()
            .or_else(|| item["question"].as_str())
            .map(str::trim)
            .filter(|value| !value.is_empty() && value.chars().count() <= 500)
            .ok_or_else(|| {
                "Setiap pertanyaan survei wajib punya teks (maks 500 karakter).".to_string()
            })?;
        let kind = normalize_survey_question_type(item["type"].as_str().unwrap_or("text"))
            .ok_or_else(|| {
                "Tipe pertanyaan harus text, choice, multiple_choice, scale, rating, atau yes_no."
                    .to_string()
            })?;
        let required = match item.get("required") {
            None | Some(Value::Null) => true,
            Some(Value::Bool(value)) => *value,
            Some(_) => {
                return Err("Field required pertanyaan harus true/false.".to_string());
            }
        };
        let mut question = json!({
            "text": text,
            "type": kind,
            "required": required,
        });
        if let Some(id) = item.get("id").or_else(|| item.get("question_id")) {
            let valid = id.as_i64().is_some_and(|v| v > 0)
                || id
                    .as_str()
                    .is_some_and(|v| !v.trim().is_empty() && v.chars().count() <= 64);
            if !valid {
                return Err("ID pertanyaan survei tidak valid.".to_string());
            }
            question["id"] = id.clone();
        }
        if matches!(kind, "choice" | "multiple_choice") {
            let Some(options) = item["options"].as_array() else {
                return Err("Pertanyaan pilihan wajib punya options.".to_string());
            };
            let mut cleaned: Vec<String> = Vec::new();
            for option in options {
                // Opsi objek {label/value} dari klien lama.
                let raw = option.as_str().or_else(|| {
                    option["label"]
                        .as_str()
                        .or_else(|| option["value"].as_str())
                        .or_else(|| option["text"].as_str())
                });
                let Some(value) = raw
                    .map(str::trim)
                    .filter(|v| !v.is_empty() && v.chars().count() <= 200)
                else {
                    return Err(
                        "Setiap options wajib teks tidak kosong (maks 200 karakter).".to_string(),
                    );
                };
                if cleaned.iter().any(|v| v == value) {
                    return Err("Options pertanyaan tidak boleh duplikat.".to_string());
                }
                cleaned.push(value.to_string());
            }
            if cleaned.len() < 2 || cleaned.len() > 20 {
                return Err("Pertanyaan pilihan wajib punya 2-20 options.".to_string());
            }
            question["options"] = json!(cleaned);
        }
        if matches!(kind, "scale" | "rating") {
            let min = item["min"].as_i64().or_else(|| item["scale_min"].as_i64());
            let max = item["max"].as_i64().or_else(|| item["scale_max"].as_i64());
            if item.get("min").is_some_and(|v| !v.is_null()) && min.is_none()
                || item.get("max").is_some_and(|v| !v.is_null()) && max.is_none()
            {
                return Err("Batas skala pertanyaan harus angka.".to_string());
            }
            let (min, max) = (min.unwrap_or(1), max.unwrap_or(5));
            if !(0..=100).contains(&min) || !(0..=100).contains(&max) || max <= min {
                return Err("Batas skala pertanyaan tidak valid (min < max).".to_string());
            }
            question["min"] = json!(min);
            question["max"] = json!(max);
        }
        out.push(question);
    }
    Ok(Value::Array(out))
}

/// Validasi pertanyaan survei terstruktur (create + update sama).
pub fn validate_survey_questions(questions: &Value) -> Result<(), String> {
    normalize_survey_questions(questions).map(|_| ())
}

fn answer_is_empty(value: &Value) -> bool {
    value.is_null()
        || value.as_str().is_some_and(|v| v.trim().is_empty())
        || value.as_array().is_some_and(|v| v.is_empty())
}

/// Validasi jawaban terhadap pertanyaan survei tersimpan.
/// Kunci jawaban yang diterima per pertanyaan, urutan
/// prioritas: id pertanyaan, indeks (`"0"`, `"1"`, ...), lalu
/// teks pertanyaan persis (kontrak Android lama; teks duplikat
/// memakai jawaban yang sama untuk keduanya karena kunci JSON
/// memang tidak bisa membedakannya). Bentuk array
/// `[{question_id|index, answer|value}]` juga diterima dan
/// dinormalisasi menjadi objek. Kunci asing ditolak, bukan
/// disimpan diam-diam. Mengembalikan answers ternormalisasi
/// (kunci asli dipertahankan agar presenter lama tetap baca).
pub fn validate_survey_answers(questions: &Value, answers: &Value) -> Result<Value, String> {
    // Bentuk array -> objek berkunci id/indeks/teks.
    let answers = if let Some(items) = answers.as_array() {
        let mut map = Map::new();
        for item in items {
            let key = item["question_id"]
                .as_i64()
                .map(|v| v.to_string())
                .or_else(|| item["question_id"].as_str().map(str::to_string))
                .or_else(|| item["id"].as_i64().map(|v| v.to_string()))
                .or_else(|| item["id"].as_str().map(str::to_string))
                .or_else(|| item["index"].as_i64().map(|v| v.to_string()))
                .or_else(|| item["question"].as_str().map(str::to_string))
                .or_else(|| item["text"].as_str().map(str::to_string));
            let Some(key) = key else {
                return Err("Format jawaban survei tidak valid.".to_string());
            };
            let value = item
                .get("answer")
                .or_else(|| item.get("value"))
                .cloned()
                .unwrap_or(Value::Null);
            map.insert(key, value);
        }
        Value::Object(map)
    } else {
        answers.clone()
    };
    let Some(map) = answers.as_object().filter(|v| !v.is_empty()) else {
        return Err("Jawaban survei wajib dikirim (answers).".to_string());
    };
    if map.len() > 100 {
        return Err("Jawaban survei terlalu banyak.".to_string());
    }
    // Survei lama tanpa pertanyaan terstruktur: terima jawaban
    // bebas terbatas (tetap dibatasi ukuran oleh handler).
    let Some(items) = questions.as_array().filter(|v| !v.is_empty()) else {
        return Ok(answers);
    };
    let mut known_keys: Vec<String> = Vec::new();
    for (index, question) in items.iter().enumerate() {
        let text = question["text"]
            .as_str()
            .or_else(|| question["question"].as_str())
            .unwrap_or_default()
            .trim()
            .to_string();
        let kind = normalize_survey_question_type(question["type"].as_str().unwrap_or("text"))
            .unwrap_or("text");
        let required = question["required"].as_bool().unwrap_or(true);
        let mut keys = vec![index.to_string()];
        if let Some(id) = question.get("id").or_else(|| question.get("question_id")) {
            if let Some(id) = id.as_i64() {
                keys.push(id.to_string());
            } else if let Some(id) = id.as_str() {
                keys.push(id.to_string());
            }
        }
        if !text.is_empty() {
            keys.push(text.clone());
        }
        known_keys.extend(keys.iter().cloned());
        // Legacy satu pertanyaan: {answer: "..."}.
        if items.len() == 1 {
            known_keys.push("answer".to_string());
            keys.push("answer".to_string());
        }
        let value = keys.iter().find_map(|key| map.get(key));
        let label = if text.is_empty() {
            format!("Pertanyaan {}", index + 1)
        } else {
            format!("Pertanyaan \"{text}\"")
        };
        let Some(value) = value.filter(|v| !answer_is_empty(v)) else {
            if required {
                return Err(format!("{label} wajib dijawab."));
            }
            continue;
        };
        let options: Vec<String> = question["options"]
            .as_array()
            .map(|options| {
                options
                    .iter()
                    .filter_map(|option| {
                        option
                            .as_str()
                            .or_else(|| option["label"].as_str())
                            .or_else(|| option["value"].as_str())
                            .map(|v| v.trim().to_string())
                    })
                    .collect()
            })
            .unwrap_or_default();
        match kind {
            "choice" => {
                let Some(choice) = value.as_str().map(str::trim) else {
                    return Err(format!("{label} harus memilih satu opsi."));
                };
                if !options.is_empty() && !options.iter().any(|v| v == choice) {
                    return Err(format!(
                        "{label} harus salah satu dari: {}.",
                        options.join(", ")
                    ));
                }
            }
            "multiple_choice" => {
                // Android lama mengirim satu string untuk
                // multiple_choice; terima sebagai satu pilihan.
                let choices: Vec<String> = match value {
                    Value::Array(items) => {
                        let mut out = Vec::new();
                        for item in items {
                            let Some(choice) = item.as_str().map(str::trim) else {
                                return Err(format!("{label} harus daftar pilihan teks."));
                            };
                            if out.iter().any(|v: &String| v == choice) {
                                return Err(format!(
                                    "{label} tidak boleh memilih opsi yang sama dua kali."
                                ));
                            }
                            out.push(choice.to_string());
                        }
                        out
                    }
                    Value::String(choice) => vec![choice.trim().to_string()],
                    _ => return Err(format!("{label} harus daftar pilihan (array).")),
                };
                if choices.is_empty() && required {
                    return Err(format!("{label} wajib dijawab."));
                }
                if !options.is_empty()
                    && choices
                        .iter()
                        .any(|choice| !options.iter().any(|v| v == choice))
                {
                    return Err(format!(
                        "{label} hanya boleh memilih dari: {}.",
                        options.join(", ")
                    ));
                }
            }
            "scale" | "rating" => {
                let min = question["min"].as_i64().unwrap_or(1);
                let max = question["max"].as_i64().unwrap_or(5);
                let number = value
                    .as_i64()
                    .or_else(|| value.as_str().and_then(|v| v.trim().parse::<i64>().ok()))
                    .or_else(|| {
                        value
                            .as_f64()
                            .and_then(|v| (v.fract() == 0.0).then_some(v as i64))
                    });
                match number {
                    Some(number) if (min..=max).contains(&number) => {}
                    _ => {
                        return Err(format!("{label} harus angka {min} sampai {max}."));
                    }
                }
            }
            "yes_no" => {
                let valid = value.as_bool().is_some()
                    || value.as_str().is_some_and(|v| {
                        matches!(
                            v.trim().to_ascii_lowercase().as_str(),
                            "ya" | "tidak" | "yes" | "no" | "true" | "false"
                        )
                    });
                if !valid {
                    return Err(format!("{label} harus dijawab Ya atau Tidak."));
                }
            }
            _ => {
                let Some(text_answer) = value.as_str() else {
                    return Err(format!("{label} harus dijawab teks."));
                };
                if text_answer.chars().count() > 2000 {
                    return Err("Jawaban teks maksimal 2000 karakter.".to_string());
                }
            }
        }
    }
    for key in map.keys() {
        if !known_keys.iter().any(|known| known == key) {
            return Err(format!(
                "Jawaban untuk kunci \"{key}\" tidak dikenal survei ini."
            ));
        }
    }
    Ok(answers)
}

// ---------- Pembersihan respons ----------

/// Kunci internal/mentah yang tidak pernah dikirim ke klien:
/// JSON mentah kolom `*_json`, path berkas internal, hash
/// selfie/dedup. Presenter menggantinya dengan field terstruktur
/// (`questions`, `components`, `metadata`, `attachment_url`).
const RAW_KEYS: [&str; 17] = [
    "metadata_json",
    "questions_json",
    "components_json",
    "answers_json",
    "payload_json",
    "evidence_path",
    "attachment_path",
    "payment_proof_path",
    "return_attachment_path",
    "handover_path",
    "file_path",
    "start_selfie_path",
    "finish_selfie_path",
    "start_selfie_hash",
    "finish_selfie_hash",
    "avatar_path",
    "dedup_hash",
];

/// Bersihkan satu item HR untuk respons: buang kunci mentah,
/// nilai null, dan string kosong (rekursif untuk objek/array
/// bersarang). Nilai `false`/`0` dipertahankan karena bermakna.
/// Klien membaca ketiadaan kunci sebagai "tidak ada", bukan
/// menampilkan `null` mentah.
pub fn clean_item(value: Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut out = Map::new();
            for (key, item) in map {
                if RAW_KEYS.contains(&key.as_str()) || item.is_null() {
                    continue;
                }
                if item.as_str() == Some("") {
                    continue;
                }
                out.insert(key, clean_item(item));
            }
            Value::Object(out)
        }
        Value::Array(items) => Value::Array(
            items
                .into_iter()
                .filter(|item| !item.is_null() && item.as_str() != Some(""))
                .map(clean_item)
                .collect(),
        ),
        other => other,
    }
}

pub fn clean_items(items: Vec<Value>) -> Vec<Value> {
    items.into_iter().map(clean_item).collect()
}

// ---------- Parsing attachment_url ----------

/// Hasil parsing `attachment_url` kiriman klien.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AttachmentRef {
    /// Unggahan baru `POST /api/uploads`: `/api/uploads/{id}/download`
    /// (query tanda tangan bila ada diabaikan saat parsing;
    /// kepemilikan + purpose tetap dicek ke database).
    Upload(i64),
    /// Lampiran lama `/files/attachments/{filename}` dari alur
    /// base64 lama; handler wajib memastikan nama berkas milik
    /// aktor (`user-{id}_...`) dan berkasnya ada.
    Legacy(String),
}

/// Parse `attachment_url` secara ketat. URL eksternal
/// (`http://...`), path traversal (`..`), dan path server lain
/// ditolak (`None`) — lampiran hanya boleh menunjuk unggahan
/// server ini.
pub fn parse_attachment_url(raw: &str) -> Option<AttachmentRef> {
    let raw = raw.trim();
    if raw.is_empty() || raw.contains("..") || raw.contains('\\') {
        return None;
    }
    let path = raw.split(['?', '#']).next().unwrap_or_default();
    let segments: Vec<&str> = path.split('/').filter(|v| !v.is_empty()).collect();
    match segments.as_slice() {
        ["api", "uploads", id, "download"] => id
            .parse::<i64>()
            .ok()
            .filter(|id| *id > 0)
            .map(AttachmentRef::Upload),
        ["files", "attachments", filename] => {
            let filename = *filename;
            let safe = !filename.is_empty()
                && filename.len() <= 200
                && filename
                    .chars()
                    .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '_'));
            safe.then(|| AttachmentRef::Legacy(filename.to_string()))
        }
        _ => None,
    }
}

/// Jam `HH:MM` / `HH:MM:SS` ternormalisasi `HH:MM:SS`.
pub fn normalize_time(raw: &str) -> Option<String> {
    let raw = raw.trim();
    let mut parts = raw.split(':');
    let hour: i64 = parts.next()?.parse().ok()?;
    let minute: i64 = parts.next()?.parse().ok()?;
    let second: i64 = match parts.next() {
        Some(value) => value.parse().ok()?,
        None => 0,
    };
    if parts.next().is_some()
        || !(0..24).contains(&hour)
        || !(0..60).contains(&minute)
        || !(0..60).contains(&second)
    {
        return None;
    }
    Some(format!("{hour:02}:{minute:02}:{second:02}"))
}

/// Gabung tanggal + jam terpisah (deadline Android
/// `deadline` + `deadline_time`) menjadi datetime kanonik.
/// Tanggal yang sudah datetime dipertahankan bila jamnya sama
/// atau jam terpisah absen; konflik jam ditolak (`None`).
pub fn combine_date_time(date: &str, time: Option<&str>) -> Option<String> {
    let normalized = normalize_date_or_datetime(date)?;
    let Some(time) = time.map(str::trim).filter(|v| !v.is_empty()) else {
        return Some(normalized);
    };
    let time = normalize_time(time)?;
    if normalized.len() > 10 {
        return (normalized[11..] == time).then_some(normalized);
    }
    Some(format!("{normalized} {time}"))
}

/// Tanggal `YYYY-MM-DD` atau datetime `YYYY-MM-DD HH:MM[:SS]` /
/// ISO `YYYY-MM-DDTHH:MM[:SS]` yang masuk akal. Mengembalikan
/// bentuk ternormalisasi `YYYY-MM-DD` (tanggal saja) atau
/// `YYYY-MM-DD HH:MM:SS`.
pub fn normalize_date_or_datetime(raw: &str) -> Option<String> {
    let raw = raw.trim();
    if crate::domain::calendar::parse_date(raw).is_some() {
        return Some(raw.to_string());
    }
    let (date, time) = raw.split_once([' ', 'T'])?;
    crate::domain::calendar::parse_date(date)?;
    let time = time.trim().trim_end_matches('Z');
    let mut parts = time.split(':');
    let hour: i64 = parts.next()?.parse().ok()?;
    let minute: i64 = parts.next()?.parse().ok()?;
    let second: i64 = match parts.next() {
        Some(value) => value.parse().ok()?,
        None => 0,
    };
    if parts.next().is_some()
        || !(0..24).contains(&hour)
        || !(0..60).contains(&minute)
        || !(0..60).contains(&second)
    {
        return None;
    }
    Some(format!("{date} {hour:02}:{minute:02}:{second:02}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kategori_kanonik_dan_alias() {
        assert_eq!(
            normalize_category("documents", "Kontrak Kerja"),
            Some("kontrak_kerja")
        );
        assert_eq!(
            normalize_category("reimbursements", "transportasi"),
            Some("transportasi")
        );
        assert_eq!(
            normalize_category("assets", "elektronik"),
            Some("elektronik")
        );
        // Kategori resource lain / bebas ditolak.
        assert_eq!(normalize_category("documents", "transportasi"), None);
        assert_eq!(normalize_category("assets", "kendaraan dinas"), None);
        assert_eq!(
            category_label("documents", "kontrak_kerja"),
            "Kontrak Kerja"
        );
        assert_eq!(
            category_label("documents", "kategori_lama"),
            "Kategori lama"
        );
    }

    #[test]
    fn enum_prioritas_audiens_status() {
        assert!(valid_priority("urgent"));
        assert!(!valid_priority("sangat_penting"));
        assert_eq!(priority_label("high"), "Tinggi");
        assert!(valid_audience("division"));
        assert!(!valid_audience("semua"));
        assert_eq!(status_label("in_progress"), "Sedang Dikerjakan");
        assert_eq!(status_label("disetujui"), "Disetujui");
        assert!(!statuses_for("tasks").is_empty());
        assert_eq!(statuses_for("divisions").len(), 2);
        assert!(valid_purpose("shift-swap"));
        assert!(valid_document_visibility("division"));
        assert_eq!(normalize_payment_method("bank_transfer"), Some("transfer"));
    }

    #[test]
    fn clean_item_buang_null_kosong_dan_mentah() {
        let cleaned = clean_item(json!({
            "id": 1,
            "title": "Tugas",
            "division_id": null,
            "description": "",
            "metadata_json": "{\"a\":1}",
            "evidence_path": "user-1_x.pdf",
            "attachment_url": "/api/uploads/3/download",
            "anonymous": false,
            "amount": 0,
            "nested": {"note": "", "name": "Budi"},
            "list": [null, "", "isi"],
        }));
        assert_eq!(
            cleaned,
            json!({
                "id": 1,
                "title": "Tugas",
                "attachment_url": "/api/uploads/3/download",
                "anonymous": false,
                "amount": 0,
                "nested": {"name": "Budi"},
                "list": ["isi"],
            })
        );
    }

    #[test]
    fn parse_attachment_url_ketat() {
        assert_eq!(
            parse_attachment_url("/api/uploads/12/download"),
            Some(AttachmentRef::Upload(12))
        );
        assert_eq!(
            parse_attachment_url("/api/uploads/12/download?expires=1&signature=abc"),
            Some(AttachmentRef::Upload(12))
        );
        assert_eq!(
            parse_attachment_url("/files/attachments/user-5_ab_cd.pdf"),
            Some(AttachmentRef::Legacy("user-5_ab_cd.pdf".to_string()))
        );
        // Eksternal, traversal, dan path lain ditolak.
        assert_eq!(parse_attachment_url("https://evil.example/x.pdf"), None);
        assert_eq!(parse_attachment_url("/api/uploads/../download"), None);
        assert_eq!(parse_attachment_url("/files/avatars/user-5.png"), None);
        assert_eq!(parse_attachment_url("/api/uploads/0/download"), None);
        assert_eq!(parse_attachment_url(""), None);
    }

    #[test]
    fn purpose_terikat_resource() {
        assert!(valid_purpose("chat"));
        assert!(!valid_purpose("bebas"));
        assert!(purpose_allowed_for("task", "task"));
        assert!(purpose_allowed_for("task", "attachment"));
        assert!(!purpose_allowed_for("task", "payslip"));
        assert!(!purpose_allowed_for("payslip", "chat"));
    }

    #[test]
    fn tanggal_dan_datetime_normalisasi() {
        assert_eq!(
            normalize_date_or_datetime("2027-01-05").as_deref(),
            Some("2027-01-05")
        );
        assert_eq!(
            normalize_date_or_datetime("2027-01-05T09:30").as_deref(),
            Some("2027-01-05 09:30:00")
        );
        assert_eq!(
            normalize_date_or_datetime("2027-01-05 09:30:15").as_deref(),
            Some("2027-01-05 09:30:15")
        );
        assert_eq!(normalize_date_or_datetime("2027-02-30"), None);
        assert_eq!(normalize_date_or_datetime("2027-01-05 25:00"), None);
        assert_eq!(normalize_date_or_datetime("besok"), None);
    }
    #[test]
    fn upload_purpose_rbac_dan_ekstensi() {
        assert!(upload_purpose_allowed(Role::Hr, "payslip"));
        assert!(!upload_purpose_allowed(Role::Manager, "payslip"));
        assert!(upload_purpose_allowed(Role::Manager, "announcement"));
        assert!(!upload_purpose_allowed(Role::Employee, "announcement"));
        assert!(upload_purpose_allowed(Role::Employee, "chat"));
        assert!(upload_extensions_for("chat").contains(&"mp3"));
        assert!(!upload_extensions_for("task").contains(&"mp3"));
    }

    #[test]
    fn pertanyaan_survei_tervalidasi() {
        assert!(
            validate_survey_questions(&json!([
                {"text": "Puas?", "type": "choice", "options": ["Ya", "Tidak"]},
                {"text": "Saran", "type": "text"}
            ]))
            .is_ok()
        );
        assert!(
            validate_survey_questions(&json!([
                {"text": "Puas?", "type": "choice"}
            ]))
            .is_err()
        );
        assert!(
            validate_survey_questions(&json!([
                {"text": "Puas?", "type": "bebas"}
            ]))
            .is_err()
        );
        assert!(validate_survey_questions(&json!([])).is_err());
        // Pilihan tunggal butuh minimal 2 opsi; alias multiple
        // dinormalisasi.
        assert!(
            validate_survey_questions(&json!([
                {"text": "Puas?", "type": "choice", "options": ["Ya"]}
            ]))
            .is_err()
        );
        let normalized = normalize_survey_questions(&json!([
            {"text": "Pilih", "type": "multiple", "options": ["A", "B"]}
        ]))
        .unwrap();
        assert_eq!(normalized[0]["type"], "multiple_choice");
        assert_eq!(normalized[0]["required"], true);
    }

    #[test]
    fn jawaban_survei_tervalidasi_per_tipe() {
        let questions = json!([
            {"id": 7, "text": "Puas?", "type": "choice", "options": ["Ya", "Tidak"]},
            {"text": "Fitur?", "type": "multiple_choice", "options": ["A", "B"]},
            {"text": "Skala", "type": "scale"},
            {"text": "Setuju?", "type": "yes_no"},
            {"text": "Saran", "type": "text", "required": false},
        ]);
        // Kunci id + teks (Android) + indeks campuran diterima.
        assert!(
            validate_survey_answers(
                &questions,
                &json!({"7": "Ya", "Fitur?": ["A"], "2": 5, "Setuju?": "Ya"})
            )
            .is_ok()
        );
        // String tunggal multiple_choice lama diterima.
        assert!(
            validate_survey_answers(
                &questions,
                &json!({"Puas?": "Ya", "Fitur?": "A", "Skala": 3, "Setuju?": true})
            )
            .is_ok()
        );
        for bad in [
            json!({"Puas?": "Mungkin", "Fitur?": ["A"], "Skala": 3, "Setuju?": "Ya"}),
            json!({"Puas?": "Ya", "Fitur?": ["C"], "Skala": 3, "Setuju?": "Ya"}),
            json!({"Puas?": "Ya", "Fitur?": ["A"], "Skala": 9, "Setuju?": "Ya"}),
            json!({"Puas?": "Ya", "Fitur?": ["A"], "Skala": 3, "Setuju?": "Entahlah"}),
            json!({"Puas?": "Ya", "Fitur?": ["A"], "Skala": 3}),
            json!({"Puas?": "Ya", "Fitur?": ["A"], "Skala": 3, "Setuju?": "Ya", "asing": 1}),
        ] {
            assert!(validate_survey_answers(&questions, &bad).is_err(), "{bad}");
        }
        // Teks pertanyaan panjang (>128) sebagai kunci tetap sah.
        let long = "x".repeat(200);
        let questions = json!([{"text": long, "type": "text"}]);
        assert!(validate_survey_answers(&questions, &json!({long.clone(): "isi"})).is_ok());
        assert_eq!(normalize_purpose("tasks"), Some("task"));
        assert_eq!(normalize_purpose("asset-return"), Some("asset-loan"));
        assert_eq!(normalize_document_visibility("all"), Some("company"));
        assert_eq!(normalize_asset_condition("cukup"), Some("rusak_ringan"));
        assert_eq!(normalize_payment_method("payroll"), Some("payroll"));
        assert_eq!(
            combine_date_time("2027-01-05", Some("17:00")).as_deref(),
            Some("2027-01-05 17:00:00")
        );
        assert_eq!(combine_date_time("2027-01-05 09:00", Some("17:00")), None);
    }
}
