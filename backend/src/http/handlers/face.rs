//! Gerbang absensi (geofence, anti fake GPS, selfie, perangkat,
//! wajah) + handler pendaftaran/status wajah dengan PIN.

use laravel::prelude::*;
use serde_json::{Value, json};

use super::common::*;
use crate::infrastructure::notifications;
use crate::repositories::{Insert, Select, Update, col, now, query, raw};
use crate::services::{auth as authsvc, db, face, geo};

// ---------- Absensi: geofence + anti fake GPS + selfie ----------

const MAX_SELFIE_BYTES: usize = 2 * 1024 * 1024;
const MAX_ACCURACY_M: f64 = 50.0;
const MAX_LOCATION_AGE_MS: i64 = 2 * 60 * 1000;
/// Kecepatan mustahil antar dua absensi (teleport/fake GPS lompat).
const MAX_SPEED_KMH: f64 = 300.0;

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
    reference_local: &str,
) -> Result<LocationCheck, ApiError> {
    let lat = body["latitude"].as_f64().or_else(|| body["lat"].as_f64());
    let lng = body["longitude"].as_f64().or_else(|| body["lng"].as_f64());
    let (Some(lat), Some(lng)) = (lat, lng) else {
        return Err(api_resp(422, json!({"message":"Koordinat latitude/longitude wajib dikirim."})));
    };
    if !geo::valid_coord(lat, lng) {
        return Err(api_resp(422, json!({"message":"Koordinat tidak valid."})));
    }
    // Anti fake GPS: flag mock WAJIB dikirim (hilang = klien
    // dimodifikasi / replay payload lama) dan mock ditolak mentah.
    let Some(is_mock) = body["is_mock"].as_bool()
        .or_else(|| body["isMock"].as_bool()) else {
        return Err(api_resp(422, json!({
            "message":"Data lokasi tidak lengkap (flag mock GPS wajib). Perbarui aplikasi lalu coba lagi.",
            "code":"location_incomplete","reason":"location_incomplete"
        })));
    };
    if is_mock {
        return Err(api_resp(422, json!({
            "message":"Lokasi palsu (mock GPS) terdeteksi. Matikan aplikasi fake GPS lalu coba lagi.",
            "code":"mock_location","reason":"mock_location"
        })));
    }
    // Akurasi wajib + tidak terlalu buruk: posisi tidak bisa
    // dipercaya untuk geofence bila akurasinya longgar.
    let Some(acc) = body["accuracy_m"].as_f64().or_else(|| body["accuracy"].as_f64()) else {
        return Err(api_resp(422, json!({
            "message":"Data lokasi tidak lengkap (akurasi GPS wajib). Perbarui aplikasi lalu coba lagi.",
            "code":"location_incomplete","reason":"location_incomplete"
        })));
    };
    {
        if !acc.is_finite() || acc <= 0.0 || acc > MAX_ACCURACY_M {
            return Err(api_resp(422, json!({
                "message":format!("Akurasi GPS terlalu buruk ({acc:.0} m). Tunggu sinyal GPS stabil lalu coba lagi."),
                "code":"poor_accuracy","reason":"poor_accuracy","accuracy_m":acc,"max_accuracy_m":MAX_ACCURACY_M
            })));
        }
    }
    // Timestamp fix GPS wajib (epoch ms): basi/masa depan = replay.
    // String ISO di field timestamp tidak diterima sebagai bukti
    // kesegaran lokasi.
    let Some(ts) = body["location_timestamp_ms"].as_i64()
        .or_else(|| body["timestamp_ms"].as_i64())
        .or_else(|| body["timestamp"].as_i64()) else {
        return Err(api_resp(422, json!({
            "message":"Data lokasi tidak lengkap (timestamp GPS wajib). Perbarui aplikasi lalu coba lagi.",
            "code":"location_incomplete","reason":"location_incomplete"
        })));
    };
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
    // Kantor karyawan yang sudah ditetapkan admin tidak bisa
    // diganti klien (memilih kantor jauh yang kebetulan dekat
    // posisi palsu). Belum ditetapkan: boleh memilih.
    if let (Some(assigned), Some(requested)) =
        (user["office_id"].as_i64(), body["office_id"].as_i64())
    {
        if assigned != requested {
            return Err(api_resp(422, json!({
                "message":"Kantor absensi tidak sesuai penugasan admin.",
                "code":"office_mismatch","reason":"office_mismatch"
            })));
        }
    }
    let office_id = user["office_id"].as_i64()
        .or_else(|| body["office_id"].as_i64())
        .or_else(|| {
            Select::table("offices")
                .columns(vec![col("id")])
                .order_by("id")
                .first(c, |r| r.get(0))
                .ok()
        });
    let Some(office_id) = office_id else {
        return Err(api_resp(503, json!({"message":"Kantor belum dikonfigurasi admin."})));
    };
    let office = Select::table("offices")
        .columns(vec![
            col("name"), col("latitude"), col("longitude"), col("radius_m"),
        ])
        .where_eq("id", office_id)
        .first(c, |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, f64>(1)?, r.get::<_, f64>(2)?, r.get::<_, i64>(3)?))
        });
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
    // Anti teleport: jarak dari absensi terakhir dibagi selisih
    // waktu tidak boleh mustahil (>300 km/jam sejauh >1 km).
    let user_id = user["id"].as_i64().unwrap_or_default();
    let last = last_attendance_location(c, user_id, reference_local);
    if let Some((plat, plng, secs)) = last {
        let moved = geo::haversine_m(lat, lng, plat, plng);
        let kmh = moved / secs * 3.6;
        if moved > 1000.0 && kmh > MAX_SPEED_KMH {
            return Err(api_resp(422, json!({
                "message":"Lokasi berpindah tidak wajar dari absensi terakhir. Absensi ditolak; matikan fake GPS lalu coba lagi.",
                "code":"impossible_travel","reason":"impossible_travel",
                "distance_m":moved.round(),"speed_kmh":kmh.round()
            })));
        }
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
    let pending: Value = pending_face_change_id(&c, user_id)
        .map(|id| crate::application::approvals::face_change_json(&c, id))
        .unwrap_or(json!(null));
    let row = Select::table("face_templates")
        .columns(vec![
            col("dimension"), col("mode"), col("template_version"),
            col("created_at"), col("updated_at"), raw("pin_hash IS NOT NULL"),
        ])
        .where_eq("user_id", user_id)
        .first(&c, |r| Ok(json!({
            "enrolled": true,
            "dimension": r.get::<_, i64>(0)?,
            "mode": r.get::<_, String>(1)?,
            "template_version": r.get::<_, i64>(2)?,
            "enrolled_at": r.get::<_, Option<String>>(3)?,
            "updated_at": r.get::<_, Option<String>>(4)?,
            "pin_set": r.get::<_, i64>(5)? == 1,
            "threshold": face::threshold_for(&r.get::<_, String>(1)?)
        })));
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
    // Liveness kedip + foto terkunci wajib: pendaftaran dari foto
    // orang lain / payload replay tanpa kamera ditolak.
    if body["liveness"].as_str() != Some("blink") {
        return err_code(422, "liveness_required",
            "Verifikasi kedip mata wajib untuk pendaftaran wajah. Perbarui aplikasi lalu coba lagi.");
    }
    let selfie_hash = match selfie_hash_from(&body) {
        Ok(Some(v)) => Some(v),
        Ok(None) => return err_code(422, "selfie_required",
            "Foto wajah terkunci wajib dikirim saat pendaftaran wajah."),
        Err(r) => return r.into_response(),
    };
    let c = db::conn();
    // Perangkat wajib + terikat: dari perangkat asing ditolak agar
    // wajah orang lain tidak didaftarkan ke akun ini.
    let device = match check_device(&c, user_id, &body) {
        Ok(d) => d,
        Err(r) => return r.into_response(),
    };
    bind_or_flag_device(&c, user_id, Some(&device));
    let mode = face::mode_of(&template);
    let template_json = serde_json::to_string(&template).unwrap_or_default();
    let template_hash = authsvc::sha256_hex(&template_json);
    let version = body["detail"]["template_version"].as_i64()
        .or_else(|| body["template_version"].as_i64())
        .unwrap_or(1);
    let existing: Option<Option<String>> = Select::table("face_templates")
        .columns(vec![col("pin_hash")])
        .where_eq("user_id", user_id)
        .first(&c, |r| r.get(0))
        .ok();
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
        let result = Insert::into("face_templates")
            .value("user_id", user_id)
            .value("template", template_json.as_str())
            .value("template_hash", template_hash.as_str())
            .value("selfie_hash", selfie_hash.as_deref())
            .value("dimension", template.len() as i64)
            .value("mode", mode)
            .value("template_version", version)
            .value("pin_hash", pin_hash)
            .expr("created_at", now())
            .expr("updated_at", now())
            .execute(&c);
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
            let _ = Update::table("face_templates")
                .set("pin_hash", authsvc::hash_password(&pin))
                .set_expr("updated_at", now())
                .where_eq("user_id", user_id)
                .execute(&c);
        }
    }
    // Satu pengajuan pending per pengguna: pengajuan terbaru menggantikan.
    let pending_id: Option<i64> = pending_face_change_id(&c, user_id);
    let result = match pending_id {
        Some(id) => Update::table("face_change_requests")
            .set("new_template", template_json.as_str())
            .set("new_template_hash", template_hash.as_str())
            .set("selfie_hash", selfie_hash.as_deref())
            .set("dimension", template.len() as i64)
            .set("mode", mode)
            .set("template_version", version)
            .set_expr("updated_at", now())
            .where_eq("id", id)
            .execute(&c)
            .map(|_| id),
        None => Insert::into("face_change_requests")
            .value("user_id", user_id)
            .value("new_template", template_json.as_str())
            .value("new_template_hash", template_hash.as_str())
            .value("selfie_hash", selfie_hash.as_deref())
            .value("dimension", template.len() as i64)
            .value("mode", mode)
            .value("template_version", version)
            .value("status", "pending")
            .expr("created_at", now())
            .expr("updated_at", now())
            .execute(&c)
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
pub(crate) fn require_selfie(c: &rusqlite::Connection, body: &Value, user_id: i64, date: &str, kind: &str)
    -> Result<(String, String), ApiError>
{
    match save_selfie(body, user_id, date, kind)? {
        Some(v) => {
            // Anti replay: foto persis sama pernah dipakai absensi
            // siapa pun (termasuk masuk vs pulang hari yang sama)
            // = foto lama dipakai ulang, ditolak + file dihapus.
            let reused: bool = Select::table("attendances")
                .where_eq("selfie_in_hash", v.1.as_str())
                .exists(c)
                || Select::table("attendances")
                    .where_eq("selfie_out_hash", v.1.as_str())
                    .exists(c);
            if reused {
                let _ = std::fs::remove_file(db::selfie_dir().join(&v.0));
                return Err(api_err_code(422, "selfie_replay",
                    "Foto selfie ini sudah pernah dipakai. Ambil selfie baru langsung dari kamera."));
            }
            Ok(v)
        }
        None => Err(api_err_code(422, "selfie_required",
            "Selfie wajib untuk absensi. Ambil foto wajah lalu coba lagi.")),
    }
}

/// Gerbang wajah absensi. Belum terdaftar -> face_not_enrolled;
/// template absen hilang -> face_template_required; skor di bawah
/// ambang -> face_mismatch. Mengembalikan skor kemiripan.
pub(crate) fn verify_face(c: &rusqlite::Connection, user_id: i64, body: &Value)
    -> Result<(f64, String), ApiError>
{
    if !face::face_required() {
        return Ok((1.0, String::new()));
    }
    // Liveness kedip wajib tiap selfie absen (foto tidak berkedip).
    if body["liveness"].as_str() != Some("blink") {
        return Err(api_err_code(422, "liveness_required",
            "Verifikasi kedip mata wajib untuk absensi. Perbarui aplikasi lalu coba lagi."));
    }
    let enrolled = Select::table("face_templates")
        .columns(vec![col("template"), col("mode")])
        .where_eq("user_id", user_id)
        .first(c, |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)));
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
    // Template landmark harus benar-benar landmark ternormalisasi;
    // vektor bebas (embedding rekayasa) tidak diterima di mode ini.
    if mode == "landmark" && face::mode_of(&candidate) != "landmark" {
        return Err(api_err_code(422, "face_template_invalid",
            "Template wajah tidak valid."));
    }
    // Anti replay template: vektor persis sama dengan pendaftaran
    // atau absensi sebelumnya = payload lama dikirim ulang.
    let candidate_hash = authsvc::sha256_hex(
        &serde_json::to_string(&candidate).unwrap_or_default());
    let enrolled_hash = authsvc::sha256_hex(
        &serde_json::to_string(
            &serde_json::from_str::<Vec<f64>>(&template_json).unwrap_or_default())
            .unwrap_or_default());
    let replayed: bool = Select::table("attendances")
        .where_eq("user_id", user_id)
        .where_eq("face_template_hash_in", candidate_hash.as_str())
        .exists(c)
        || Select::table("attendances")
            .where_eq("user_id", user_id)
            .where_eq("face_template_hash_out", candidate_hash.as_str())
            .exists(c);
    if candidate_hash == enrolled_hash || replayed {
        return Err(api_err_code(422, "face_replay",
            "Data wajah ini sudah pernah dipakai. Ambil selfie baru langsung dari kamera."));
    }
    let enrolled_template: Vec<f64> = serde_json::from_str(&template_json).unwrap_or_default();
    let threshold = face::threshold_for(&mode);
    match face::similarity(&enrolled_template, &candidate, &mode) {
        Some(score) if score >= threshold => Ok((score, candidate_hash)),
        Some(score) => Err(api_resp(422, json!({
            "message": "Wajah tidak cocok dengan wajah terdaftar. Absensi ditolak.",
            "code": "face_mismatch", "reason": "face_mismatch",
            "score": (score * 10000.0).round() / 10000.0, "threshold": threshold
        }))),
        None => Err(api_err_code(422, "face_mismatch",
            "Template wajah tidak dapat dibandingkan dengan pendaftaran. Daftarkan ulang wajah.")),
    }
}

