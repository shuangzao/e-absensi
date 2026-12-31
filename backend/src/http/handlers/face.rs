//! Gerbang absensi (geofence, anti fake GPS, selfie, perangkat,
//! wajah) + handler pendaftaran/status wajah dengan PIN.

use laravel::prelude::*;
use serde_json::{json, Value};

use super::common::*;
use crate::infrastructure::notifications;
use crate::repositories::{attendances, face as face_repo, offices};
use crate::services::{auth as authsvc, db, face, geo, security};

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
pub(crate) async fn validate_location(
    user: &Value,
    body: &Value,
    reference_unix: i64,
    reference_local: &str,
    wfh_approved: bool,
) -> Result<LocationCheck, ApiError> {
    let lat = body["latitude"].as_f64().or_else(|| body["lat"].as_f64());
    let lng = body["longitude"].as_f64().or_else(|| body["lng"].as_f64());
    let (Some(lat), Some(lng)) = (lat, lng) else {
        return Err(api_resp(
            422,
            json!({"message":"Koordinat latitude/longitude wajib dikirim."}),
        ));
    };
    if !geo::valid_coord(lat, lng) {
        return Err(api_resp(422, json!({"message":"Koordinat tidak valid."})));
    }
    // Anti fake GPS: flag mock WAJIB dikirim (hilang = klien
    // dimodifikasi / replay payload lama) dan mock ditolak mentah.
    let Some(is_mock) = body["is_mock"]
        .as_bool()
        .or_else(|| body["isMock"].as_bool())
    else {
        return Err(api_resp(
            422,
            json!({
                "message":"Data lokasi tidak lengkap (flag mock GPS wajib). Perbarui aplikasi lalu coba lagi.",
                "code":"location_incomplete","reason":"location_incomplete"
            }),
        ));
    };
    if is_mock {
        return Err(api_resp(
            422,
            json!({
                "message":"Lokasi palsu (mock GPS) terdeteksi. Matikan aplikasi fake GPS lalu coba lagi.",
                "code":"mock_location","reason":"mock_location"
            }),
        ));
    }
    // Akurasi wajib + tidak terlalu buruk: posisi tidak bisa
    // dipercaya untuk geofence bila akurasinya longgar.
    let Some(acc) = body["accuracy_m"]
        .as_f64()
        .or_else(|| body["accuracy"].as_f64())
    else {
        return Err(api_resp(
            422,
            json!({
                "message":"Data lokasi tidak lengkap (akurasi GPS wajib). Perbarui aplikasi lalu coba lagi.",
                "code":"location_incomplete","reason":"location_incomplete"
            }),
        ));
    };
    {
        if !acc.is_finite() || acc <= 0.0 || acc > MAX_ACCURACY_M {
            return Err(api_resp(
                422,
                json!({
                    "message":format!("Akurasi GPS terlalu buruk ({acc:.0} m). Tunggu sinyal GPS stabil lalu coba lagi."),
                    "code":"poor_accuracy","reason":"poor_accuracy","accuracy_m":acc,"max_accuracy_m":MAX_ACCURACY_M
                }),
            ));
        }
    }
    // Timestamp fix GPS wajib (epoch ms): basi/masa depan = replay.
    // String ISO di field timestamp tidak diterima sebagai bukti
    // kesegaran lokasi.
    let Some(ts) = body["location_timestamp_ms"]
        .as_i64()
        .or_else(|| body["timestamp_ms"].as_i64())
        .or_else(|| body["timestamp"].as_i64())
    else {
        return Err(api_resp(
            422,
            json!({
                "message":"Data lokasi tidak lengkap (timestamp GPS wajib). Perbarui aplikasi lalu coba lagi.",
                "code":"location_incomplete","reason":"location_incomplete"
            }),
        ));
    };
    {
        // Klien dapat mengirim detik atau milidetik.
        let ts = if ts < 100_000_000_000 { ts * 1000 } else { ts };
        let age = reference_unix * 1000 - ts;
        if age > MAX_LOCATION_AGE_MS || age < -MAX_LOCATION_AGE_MS {
            return Err(api_resp(
                422,
                json!({
                    "message":"Data lokasi sudah basi. Ambil ulang lokasi lalu coba lagi.",
                    "code":"stale_location","reason":"stale_location","age_ms":age
                }),
            ));
        }
    }
    // Kantor karyawan yang sudah ditetapkan admin tidak bisa
    // diganti klien (memilih kantor jauh yang kebetulan dekat
    // posisi palsu). Belum ditetapkan: boleh memilih.
    // WFH disetujui hari itu: geofence kantor tidak berlaku, tetapi
    // mock/akurasi/timestamp di atas tetap wajib dan jarak ke kantor
    // tetap dicatat sebagai bukti.
    if !wfh_approved {
        if let (Some(assigned), Some(requested)) =
            (user["office_id"].as_i64(), body["office_id"].as_i64())
        {
            if assigned != requested {
                return Err(api_resp(
                    422,
                    json!({
                        "message":"Kantor absensi tidak sesuai penugasan admin.",
                        "code":"office_mismatch","reason":"office_mismatch"
                    }),
                ));
            }
        }
    }
    let office_id = match user["office_id"]
        .as_i64()
        .or_else(|| body["office_id"].as_i64())
    {
        Some(id) => Some(id),
        None => offices::first_office_id().await,
    };
    let Some(office_id) = office_id else {
        return Err(api_resp(
            503,
            json!({"message":"Kantor belum dikonfigurasi admin."}),
        ));
    };
    let Some((office_name, olat, olng, radius)) = offices::office_geofence(office_id).await else {
        return Err(api_resp(422, json!({"message":"Kantor tidak ditemukan."})));
    };
    let distance = geo::haversine_m(lat, lng, olat, olng);
    if !wfh_approved && distance > radius as f64 {
        return Err(api_resp(
            422,
            json!({
                "message":format!("Kamu berada {distance:.0} m dari {office_name}, di luar radius absensi {radius} m."),
                "code":"outside_geofence","reason":"outside_geofence",
                "distance_m":distance.round(),"radius_m":radius,"office_id":office_id
            }),
        ));
    }
    // Anti teleport: jarak dari absensi terakhir dibagi selisih
    // waktu tidak boleh mustahil (>300 km/jam sejauh >1 km).
    let user_id = user["id"].as_i64().unwrap_or_default();
    let last = attendances::last_attendance_location(user_id, reference_local).await;
    if let Some((plat, plng, secs)) = last {
        let moved = geo::haversine_m(lat, lng, plat, plng);
        let kmh = moved / secs * 3.6;
        if moved > 1000.0 && kmh > MAX_SPEED_KMH {
            return Err(api_resp(
                422,
                json!({
                    "message":"Lokasi berpindah tidak wajar dari absensi terakhir. Absensi ditolak; matikan fake GPS lalu coba lagi.",
                    "code":"impossible_travel","reason":"impossible_travel",
                    "distance_m":moved.round(),"speed_kmh":kmh.round()
                }),
            ));
        }
    }
    Ok(LocationCheck {
        lat,
        lng,
        office_id,
        distance_m: distance,
    })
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
    let Some(raw) = body["selfie_base64"]
        .as_str()
        .or_else(|| body["selfie"].as_str())
    else {
        return Ok(None);
    };
    let raw = raw.trim();
    if raw.is_empty() {
        return Ok(None);
    }
    let b64 = raw.split_once(',').map(|(_, rest)| rest).unwrap_or(raw);
    // Tolak sejak awal bila perkiraan ukuran dekode melewati batas.
    if b64.len() / 4 * 3 > MAX_SELFIE_BYTES {
        return Err(api_resp(
            422,
            json!({"message":"Foto selfie terlalu besar (maks 2 MB)."}),
        ));
    }
    let Some(bytes) = base64_decode(b64) else {
        return Err(api_resp(
            422,
            json!({"message":"Foto selfie tidak valid (base64 rusak)."}),
        ));
    };
    if bytes.len() > MAX_SELFIE_BYTES {
        return Err(api_resp(
            422,
            json!({"message":"Foto selfie terlalu besar (maks 2 MB)."}),
        ));
    }
    let ext = if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        "jpg"
    } else if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        "png"
    } else {
        return Err(api_resp(
            422,
            json!({"message":"Foto selfie harus JPEG atau PNG."}),
        ));
    };
    let hash = authsvc::sha256_hex_bytes(&bytes);
    let dir = db::selfie_dir();
    let _ = std::fs::create_dir_all(&dir);
    let filename = format!("{user_id}_{date}_{kind}_{}.{ext}", &hash[..16]);
    if std::fs::write(dir.join(&filename), &bytes).is_err() {
        return Err(api_resp(
            500,
            json!({"message":"Foto selfie gagal disimpan di server."}),
        ));
    }
    Ok(Some((filename, hash)))
}

