//! Mode offline: POST /api/attendance/sync dengan events[].
//!
//! Tiap event: client_event_id (idempoten per pengguna), kind
//! check_in/check_out/break_start/break_end, recorded_at (ISO/epoch,
//! maks 7 hari ke belakang), dan payload yang sama seperti endpoint
//! online (device_id, lat/lng, accuracy, is_mock, timestamp lokasi,
//! selfie_base64, face_template, note/outside_reason). Semua validasi
//! online tetap berlaku; timestamp lokasi dinilai terhadap
//! recorded_at, bukan waktu server menerima. Hasil per event;
//! pengiriman ulang client_event_id yang sama mengembalikan hasil
//! lama (duplicate=true) tanpa menerapkan ulang.

use laravel::prelude::*;
use serde_json::{Value, json};

use crate::domain::calendar;
use crate::http::handlers::{
    auth, body_json, do_break_end, do_break_start, do_check_in, do_check_out, err_code,
    moment_from_unix, resp, unauthorized,
};
use crate::repositories::{Insert, Select, col, now};
use crate::services::{clock, db};

const MAX_AGE_SECS: i64 = 7 * 24 * 3600;
const MAX_FUTURE_SECS: i64 = 5 * 60;
const MAX_EVENTS: usize = 100;

fn normalize_kind(raw: &str) -> Option<&'static str> {
    match raw.trim().to_lowercase().replace('-', "_").as_str() {
        "check_in" | "checkin" | "in" | "masuk" => Some("check_in"),
        "check_out" | "checkout" | "out" | "pulang" => Some("check_out"),
        "break_start" | "breakstart" | "istirahat_mulai" => Some("break_start"),
        "break_end" | "breakend" | "istirahat_selesai" => Some("break_end"),
        _ => None,
    }
}

fn recorded_unix(event: &Value) -> Option<i64> {
    let raw = &event["recorded_at"];
    if let Some(n) = raw.as_i64() {
        return Some(if n.abs() >= 100_000_000_000 { n / 1000 } else { n });
    }
    if let Some(f) = raw.as_f64() {
        let n = f as i64;
        return Some(if n.abs() >= 100_000_000_000 { n / 1000 } else { n });
    }
    raw.as_str().and_then(calendar::parse_recorded_at)
}

/// Payload event: field di event langsung, atau dibungkus `payload`.
fn payload_of(event: &Value) -> Value {
    let mut payload = event["payload"].clone();
    if !payload.is_object() {
        payload = json!({});
    }
    if let (Some(target), Some(source)) = (payload.as_object_mut(), event.as_object()) {
        for (key, value) in source {
            if key != "payload" {
                target.entry(key.clone()).or_insert_with(|| value.clone());
            }
        }
    }
    payload
}

