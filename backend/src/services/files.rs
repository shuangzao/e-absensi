//! Berkas unggahan pengguna (avatar, lampiran izin/lembur, surat
//! hari libur): disimpan di disk di bawah `EABSENSI_UPLOAD_DIR`
//! (bawaan `data/uploads`), dilayani publik lewat `GET /files/...`
//! dengan nama berkas acak yang tidak bisa ditebak dari id saja.

use std::path::PathBuf;

use crate::services::auth as authsvc;

pub const MAX_AVATAR_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_ATTACHMENT_BYTES: usize = 5 * 1024 * 1024;

pub fn upload_dir() -> PathBuf {
    std::env::var("EABSENSI_UPLOAD_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("data/uploads"))
}

/// Jenis berkas yang boleh dilayani rute publik `/files/{kind}/...`.
pub fn valid_kind(kind: &str) -> bool {
    matches!(kind, "avatars" | "attachments" | "letters")
}

pub fn file_url(kind: &str, filename: &str) -> String {
    format!("/files/{kind}/{filename}")
}

pub fn url_of(kind: &str, filename: Option<&str>) -> Option<String> {
    filename
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(|name| file_url(kind, name))
}

/// Nama berkas aman untuk rute publik: tanpa pemisah path / `..`.
pub fn safe_filename(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 200
        && !name.contains("..")
        && name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '_'))
}

pub fn mime_for_ext(ext: &str) -> &'static str {
    match ext.to_ascii_lowercase().as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "webp" => "image/webp",
        "pdf" => "application/pdf",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "mp3" => "audio/mpeg",
        "ogg" => "audio/ogg",
        "wav" => "audio/wav",
        "m4a" => "audio/mp4",
        "mp4" => "video/mp4",
        "txt" => "text/plain",
        _ => "application/octet-stream",
    }
}

/// Berkas privat (dokumen karyawan): di bawah `private/{kind}`,
/// TIDAK termasuk valid_kind rute publik /files, jadi hanya bisa
/// disajikan handler yang memeriksa token + kepemilikan.
pub fn save_private_upload(kind: &str, prefix: &str, bytes: &[u8], ext: &str) -> Option<String> {
    if kind.is_empty()
        || !kind
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
    {
        return None;
    }
    let dir = upload_dir().join("private").join(kind);
    std::fs::create_dir_all(&dir).ok()?;
    let hash = authsvc::sha256_hex_bytes(bytes);
    let random = authsvc::random_token();
    let safe_prefix: String = prefix
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_'))
        .take(40)
        .collect();
    let filename = format!("{safe_prefix}_{}_{}.{ext}", &hash[..16], &random[..12]);
    std::fs::write(dir.join(&filename), bytes).ok()?;
    Some(filename)
}

pub fn read_private_upload(kind: &str, filename: &str) -> Option<Vec<u8>> {
    if !safe_filename(filename) {
        return None;
    }
    std::fs::read(upload_dir().join("private").join(kind).join(filename)).ok()
}

pub fn delete_private_upload(kind: &str, filename: &str) {
    if safe_filename(filename) {
        let _ = std::fs::remove_file(upload_dir().join("private").join(kind).join(filename));
    }
}

pub fn read_upload(kind: &str, filename: &str) -> Option<Vec<u8>> {
    if !valid_kind(kind) || !safe_filename(filename) {
        return None;
    }
    std::fs::read(upload_dir().join(kind).join(filename)).ok()
}

pub fn delete_upload(kind: &str, filename: &str) {
    if valid_kind(kind) && safe_filename(filename) {
        let _ = std::fs::remove_file(upload_dir().join(kind).join(filename));
    }
}

/// Simpan bytes sebagai berkas baru; nama = awalan + hash isi +
/// potongan acak, jadi URL tidak bisa ditebak dan unggahan ulang
/// tidak menimpa berkas lama yang mungkin masih dirujuk.
pub fn save_upload(kind: &str, prefix: &str, bytes: &[u8], ext: &str) -> Option<String> {
    if !valid_kind(kind) {
        return None;
    }
    let dir = upload_dir().join(kind);
    std::fs::create_dir_all(&dir).ok()?;
    let hash = authsvc::sha256_hex_bytes(bytes);
    let random = authsvc::random_token();
    let safe_prefix: String = prefix
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_'))
        .take(40)
        .collect();
    let filename = format!("{safe_prefix}_{}_{}.{ext}", &hash[..16], &random[..12]);
    std::fs::write(dir.join(&filename), bytes).ok()?;
    Some(filename)
}

