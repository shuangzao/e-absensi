//! Gerbang absensi (geofence, anti fake GPS, selfie, perangkat,
//! wajah) + handler pendaftaran/status wajah dengan PIN.

use laravel::prelude::*;
use rusqlite::params;
use serde_json::{Value, json};

use super::common::*;
use crate::infrastructure::notifications;
use crate::services::{auth as authsvc, db, face, geo};

// ---------- Absensi: geofence + anti fake GPS + selfie ----------

const MAX_SELFIE_BYTES: usize = 2 * 1024 * 1024;
const MAX_ACCURACY_M: f64 = 100.0;
const MAX_LOCATION_AGE_MS: i64 = 5 * 60 * 1000;

pub(crate) struct LocationCheck {
    pub(crate) lat: f64,
    pub(crate) lng: f64,
    pub(crate) office_id: i64,
    pub(crate) distance_m: f64,
}

/// Validasi lokasi bersama check-in/out. Mengembalikan Err(Response)
/// berisi alasan penolakan yang jujur (jarak & radius ikut dikirim).
pub(crate) fn validate_location(
    c: &rusqlite::Connection,
    user: &Value,
    body: &Value,
    reference_unix: i64,
) -> Result<LocationCheck, ApiError> {
    let lat = body["latitude"].as_f64().or_else(|| body["lat"].as_f64());
    let lng = body["longitude"].as_f64().or_else(|| body["lng"].as_f64());
    let (Some(lat), Some(lng)) = (lat, lng) else {
        return Err(api_resp(422, json!({"message":"Koordinat latitude/longitude wajib dikirim."})));
    };
    if !geo::valid_coord(lat, lng) {
        return Err(api_resp(422, json!({"message":"Koordinat tidak valid."})));
    }
    // Anti fake GPS: lokasi mock dari Android (isMock) ditolak mentah.
    let is_mock = body["is_mock"].as_bool()
        .or_else(|| body["isMock"].as_bool())
        .unwrap_or(false);
    if is_mock {
        return Err(api_resp(422, json!({
            "message":"Lokasi palsu (mock GPS) terdeteksi. Matikan aplikasi fake GPS lalu coba lagi.",
            "code":"mock_location","reason":"mock_location"
        })));
    }
    // Akurasi terlalu buruk = posisi tidak bisa dipercaya untuk geofence.
    if let Some(acc) = body["accuracy_m"].as_f64().or_else(|| body["accuracy"].as_f64()) {
        if !acc.is_finite() || acc < 0.0 || acc > MAX_ACCURACY_M {
            return Err(api_resp(422, json!({
                "message":format!("Akurasi GPS terlalu buruk ({acc:.0} m). Tunggu sinyal GPS stabil lalu coba lagi."),
                "code":"poor_accuracy","reason":"poor_accuracy","accuracy_m":acc,"max_accuracy_m":MAX_ACCURACY_M
            })));
        }
    }
    // Timestamp lokasi basi / dari masa depan = kemungkinan replay.
    if let Some(ts) = body["timestamp_ms"].as_i64()
        .or_else(|| body["location_timestamp_ms"].as_i64())
        .or_else(|| body["timestamp"].as_i64())
    {
        // Klien dapat mengirim detik atau milidetik.
        let ts = if ts < 100_000_000_000 { ts * 1000 } else { ts };
        let age = reference_unix * 1000 - ts;
        if age > MAX_LOCATION_AGE_MS || age < -MAX_LOCATION_AGE_MS {
            return Err(api_resp(422, json!({
                "message":"Data lokasi sudah basi. Ambil ulang lokasi lalu coba lagi.",
                "code":"stale_location","reason":"stale_location","age_ms":age
            })));
        }
    }
    let office_id = body["office_id"].as_i64()
        .or_else(|| user["office_id"].as_i64())
        .or_else(|| c.query_row("SELECT id FROM offices ORDER BY id LIMIT 1", [], |r| r.get(0)).ok());
    let Some(office_id) = office_id else {
        return Err(api_resp(503, json!({"message":"Kantor belum dikonfigurasi admin."})));
    };
    let office = c.query_row(
        "SELECT name,latitude,longitude,radius_m FROM offices WHERE id=?1",
        params![office_id],
        |r| Ok((r.get::<_, String>(0)?, r.get::<_, f64>(1)?, r.get::<_, f64>(2)?, r.get::<_, i64>(3)?)),
    );
    let Ok((office_name, olat, olng, radius)) = office else {
        return Err(api_resp(422, json!({"message":"Kantor tidak ditemukan."})));
    };
    let distance = geo::haversine_m(lat, lng, olat, olng);
    if distance > radius as f64 {
        return Err(api_resp(422, json!({
            "message":format!("Kamu berada {distance:.0} m dari {office_name}, di luar radius absensi {radius} m."),
            "code":"outside_geofence","reason":"outside_geofence",
            "distance_m":distance.round(),"radius_m":radius,"office_id":office_id
        })));
    }
    Ok(LocationCheck { lat, lng, office_id, distance_m: distance })
}