// ---------- Repository lokal ----------

/// Pengajuan ganti wajah pending terbaru pengguna, bila ada.
fn pending_face_change_id(c: &rusqlite::Connection, user_id: i64) -> Option<i64> {
    Select::table("face_change_requests")
        .columns(vec![col("id")])
        .where_eq("user_id", user_id)
        .where_expr("status='pending'")
        .order_by("id DESC")
        .first(c, |r| r.get::<_, i64>(0))
        .ok()
}

/// Lokasi absensi terakhir (masuk atau pulang) sebelum waktu acuan,
/// beserta selisih detiknya, untuk cek anti-teleport.
///
/// Kompleks: UNION ALL dua arah absensi dengan selisih julianday
/// terhitung di SQL; builder tidak mendukung UNION, jadi lewat
/// complex_first di helper repository ini saja.
fn last_attendance_location(
    c: &rusqlite::Connection,
    user_id: i64,
    reference_local: &str,
) -> Option<(f64, f64, f64)> {
    query::complex_first(
        c,
        "SELECT lat,lng,secs FROM (
           SELECT check_in_lat AS lat,check_in_lng AS lng,
                  (julianday(?2)-julianday(check_in_at))*86400 AS secs,
                  check_in_at AS at FROM attendances
            WHERE user_id=?1 AND check_in_lat IS NOT NULL
           UNION ALL
           SELECT check_out_lat,check_out_lng,
                  (julianday(?2)-julianday(check_out_at))*86400,check_out_at
             FROM attendances
            WHERE user_id=?1 AND check_out_lat IS NOT NULL)
         WHERE secs > 0 ORDER BY at DESC LIMIT 1",
        &[&user_id, &reference_local],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )
    .ok()
}