pub fn base64_decode(input: &str) -> Option<Vec<u8>> {
    fn val(b: u8) -> Option<u32> {
        match b {
            b'A'..=b'Z' => Some((b - b'A') as u32),
            b'a'..=b'z' => Some((b - b'a' + 26) as u32),
            b'0'..=b'9' => Some((b - b'0' + 52) as u32),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    // Terima juga data URL ("data:image/png;base64,....").
    let input = input
        .trim()
        .split_once(',')
        .filter(|(head, _)| head.starts_with("data:"))
        .map(|(_, rest)| rest)
        .unwrap_or_else(|| input.trim());
    let clean: Vec<u8> = input.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if clean.is_empty() || clean.len() % 4 != 0 {
        return None;
    }
    let mut out = Vec::with_capacity(clean.len() / 4 * 3);
    for chunk in clean.chunks(4) {
        let pad = chunk.iter().filter(|b| **b == b'=').count();
        if pad > 2 {
            return None;
        }
        let mut acc: u32 = 0;
        for (i, b) in chunk.iter().enumerate() {
            let v = if *b == b'=' { 0 } else { val(*b)? };
            acc |= v << (18 - 6 * i);
        }
        out.push((acc >> 16) as u8);
        if pad < 2 {
            out.push((acc >> 8) as u8);
        }
        if pad < 1 {
            out.push(acc as u8);
        }
    }
    Some(out)
}

/// Jenis berkas dari magic bytes. Mengembalikan (ekstensi, mime).
pub fn detect_type(bytes: &[u8]) -> Option<(&'static str, &'static str)> {
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(("jpg", "image/jpeg"))
    } else if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some(("png", "image/png"))
    } else if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some(("webp", "image/webp"))
    } else if bytes.starts_with(b"%PDF-") {
        Some(("pdf", "application/pdf"))
    } else if bytes.starts_with(b"ID3")
        || bytes.starts_with(&[0xFF, 0xFB])
        || bytes.starts_with(&[0xFF, 0xF3])
        || bytes.starts_with(&[0xFF, 0xF2])
    {
        Some(("mp3", "audio/mpeg"))
    } else if bytes.starts_with(b"OggS") {
        Some(("ogg", "audio/ogg"))
    } else if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WAVE" {
        Some(("wav", "audio/wav"))
    } else if bytes.len() >= 12 && &bytes[4..8] == b"ftyp" {
        // Kontainer MP4/M4A: brand M4A* = audio, selain itu video.
        if bytes[8..12].starts_with(b"M4A") {
            Some(("m4a", "audio/mp4"))
        } else {
            Some(("mp4", "video/mp4"))
        }
    } else if bytes.starts_with(&[0x50, 0x4B, 0x03, 0x04]) {
        // DOCX adalah ZIP; ekstensi/mime yang diklaim tetap dicek
        // pemanggil agar ZIP biasa tidak lolos sebagai dokumen.
        Some((
            "docx",
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        ))
    } else {
        None
    }
}

pub struct DecodedUpload {
    pub bytes: Vec<u8>,
    pub ext: &'static str,
    pub mime: &'static str,
}

/// Dekode + validasi unggahan base64: batas ukuran, magic bytes
/// harus salah satu `allowed_exts`, dan mime yang diklaim (bila
/// dikirim dan bukan octet-stream) harus cocok dengan isinya.
pub fn decode_upload(
    base64: &str,
    claimed_mime: Option<&str>,
    max_bytes: usize,
    allowed_exts: &[&str],
) -> Result<DecodedUpload, String> {
    let raw = base64.trim();
    if raw.is_empty() {
        return Err("Berkas kosong.".to_string());
    }
    let b64_len = raw
        .split_once(',')
        .filter(|(head, _)| head.starts_with("data:"))
        .map(|(_, rest)| rest.len())
        .unwrap_or(raw.len());
    if b64_len / 4 * 3 > max_bytes {
        return Err(format!(
            "Berkas terlalu besar (maks {} MB).",
            max_bytes / (1024 * 1024)
        ));
    }
    let bytes =
        base64_decode(raw).ok_or_else(|| "Berkas tidak valid (base64 rusak).".to_string())?;
    if bytes.len() > max_bytes {
        return Err(format!(
            "Berkas terlalu besar (maks {} MB).",
            max_bytes / (1024 * 1024)
        ));
    }
    let (ext, mime) = detect_type(&bytes)
        .filter(|(ext, _)| allowed_exts.contains(ext))
        // DOCX sungguhan berisi word/document.xml; ZIP biasa yang
        // diganti namanya tidak lolos.
        .filter(|(ext, _)| *ext != "docx" || bytes.windows(17).any(|w| w == b"word/document.xml"))
        .ok_or_else(|| {
            format!(
                "Jenis berkas tidak didukung. Yang diterima: {}.",
                allowed_exts.join(", ")
            )
        })?;
    if let Some(claimed) = claimed_mime.map(str::trim).filter(|v| !v.is_empty()) {
        let claimed = claimed
            .split(';')
            .next()
            .unwrap_or_default()
            .trim()
            .to_lowercase();
        // image/jpg adalah alias lama yang masih dikirim sebagian klien.
        let claimed = if claimed == "image/jpg" {
            "image/jpeg".to_string()
        } else {
            claimed
        };
        if claimed != mime && claimed != "application/octet-stream" {
            return Err("Mime berkas tidak cocok dengan isi berkas.".to_string());
        }
    }
    Ok(DecodedUpload { bytes, ext, mime })
}