pub(crate) fn base64_decode(input: &str) -> Option<Vec<u8>> {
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

/// Selfie opsional tapi bila dikirim divalidasi ketat: base64 sah,
/// maks 2 MB, magic bytes JPEG/PNG. Disimpan sebagai file; DB menyimpan
/// path relatif + hash SHA-256 isi file.
pub(crate) fn save_selfie(
    body: &Value,
    user_id: i64,
    date: &str,
    kind: &str,
) -> Result<Option<(String, String)>, ApiError> {
    let Some(raw) = body["selfie_base64"].as_str().or_else(|| body["selfie"].as_str()) else {
        return Ok(None);
    };
    let raw = raw.trim();
    if raw.is_empty() {
        return Ok(None);
    }
    let b64 = raw.split_once(',').map(|(_, rest)| rest).unwrap_or(raw);
    // Tolak sejak awal bila perkiraan ukuran dekode melewati batas.
    if b64.len() / 4 * 3 > MAX_SELFIE_BYTES {
        return Err(api_resp(422, json!({"message":"Foto selfie terlalu besar (maks 2 MB)."})));
    }
    let Some(bytes) = base64_decode(b64) else {
        return Err(api_resp(422, json!({"message":"Foto selfie tidak valid (base64 rusak)."})));
    };
    if bytes.len() > MAX_SELFIE_BYTES {
        return Err(api_resp(422, json!({"message":"Foto selfie terlalu besar (maks 2 MB)."})));
    }
    let ext = if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        "jpg"
    } else if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        "png"
    } else {
        return Err(api_resp(422, json!({"message":"Foto selfie harus JPEG atau PNG."})));
    };
    let hash = authsvc::sha256_hex_bytes(&bytes);
    let dir = db::selfie_dir();
    let _ = std::fs::create_dir_all(&dir);
    let filename = format!("{user_id}_{date}_{kind}_{}.{ext}", &hash[..16]);
    if std::fs::write(dir.join(&filename), &bytes).is_err() {
        return Err(api_resp(500, json!({"message":"Foto selfie gagal disimpan di server."})));
    }
    Ok(Some((filename, hash)))
}

// ---------- Wajah: pendaftaran & verifikasi ----------