pub async fn sync(request: Request) -> Response {
    let Some(user) = auth(&request) else { return unauthorized() };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let body = body_json(&request);
    let Some(events) = body["events"].as_array() else {
        return err_code(422, "validation", "Kirim events[] berisi kejadian absensi offline.");
    };
    if events.is_empty() || events.len() > MAX_EVENTS {
        return err_code(422, "validation", "events[] harus berisi 1 sampai 100 kejadian.");
    }
    let c = db::conn();
    let now_unix = clock::now_unix();

    // Terapkan kronologis menurut recorded_at; hasil dilaporkan dengan
    // client_event_id masing-masing.
    let mut ordered: Vec<(usize, &Value, Option<i64>)> = events
        .iter()
        .enumerate()
        .map(|(idx, event)| (idx, event, recorded_unix(event)))
        .collect();
    ordered.sort_by_key(|(_, _, recorded)| recorded.unwrap_or(i64::MAX));

    let mut results: Vec<Value> = Vec::new();
    for (_, event, recorded) in ordered {
        let client_event_id = event["client_event_id"].as_str()
            .map(str::trim).filter(|v| !v.is_empty() && v.len() <= 128)
            .map(str::to_string);
        let kind_raw = event["kind"].as_str()
            .or_else(|| event["type"].as_str()).unwrap_or_default();
        let kind = normalize_kind(kind_raw);

        // Idempoten: hasil lama dikembalikan apa adanya.
        if let Some(client_event_id) = &client_event_id {
            if let Ok(stored) = Select::table("attendance_sync_events")
                .columns(vec![col("result")])
                .where_eq("user_id", user_id)
                .where_eq("client_event_id", client_event_id.as_str())
                .first(&c, |r| r.get::<_, String>(0))
            {
                let mut result: Value = serde_json::from_str(&stored).unwrap_or(json!({}));
                result["duplicate"] = json!(true);
                if result["status"].as_str() == Some("accepted") {
                    result["status"] = json!("duplicate");
                }
                results.push(result);
                continue;
            }
        }

        let mut result = json!({
            "client_event_id": client_event_id,
            "kind": kind.unwrap_or(kind_raw),
            "duplicate": false,
        });
        let reject = |result: &mut Value, status: u16, code: &str, message: &str| {
            result["status"] = json!("rejected");
            result["http_status"] = json!(status);
            result["code"] = json!(code);
            result["reason"] = json!(code);
            result["message"] = json!(message);
        };

        match (client_event_id.clone(), kind, recorded) {
            (None, _, _) => reject(&mut result, 422, "client_event_id_required",
                "client_event_id wajib untuk tiap event offline."),
            (_, None, _) => reject(&mut result, 422, "kind_invalid",
                "kind harus check_in, check_out, break_start, atau break_end."),
            (_, _, None) => reject(&mut result, 422, "recorded_at_invalid",
                "recorded_at tidak valid (ISO 8601 atau epoch)."),
            (Some(_), Some(kind), Some(recorded)) => {
                result["recorded_at"] = json!(calendar::wib_from_unix(recorded).0);
                if now_unix - recorded > MAX_AGE_SECS {
                    reject(&mut result, 422, "recorded_at_too_old",
                        "Kejadian offline lebih dari 7 hari tidak bisa disinkronkan.");
                } else if recorded - now_unix > MAX_FUTURE_SECS {
                    reject(&mut result, 422, "recorded_at_in_future",
                        "recorded_at berada di masa depan. Periksa jam perangkat.");
                } else {
                    let payload = payload_of(event);
                    let moment = moment_from_unix(recorded);
                    let applied = match kind {
                        "check_in" => do_check_in(&c, &user, &payload, &moment)
                            .map(|attendance| json!({"attendance": attendance})),
                        "check_out" => do_check_out(&c, &user, &payload, &moment),
                        "break_start" => do_break_start(&c, &user, &payload, &moment)
                            .map(|attendance| json!({"attendance": attendance})),
                        _ => do_break_end(&c, &user, &payload, &moment),
                    };
                    match applied {
                        Ok(applied) => {
                            result["status"] = json!("accepted");
                            result["http_status"] = json!(200);
                            result["message"] = json!("Kejadian offline diterima.");
                            result["attendance"] = applied["attendance"].clone();
                            if !applied["overtime_outside_hours"].is_null() {
                                result["overtime_outside_hours"] =
                                    applied["overtime_outside_hours"].clone();
                            }
                            if !applied["break_minutes"].is_null() {
                                result["break_minutes"] = applied["break_minutes"].clone();
                            }
                        }
                        Err(error) => {
                            result["status"] = json!("rejected");
                            result["http_status"] = json!(error.status);
                            result["code"] = error.body["code"].clone();
                            result["reason"] = error.body["reason"].clone();
                            result["message"] = error.body["message"].clone();
                            if !error.body["outside_kind"].is_null() {
                                result["outside_kind"] = error.body["outside_kind"].clone();
                            }
                        }
                    }
                }
            }
        }

        // Simpan hasil (diterima maupun ditolak) untuk idempotensi.
        if let Some(client_event_id) = &client_event_id {
            let attendance_id = result["attendance"]["id"].as_i64();
            let _ = Insert::into("attendance_sync_events")
                .or_ignore()
                .value("user_id", user_id)
                .value("client_event_id", client_event_id.as_str())
                .value("kind", result["kind"].as_str().unwrap_or_default())
                .value("recorded_at", event["recorded_at"].to_string())
                .value("status", result["status"].as_str().unwrap_or("rejected"))
                .value("result", result.to_string())
                .value("attendance_id", attendance_id)
                .expr("created_at", now())
                .expr("updated_at", now())
                .execute(&c);
        }
        results.push(result);
    }

    let accepted = results.iter()
        .filter(|r| matches!(r["status"].as_str(), Some("accepted" | "duplicate")))
        .count();
    resp(200, json!({
        "message": format!("{accepted} dari {} kejadian offline diterima.", results.len()),
        "results": results,
        "accepted": accepted,
    }))
}