/// Nama lampiran aman untuk ditampilkan: basename saja, ekstensi
/// harus cocok dengan isi (atau ditambahkan bila belum ada).
pub fn sanitize_attachment_name(name: Option<&str>, ext: &str) -> Result<String, String> {
    let raw = name
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .unwrap_or("lampiran");
    let base = raw.rsplit(['/', '\\']).next().unwrap_or("lampiran").trim();
    let base: String = base
        .chars()
        .filter(|ch| !ch.is_control())
        .take(150)
        .collect();
    let base = base.trim().trim_matches('.').trim();
    if base.is_empty() {
        return Ok(format!("lampiran.{ext}"));
    }
    match base.rsplit_once('.') {
        Some((stem, given_ext)) if !stem.trim().is_empty() => {
            let given = given_ext.to_ascii_lowercase();
            let matches = given == ext || (ext == "jpg" && given == "jpeg");
            if matches {
                Ok(base.to_string())
            } else {
                Err("Ekstensi nama berkas tidak cocok dengan isi berkas.".to_string())
            }
        }
        _ => Ok(format!("{base}.{ext}")),
    }
}


// ---------- Unggahan terproteksi v0.2.3 (`POST /api/uploads`) ----------

/// Penanda kolom lampiran yang menunjuk baris tabel `uploads`:
/// `upload:{id}`. Berkasnya sendiri privat
/// (`private/uploads/...`), tidak dilayani rute publik /files.
pub fn upload_marker(upload_id: i64) -> String {
    format!("upload:{upload_id}")
}

pub fn parse_upload_marker(path: &str) -> Option<i64> {
    path.strip_prefix("upload:")?.parse::<i64>().ok().filter(|id| *id > 0)
}

/// URL unduh unggahan tanpa tanda tangan (wajib auth pemilik/
/// HR, atau purpose publik-terbatas; lihat handler unduh).
pub fn upload_download_url(upload_id: i64) -> String {
    format!("/api/uploads/{upload_id}/download")
}

fn upload_signing_secret() -> Option<Vec<u8>> {
    for key in ["APP_KEY", "XMPP_JWT_SECRET"] {
        if let Ok(value) = std::env::var(key) {
            let value = value.trim().to_string();
            if value.len() >= 16 {
                return Some(value.into_bytes());
            }
        }
    }
    None
}

fn upload_signature(upload_id: i64, expires: i64, secret: &[u8]) -> String {
    authsvc::hmac_sha256_hex(
        secret,
        format!("upload-download:{upload_id}:{expires}").as_bytes(),
    )
}

/// URL unduh bertanda tangan + kedaluwarsa. Presenter resource
/// HR menerbitkan URL ini hanya di dalam respons yang sudah
/// lolos RBAC resource-nya, jadi penerima tugas/audiens
/// pengumuman/kontak chat bisa mengunduh lampiran tanpa token
/// pemilik, tetapi URL tidak bisa ditebak/dienumerasi dan
/// berhenti bekerja sesudah `ttl_seconds`. Tanpa secret server
/// (APP_KEY/XMPP_JWT_SECRET kosong) kembali URL polos yang
/// tetap wajib auth di handler unduh.
pub fn signed_upload_url(upload_id: i64, ttl_seconds: i64) -> String {
    let base = upload_download_url(upload_id);
    let Some(secret) = upload_signing_secret() else {
        return base;
    };
    let expires = crate::services::clock::now_unix() + ttl_seconds.max(60);
    let signature = upload_signature(upload_id, expires, &secret);
    format!("{base}?expires={expires}&signature={signature}")
}

/// Verifikasi tanda tangan URL unduh (konstan-waktu, belum
/// kedaluwarsa). Tanda tangan terikat id unggahan + expires.
pub fn verify_upload_signature(upload_id: i64, expires: i64, signature: &str) -> bool {
    if expires <= crate::services::clock::now_unix() {
        return false;
    }
    let Some(secret) = upload_signing_secret() else {
        return false;
    };
    let expected = upload_signature(upload_id, expires, &secret);
    authsvc::constant_time_eq(expected.as_bytes(), signature.trim().as_bytes())
}