/// Hash selfie pendaftaran tanpa menyimpan fotonya. Menerima
/// `selfie_hash` siap pakai atau `selfie_base64` (dihash lalu dibuang).
fn selfie_hash_from(body: &Value) -> Result<Option<String>, ApiError> {
    if let Some(hash) = body["selfie_hash"].as_str().map(str::trim).filter(|h| !h.is_empty()) {
        return Ok(Some(hash.to_string()));
    }
    let Some(raw) = body["selfie_base64"].as_str().or_else(|| body["selfie"].as_str()) else {
        return Ok(None);
    };
    let raw = raw.trim();
    if raw.is_empty() {
        return Ok(None);
    }
    let b64 = raw.split_once(',').map(|(_, rest)| rest).unwrap_or(raw);
    if b64.len() / 4 * 3 > MAX_SELFIE_BYTES {
        return Err(api_err_code(422, "selfie_too_large", "Foto selfie terlalu besar (maks 2 MB)."));
    }
    let Some(bytes) = base64_decode(b64) else {
        return Err(api_err_code(422, "selfie_invalid", "Foto selfie tidak valid (base64 rusak)."));
    };
    if !(bytes.starts_with(&[0xFF, 0xD8, 0xFF]) || bytes.starts_with(&[0x89, b'P', b'N', b'G'])) {
        return Err(api_err_code(422, "selfie_invalid", "Foto selfie harus JPEG atau PNG."));
    }
    Ok(Some(authsvc::sha256_hex_bytes(&bytes)))
}