// ---------- Wajah: pendaftaran & verifikasi ----------

/// Hash selfie pendaftaran tanpa menyimpan fotonya. Menerima
/// `selfie_hash` siap pakai atau `selfie_base64` (dihash lalu dibuang).
fn selfie_hash_from(body: &Value) -> Result<Option<String>, ApiError> {
    if let Some(hash) = body["selfie_hash"]
        .as_str()
        .map(str::trim)
        .filter(|h| !h.is_empty())
    {
        return Ok(Some(hash.to_string()));
    }
    let Some(raw) = body["selfie_base64"]
        .as_str()
        .or_else(|| body["selfie"].as_str())
    else {
        return Ok(None);
    };
    let raw = raw.trim();
    if raw.is_empty() {
        return Ok(None);
    }
    let b64 = raw.split_once(',').map(|(_, rest)| rest).unwrap_or(raw);
    if b64.len() / 4 * 3 > MAX_SELFIE_BYTES {
        return Err(api_err_code(
            422,
            "selfie_too_large",
            "Foto selfie terlalu besar (maks 2 MB).",
        ));
    }
    let Some(bytes) = base64_decode(b64) else {
        return Err(api_err_code(
            422,
            "selfie_invalid",
            "Foto selfie tidak valid (base64 rusak).",
        ));
    };
    if !(bytes.starts_with(&[0xFF, 0xD8, 0xFF]) || bytes.starts_with(&[0x89, b'P', b'N', b'G'])) {
        return Err(api_err_code(
            422,
            "selfie_invalid",
            "Foto selfie harus JPEG atau PNG.",
        ));
    }
    Ok(Some(authsvc::sha256_hex_bytes(&bytes)))
}