/// URL lampiran untuk presenter dari nilai kolom path:
/// penanda `upload:{id}` -> URL bertanda tangan 7 hari;
/// nama berkas lama alur base64 -> `/files/attachments/...`
/// (kompatibilitas lampiran lama; berkas baru lewat
/// `/api/uploads` selalu privat + bertanda tangan).
pub fn attachment_url_for_path(path: Option<&str>) -> Option<String> {
    let path = path.map(str::trim).filter(|v| !v.is_empty())?;
    if let Some(upload_id) = parse_upload_marker(path) {
        return Some(signed_upload_url(upload_id, 7 * 24 * 3600));
    }
    if safe_filename(path) {
        return Some(file_url("attachments", path));
    }
    None
}

/// Ukuran berkas lampiran lama di disk (untuk validasi
/// `attachment_url` legacy milik aktor).
pub fn upload_file_size(kind: &str, filename: &str) -> Option<i64> {
    if !valid_kind(kind) || !safe_filename(filename) {
        return None;
    }
    std::fs::metadata(upload_dir().join(kind).join(filename))
        .ok()
        .map(|meta| meta.len() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deteksi_magic_bytes() {
        assert_eq!(detect_type(b"\xff\xd8\xff\xe0").unwrap().0, "jpg");
        assert_eq!(detect_type(b"\x89PNG\r\n\x1a\n").unwrap().0, "png");
        assert_eq!(detect_type(b"RIFF\x00\x00\x00\x00WEBP").unwrap().0, "webp");
        assert_eq!(detect_type(b"%PDF-1.7").unwrap().0, "pdf");
        assert_eq!(detect_type(b"PK\x03\x04").unwrap().0, "docx");
        assert!(detect_type(b"halo").is_none());
    }

    #[test]
    fn nama_lampiran_aman() {
        assert_eq!(
            sanitize_attachment_name(Some("../../surat.pdf"), "pdf").unwrap(),
            "surat.pdf"
        );
        assert_eq!(
            sanitize_attachment_name(Some("surat"), "pdf").unwrap(),
            "surat.pdf"
        );
        assert_eq!(
            sanitize_attachment_name(None, "jpg").unwrap(),
            "lampiran.jpg"
        );
        assert!(sanitize_attachment_name(Some("surat.pdf"), "png").is_err());
    }

    #[test]
    fn decode_upload_validasi() {
        // "%PDF-1.7" dalam base64.
        let ok = decode_upload("JVBERi0xLjc=", Some("application/pdf"), 1024, &["pdf"]).unwrap();
        assert_eq!(ok.ext, "pdf");
        assert!(decode_upload("JVBERi0xLjc=", Some("image/png"), 1024, &["pdf"]).is_err());
        assert!(decode_upload("JVBERi0xLjc=", None, 1024, &["png"]).is_err());
        assert!(decode_upload("!!!", None, 1024, &["pdf"]).is_err());
        // ZIP tanpa word/document.xml bukan DOCX.
        let zip = "UEsDBA=="; // "PK\x03\x04"
        assert!(decode_upload(zip, None, 1024, &["docx"]).is_err());
    }

    #[test]
    fn deteksi_audio_video_chat() {
        assert_eq!(detect_type(b"ID3\x03\x00").unwrap().0, "mp3");
        assert_eq!(detect_type(b"OggS\x00").unwrap().0, "ogg");
        assert_eq!(detect_type(b"RIFF\x00\x00\x00\x00WAVE").unwrap().0, "wav");
        assert_eq!(detect_type(b"\x00\x00\x00\x18ftypM4A ").unwrap().0, "m4a");
        assert_eq!(detect_type(b"\x00\x00\x00\x18ftypisom").unwrap().0, "mp4");
    }

    #[test]
    fn penanda_dan_url_unggahan() {
        assert_eq!(upload_marker(7), "upload:7");
        assert_eq!(parse_upload_marker("upload:7"), Some(7));
        assert_eq!(parse_upload_marker("user-1_x.pdf"), None);
        assert_eq!(
            attachment_url_for_path(Some("user-1_x.pdf")).as_deref(),
            Some("/files/attachments/user-1_x.pdf")
        );
        assert_eq!(attachment_url_for_path(Some("../rahasia")), None);
        assert_eq!(attachment_url_for_path(None), None);
        // Tanpa secret di lingkungan tes, URL unggahan polos
        // (tetap wajib auth); dengan secret, bertanda tangan.
        let url = attachment_url_for_path(Some("upload:7")).unwrap();
        assert!(url.starts_with("/api/uploads/7/download"));
    }
}