fn pin_from_body(body: &Value) -> Option<String> {
    body["pin"].as_str()
        .or_else(|| body["face_pin"].as_str())
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

fn valid_pin(pin: &str) -> bool {
    pin.len() == 6 && pin.chars().all(|ch| ch.is_ascii_digit())
}

pub async fn face_status(request: Request) -> Response {
    let Some(user) = auth(&request) else { return unauthorized() };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let c = db::conn();
    let pending: Value = c.query_row(
        "SELECT id FROM face_change_requests WHERE user_id=?1 AND status='pending'
         ORDER BY id DESC LIMIT 1",
        params![user_id], |r| r.get::<_, i64>(0))
        .map(|id| crate::application::approvals::face_change_json(&c, id))
        .unwrap_or(json!(null));
    let row = c.query_row(
        "SELECT dimension,mode,template_version,created_at,updated_at,pin_hash IS NOT NULL
         FROM face_templates WHERE user_id=?1",
        params![user_id],
        |r| Ok(json!({
            "enrolled": true,
            "dimension": r.get::<_, i64>(0)?,
            "mode": r.get::<_, String>(1)?,
            "template_version": r.get::<_, i64>(2)?,
            "enrolled_at": r.get::<_, Option<String>>(3)?,
            "updated_at": r.get::<_, Option<String>>(4)?,
            "pin_set": r.get::<_, i64>(5)? == 1,
            "threshold": face::threshold_for(&r.get::<_, String>(1)?)
        })),
    );
    match row {
        Ok(mut v) => {
            v["pending_face_change"] = json!(!pending.is_null());
            v["face_change_request"] = pending;
            resp(200, v)
        }
        Err(_) => resp(200, json!({
            "enrolled": false, "enrolled_at": null, "pin_set": false,
            "pending_face_change": !pending.is_null(),
            "face_change_request": pending,
            "threshold": face::threshold_for("landmark")
        })),
    }
}

/// Enroll pertama: wajib membuat PIN wajah 6 digit (disimpan hash).
/// Enroll ulang (ganti wajah): wajib PIN benar dan menjadi pengajuan
/// pending approval admin — template lama tetap aktif sampai disetujui.
pub async fn face_enroll(request: Request) -> Response {
    let Some(user) = auth(&request) else { return unauthorized() };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let body = body_json(&request);
    let Some(template) = face::template_from_body(&body) else {
        return err_code(422, "face_template_required",
            "Template wajah wajib dikirim (field template/face_template).");
    };
    if let Err(message) = face::validate(&template) {
        return err_code(422, "face_template_invalid", message);
    }
    let selfie_hash = match selfie_hash_from(&body) {
        Ok(v) => v,
        Err(r) => return r.into_response(),
    };
    let c = db::conn();
    // Pendaftaran wajah juga mengikat perangkat bila belum terikat;
    // dari perangkat asing ditolak agar wajah orang lain tidak didaftarkan.
    if let Some(device) = device_id_from(&body) {
        if let Err(r) = check_device(&c, user_id, &body) {
            return r.into_response();
        }
        bind_or_flag_device(&c, user_id, Some(&device));
    }
    let mode = face::mode_of(&template);
    let template_json = serde_json::to_string(&template).unwrap_or_default();
    let template_hash = authsvc::sha256_hex(&template_json);
    let version = body["detail"]["template_version"].as_i64()
        .or_else(|| body["template_version"].as_i64())
        .unwrap_or(1);
    let existing: Option<Option<String>> = c.query_row(
        "SELECT pin_hash FROM face_templates WHERE user_id=?1", params![user_id],
        |r| r.get(0)).ok();
    let pin = pin_from_body(&body);

    // Belum pernah enroll: buat template + PIN.
    let Some(existing_pin_hash) = existing else {
        let Some(pin) = pin else {
            return err_code(422, "pin_required",
                "Buat PIN wajah 6 digit saat pendaftaran wajah pertama.");
        };
        if !valid_pin(&pin) {
            return err_code(422, "pin_invalid", "PIN wajah harus tepat 6 digit angka.");
        }
        let pin_hash = authsvc::hash_password(&pin);
        let result = c.execute(
            "INSERT INTO face_templates(user_id,template,template_hash,selfie_hash,dimension,mode,template_version,pin_hash,created_at,updated_at)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,datetime('now'),datetime('now'))",
            params![user_id, template_json, template_hash, selfie_hash,
                    template.len() as i64, mode, version, pin_hash],
        );
        return match result {
            Ok(_) => {
                db::notify(&c, user_id, "Wajah terdaftar",
                    "Wajah kamu sudah terdaftar dan akan diverifikasi saat absensi. PIN wajah dipakai bila kamu mengganti wajah.", "face");
                resp(201, json!({
                    "message": "Wajah berhasil didaftarkan.",
                    "enrolled": true, "pin_set": true,
                    "dimension": template.len(), "mode": mode,
                    "template_version": version, "threshold": face::threshold_for(mode)
                }))
            }
            Err(_) => resp(500, json!({"message":"Pendaftaran wajah gagal disimpan."})),
        };
    };

    // Sudah terdaftar: ganti wajah wajib PIN benar -> pending admin.
    let Some(pin) = pin else {
        return err_code(422, "pin_required",
            "Masukkan PIN wajah untuk mengajukan ganti wajah.");
    };
    if !valid_pin(&pin) {
        return err_code(422, "pin_invalid", "PIN wajah harus tepat 6 digit angka.");
    }
    match &existing_pin_hash {
        Some(hash) => {
            if !authsvc::verify_password(&pin, hash) {
                return err_code(403, "pin_invalid", "PIN wajah salah. Pengajuan ganti wajah ditolak.");
            }
        }
        None => {
            // Akun lama sebelum PIN ada: PIN yang dikirim menjadi PIN-nya.
            let _ = c.execute(
                "UPDATE face_templates SET pin_hash=?1,updated_at=datetime('now') WHERE user_id=?2",
                params![authsvc::hash_password(&pin), user_id]);
        }
    }
    // Satu pengajuan pending per pengguna: pengajuan terbaru menggantikan.
    let pending_id: Option<i64> = c.query_row(
        "SELECT id FROM face_change_requests WHERE user_id=?1 AND status='pending'
         ORDER BY id DESC LIMIT 1",
        params![user_id], |r| r.get(0)).ok();
    let result = match pending_id {
        Some(id) => c.execute(
            "UPDATE face_change_requests SET new_template=?1,new_template_hash=?2,selfie_hash=?3,
             dimension=?4,mode=?5,template_version=?6,updated_at=datetime('now') WHERE id=?7",
            params![template_json, template_hash, selfie_hash, template.len() as i64,
                    mode, version, id]).map(|_| id),
        None => c.execute(
            "INSERT INTO face_change_requests(user_id,new_template,new_template_hash,selfie_hash,
               dimension,mode,template_version,status,created_at,updated_at)
             VALUES(?1,?2,?3,?4,?5,?6,?7,'pending',datetime('now'),datetime('now'))",
            params![user_id, template_json, template_hash, selfie_hash,
                    template.len() as i64, mode, version])
            .map(|_| c.last_insert_rowid()),
    };
    match result {
        Ok(request_id) => {
            db::notify(&c, user_id, "Pengajuan ganti wajah terkirim",
                "Wajah baru menunggu persetujuan admin. Wajah lama tetap dipakai sampai disetujui.", "face");
            notifications::notify_approvers(&c, user_id, "Ganti wajah menunggu persetujuan",
                &format!("{} mengajukan ganti wajah dan menunggu persetujuan admin.",
                    user["name"].as_str().unwrap_or("Karyawan")),
                "face", true);
            resp(202, json!({
                "message": "Pengajuan ganti wajah terkirim dan menunggu persetujuan admin. Wajah lama tetap aktif.",
                "enrolled": true, "pin_set": true, "pending_approval": true,
                "pending_face_change": true,
                "face_change_request": crate::application::approvals::face_change_json(&c, request_id),
                "dimension": template.len(), "mode": mode,
                "template_version": version, "threshold": face::threshold_for(mode)
            }))
        }
        Err(_) => resp(500, json!({"message":"Pengajuan ganti wajah gagal disimpan."})),
    }
}