fn pin_from_body(body: &Value) -> Option<String> {
    body["pin"]
        .as_str()
        .or_else(|| body["face_pin"].as_str())
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

fn valid_pin(pin: &str) -> bool {
    pin.len() == 6 && pin.chars().all(|ch| ch.is_ascii_digit())
}

pub async fn face_status(request: Request) -> Response {
    let Some(user) = auth(&request).await else {
        return unauthorized();
    };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let pending: Value = match face_repo::pending_face_change_id(user_id).await {
        Some(id) => crate::application::approvals::face_change_json(id).await,
        None => json!(null),
    };
    match face_repo::face_status_row(user_id).await {
        Some((
            dimension,
            mode,
            template_version,
            created_at,
            updated_at,
            pin_set,
            formal_verified,
        )) => resp(
            200,
            json!({
                "enrolled": true,
                "dimension": dimension,
                "mode": mode,
                "template_version": template_version,
                "enrolled_at": created_at,
                "updated_at": updated_at,
                "pin_set": pin_set, "formal_verified": formal_verified,
                "threshold": face::threshold_for(&mode),
                "pending_face_change": !pending.is_null(),
                "face_change_request": pending
            }),
        ),
        None => resp(
            200,
            json!({
                "enrolled": false, "enrolled_at": null, "pin_set": false,
                "pending_face_change": !pending.is_null(),
                "face_change_request": pending,
                "threshold": face::threshold_for("landmark")
            }),
        ),
    }
}

/// Enroll pertama: wajib membuat PIN wajah 6 digit (disimpan hash).
/// Enroll ulang (ganti wajah): wajib PIN benar dan menjadi pengajuan
/// pending approval admin — template lama tetap aktif sampai disetujui.
pub async fn face_enroll(request: Request) -> Response {
    let Some(user) = auth(&request).await else {
        return unauthorized();
    };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let body = body_json(&request);
    let Some(template) = face::template_from_body(&body) else {
        return err_code(
            422,
            "face_template_required",
            "Template wajah wajib dikirim (field template/face_template).",
        );
    };
    if let Err(message) = face::validate(&template) {
        return err_code(422, "face_template_invalid", message);
    }
    // Liveness kedip + foto terkunci wajib: pendaftaran dari foto
    // orang lain / payload replay tanpa kamera ditolak.
    if body["liveness"].as_str() != Some("blink") {
        return err_code(
            422,
            "liveness_required",
            "Verifikasi kedip mata wajib untuk pendaftaran wajah. Perbarui aplikasi lalu coba lagi.",
        );
    }
    // Pakaian formal wajib: flag cek klien ditegakkan server,
    // enrollment kasual/tanpa flag ditolak sebelum template disimpan.
    let formal_checks = match crate::domain::hr::evaluate_formal_checks(&body) {
        Ok(summary) => summary.to_string(),
        Err(message) => {
            return err_code(422, "formal_attire_required", &message);
        }
    };
    let selfie_hash = match selfie_hash_from(&body) {
        Ok(Some(v)) => Some(v),
        Ok(None) => {
            return err_code(
                422,
                "selfie_required",
                "Foto wajah terkunci wajib dikirim saat pendaftaran wajah.",
            );
        }
        Err(r) => return r.into_response(),
    };
    // Perangkat wajib + terikat: dari perangkat asing ditolak agar
    // wajah orang lain tidak didaftarkan ke akun ini.
    let device = match check_device(user_id, &body).await {
        Ok(d) => d,
        Err(r) => return r.into_response(),
    };
    bind_or_flag_device(user_id, Some(&device)).await;
    let mode = face::mode_of(&template);
    let template_json = serde_json::to_string(&template).unwrap_or_default();
    let template_hash = authsvc::sha256_hex(&template_json);
    let version = body["detail"]["template_version"]
        .as_i64()
        .or_else(|| body["template_version"].as_i64())
        .unwrap_or(1);
    let existing = face_repo::existing_pin_hash(user_id).await;
    let pin = pin_from_body(&body);

    // Belum pernah enroll: buat template + PIN.
    let Some(existing_pin_hash) = existing else {
        let Some(pin) = pin else {
            return err_code(
                422,
                "pin_required",
                "Buat PIN wajah 6 digit saat pendaftaran wajah pertama.",
            );
        };
        if !valid_pin(&pin) {
            return err_code(422, "pin_invalid", "PIN wajah harus tepat 6 digit angka.");
        }
        let pin_hash = authsvc::hash_password(&pin);
        let saved = face_repo::insert_face_template(&face_repo::NewFaceTemplate {
            user_id,
            template: &template_json,
            template_hash: &template_hash,
            selfie_hash: selfie_hash.as_deref(),
            dimension: template.len() as i64,
            mode,
            template_version: version,
            pin_hash: &pin_hash,
            formal_checks: Some(&formal_checks),
        })
        .await;
        return if saved {
            db::notify(user_id, "Wajah terdaftar",
                "Wajah kamu sudah terdaftar dan akan diverifikasi saat absensi. PIN wajah dipakai bila kamu mengganti wajah.", "face").await;
            resp(
                201,
                json!({
                    "message": "Wajah berhasil didaftarkan.",
                    "enrolled": true, "pin_set": true,
                    "dimension": template.len(), "mode": mode,
                    "template_version": version, "threshold": face::threshold_for(mode)
                }),
            )
        } else {
            resp(500, json!({"message":"Pendaftaran wajah gagal disimpan."}))
        };
    };

    // Sudah terdaftar: ganti wajah wajib PIN benar -> pending admin.
    let Some(pin) = pin else {
        return err_code(
            422,
            "pin_required",
            "Masukkan PIN wajah untuk mengajukan ganti wajah.",
        );
    };
    if !valid_pin(&pin) {
        return err_code(422, "pin_invalid", "PIN wajah harus tepat 6 digit angka.");
    }
    let pin_key = security::attempt_key(&request, "face-pin", &user_id.to_string());
    if let Err(r) = security::check_not_locked(&pin_key).await {
        return r;
    }
    match &existing_pin_hash {
        Some(hash) => {
            if !authsvc::verify_password(&pin, hash) {
                if let Some(locked) = security::record_failure(
                    &pin_key,
                    security::PIN_MAX_FAILURES,
                    security::WINDOW_SECONDS,
                    security::LOCK_SECONDS,
                )
                .await
                {
                    return locked;
                }
                return err_code(
                    403,
                    "pin_invalid",
                    "PIN wajah salah. Pengajuan ganti wajah ditolak.",
                );
            }
            security::clear(&pin_key).await;
            if authsvc::needs_rehash(hash) {
                face_repo::set_pin_hash(user_id, &authsvc::hash_password(&pin)).await;
            }
        }
        None => {
            // Akun lama sebelum PIN ada: PIN yang dikirim menjadi PIN-nya.
            face_repo::set_pin_hash(user_id, &authsvc::hash_password(&pin)).await;
        }
    }
    // Satu pengajuan pending per pengguna: pengajuan terbaru menggantikan.
    let result = face_repo::save_face_change(&face_repo::FaceChangeInput {
        user_id,
        new_template: &template_json,
        new_template_hash: &template_hash,
        selfie_hash: selfie_hash.as_deref(),
        dimension: template.len() as i64,
        mode,
        template_version: version,
        formal_checks: Some(&formal_checks),
    })
    .await;
    match result {
        Some(request_id) => {
            db::notify(
                user_id,
                "Pengajuan ganti wajah terkirim",
                "Wajah baru menunggu persetujuan admin. Wajah lama tetap dipakai sampai disetujui.",
                "face",
            )
            .await;
            notifications::notify_approvers(
                user_id,
                "Ganti wajah menunggu persetujuan",
                &format!(
                    "{} mengajukan ganti wajah dan menunggu persetujuan admin.",
                    user["name"].as_str().unwrap_or("Karyawan")
                ),
                "face",
                true,
            )
            .await;
            resp(
                202,
                json!({
                    "message": "Pengajuan ganti wajah terkirim dan menunggu persetujuan admin. Wajah lama tetap aktif.",
                    "enrolled": true, "pin_set": true, "pending_approval": true,
                    "pending_face_change": true,
                    "face_change_request": crate::application::approvals::face_change_json(request_id).await,
                    "dimension": template.len(), "mode": mode,
                    "template_version": version, "threshold": face::threshold_for(mode)
                }),
            )
        }
        None => resp(
            500,
            json!({"message":"Pengajuan ganti wajah gagal disimpan."}),
        ),
    }
}

/// Selfie wajib untuk absensi masuk/pulang (bukti kehadiran orangnya,
/// bukan hanya perangkatnya).
pub(crate) async fn require_selfie(
    body: &Value,
    user_id: i64,
    date: &str,
    kind: &str,
) -> Result<(String, String), ApiError> {
    match save_selfie(body, user_id, date, kind)? {
        Some(v) => {
            // Anti replay: foto persis sama pernah dipakai absensi
            // siapa pun (termasuk masuk vs pulang hari yang sama)
            // = foto lama dipakai ulang, ditolak + file dihapus.
            let reused = attendances::selfie_hash_reused(&v.1).await;
            if reused {
                let _ = std::fs::remove_file(db::selfie_dir().join(&v.0));
                return Err(api_err_code(
                    422,
                    "selfie_replay",
                    "Foto selfie ini sudah pernah dipakai. Ambil selfie baru langsung dari kamera.",
                ));
            }
            Ok(v)
        }
        None => Err(api_err_code(
            422,
            "selfie_required",
            "Selfie wajib untuk absensi. Ambil foto wajah lalu coba lagi.",
        )),
    }
}

/// Gerbang wajah absensi. Belum terdaftar -> face_not_enrolled;
/// template absen hilang -> face_template_required; skor di bawah
/// ambang -> face_mismatch. Mengembalikan skor kemiripan.
pub(crate) async fn verify_face(user_id: i64, body: &Value) -> Result<(f64, String), ApiError> {
    if !face::face_required() {
        return Ok((1.0, String::new()));
    }
    verify_face_strict(user_id, body).await
}

/// Verifikasi wajah TANPA pengecualian FACE_REQUIRED: gerbang
/// slip gaji tidak boleh ikut mati oleh saklar darurat absensi.
/// Template kandidat wajib cocok template terdaftar di server +
/// liveness kedip; flag klien saja tidak pernah cukup.
pub(crate) async fn verify_face_strict(
    user_id: i64,
    body: &Value,
) -> Result<(f64, String), ApiError> {
    // Liveness kedip wajib tiap selfie absen (foto tidak berkedip).
    if body["liveness"].as_str() != Some("blink") {
        return Err(api_err_code(
            422,
            "liveness_required",
            "Verifikasi kedip mata wajib untuk absensi. Perbarui aplikasi lalu coba lagi.",
        ));
    }
    let Some((template_json, mode)) = face_repo::enrolled_template(user_id).await else {
        return Err(api_err_code(
            422,
            "face_not_enrolled",
            "Wajah belum terdaftar. Daftarkan wajah dulu sebelum absensi.",
        ));
    };
    let Some(candidate) = face::template_from_body(body) else {
        return Err(api_err_code(
            422,
            "face_template_required",
            "Verifikasi wajah wajib: template wajah tidak terkirim.",
        ));
    };
    if let Err(message) = face::validate(&candidate) {
        return Err(api_err_code(422, "face_template_invalid", message));
    }
    // Template landmark harus benar-benar landmark ternormalisasi;
    // vektor bebas (embedding rekayasa) tidak diterima di mode ini.
    if mode == "landmark" && face::mode_of(&candidate) != "landmark" {
        return Err(api_err_code(
            422,
            "face_template_invalid",
            "Template wajah tidak valid.",
        ));
    }
    // Anti replay template: vektor persis sama dengan pendaftaran
    // atau absensi sebelumnya = payload lama dikirim ulang.
    let candidate_hash =
        authsvc::sha256_hex(&serde_json::to_string(&candidate).unwrap_or_default());
    let enrolled_hash = authsvc::sha256_hex(
        &serde_json::to_string(
            &serde_json::from_str::<Vec<f64>>(&template_json).unwrap_or_default(),
        )
        .unwrap_or_default(),
    );
    let replayed = attendances::face_template_hash_replayed(user_id, &candidate_hash).await;
    if candidate_hash == enrolled_hash || replayed {
        return Err(api_err_code(
            422,
            "face_replay",
            "Data wajah ini sudah pernah dipakai. Ambil selfie baru langsung dari kamera.",
        ));
    }
    let enrolled_template: Vec<f64> = serde_json::from_str(&template_json).unwrap_or_default();
    let threshold = face::threshold_for(&mode);
    match face::similarity(&enrolled_template, &candidate, &mode) {
        Some(score) if score >= threshold => Ok((score, candidate_hash)),
        Some(score) => Err(api_resp(
            422,
            json!({
                "message": "Wajah tidak cocok dengan wajah terdaftar. Absensi ditolak.",
                "code": "face_mismatch", "reason": "face_mismatch",
                "score": (score * 10000.0).round() / 10000.0, "threshold": threshold
            }),
        )),
        None => Err(api_err_code(
            422,
            "face_mismatch",
            "Template wajah tidak dapat dibandingkan dengan pendaftaran. Daftarkan ulang wajah.",
        )),
    }
}