/// Selfie wajib untuk absensi masuk/pulang (bukti kehadiran orangnya,
/// bukan hanya perangkatnya).
pub(crate) fn require_selfie(body: &Value, user_id: i64, date: &str, kind: &str)
    -> Result<(String, String), ApiError>
{
    match save_selfie(body, user_id, date, kind)? {
        Some(v) => Ok(v),
        None => Err(api_err_code(422, "selfie_required",
            "Selfie wajib untuk absensi. Ambil foto wajah lalu coba lagi.")),
    }
}

/// Gerbang wajah absensi. Belum terdaftar -> face_not_enrolled;
/// template absen hilang -> face_template_required; skor di bawah
/// ambang -> face_mismatch. Mengembalikan skor kemiripan.
pub(crate) fn verify_face(c: &rusqlite::Connection, user_id: i64, body: &Value) -> Result<f64, ApiError> {
    if !face::face_required() {
        return Ok(1.0);
    }
    let enrolled = c.query_row(
        "SELECT template,mode FROM face_templates WHERE user_id=?1",
        params![user_id],
        |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
    );
    let Ok((template_json, mode)) = enrolled else {
        return Err(api_err_code(422, "face_not_enrolled",
            "Wajah belum terdaftar. Daftarkan wajah dulu sebelum absensi."));
    };
    let Some(candidate) = face::template_from_body(body) else {
        return Err(api_err_code(422, "face_template_required",
            "Verifikasi wajah wajib: template wajah tidak terkirim."));
    };
    if let Err(message) = face::validate(&candidate) {
        return Err(api_err_code(422, "face_template_invalid", message));
    }
    let enrolled_template: Vec<f64> = serde_json::from_str(&template_json).unwrap_or_default();
    let threshold = face::threshold_for(&mode);
    match face::similarity(&enrolled_template, &candidate, &mode) {
        Some(score) if score >= threshold => Ok(score),
        Some(score) => Err(api_resp(422, json!({
            "message": "Wajah tidak cocok dengan wajah terdaftar. Absensi ditolak.",
            "code": "face_mismatch", "reason": "face_mismatch",
            "score": (score * 10000.0).round() / 10000.0, "threshold": threshold
        }))),
        None => Err(api_err_code(422, "face_mismatch",
            "Template wajah tidak dapat dibandingkan dengan pendaftaran. Daftarkan ulang wajah.")),
    }
}
