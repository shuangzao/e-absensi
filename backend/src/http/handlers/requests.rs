//! Handler pengajuan izin/cuti dan lembur manual.

use laravel::prelude::*;
use rusqlite::params;
use serde_json::{Value, json};

use super::common::*;
use crate::application::overtime as overtime_app;
use crate::infrastructure::notifications;
use crate::services::{clock, db};

// ---------- Izin / cuti ----------

pub(crate) fn leave_json(c: &rusqlite::Connection, id: i64) -> Value {
    c.query_row(
        "SELECT id,type,start_date,end_date,reason,status,created_at,reviewed_by,reviewed_at,review_note,user_id FROM leave_requests WHERE id=?1",
        params![id],
        |r| Ok(json!({
            "id":r.get::<_,i64>(0)?,"type":r.get::<_,String>(1)?,
            "start_date":r.get::<_,String>(2)?,"end_date":r.get::<_,String>(3)?,
            "reason":r.get::<_,String>(4)?,"status":r.get::<_,String>(5)?,
            "created_at":r.get::<_,Option<String>>(6)?,
            "reviewed_by":r.get::<_,Option<i64>>(7)?,
            "reviewed_at":r.get::<_,Option<String>>(8)?,
            "review_note":r.get::<_,Option<String>>(9)?,
            "user_id":r.get::<_,i64>(10)?
        })),
    ).unwrap_or_else(|_| json!(null))
}

pub async fn create_leave(request: Request) -> Response {
    let Some(user) = auth(&request) else { return unauthorized() };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let body = body_json(&request);
    let kind = body["type"].as_str().unwrap_or_default().trim().to_lowercase();
    let start = body["start_date"].as_str().unwrap_or_default().trim();
    let end = body["end_date"].as_str().unwrap_or(start).trim();
    let reason = body["reason"].as_str().unwrap_or_default().trim();
    if !["izin", "sakit", "cuti"].contains(&kind.as_str()) {
        return resp(422, json!({"message":"Jenis pengajuan harus izin, sakit, atau cuti."}));
    }
    if !clock::valid_date(start) || !clock::valid_date(end) || end < start {
        return resp(422, json!({"message":"Tanggal mulai/selesai tidak valid."}));
    }
    if reason.is_empty() {
        return resp(422, json!({"message":"Alasan wajib diisi."}));
    }
    let c = db::conn();
    let overlap: i64 = c.query_row(
        "SELECT COUNT(*) FROM leave_requests WHERE user_id=?1 AND status!='ditolak'
           AND start_date<=?3 AND end_date>=?2",
        params![user_id, start, end], |r| r.get(0)).unwrap_or(0);
    if overlap > 0 {
        return resp(409, json!({"message":"Sudah ada pengajuan izin/cuti pada tanggal tersebut."}));
    }
    match c.execute(
        "INSERT INTO leave_requests(user_id,type,start_date,end_date,reason,status,created_at,updated_at)
         VALUES(?1,?2,?3,?4,?5,'pending',datetime('now'),datetime('now'))",
        params![user_id, kind, start, end, reason],
    ) {
        Ok(_) => {
            let id = c.last_insert_rowid();
            db::notify(&c, user_id, "Pengajuan terkirim",
                &format!("Pengajuan {kind} {start} s.d. {end} menunggu persetujuan."), "leave");
            notifications::notify_approvers(&c, user_id, "Pengajuan izin menunggu persetujuan",
                &format!("{} mengajukan {kind} {start} s.d. {end}: {reason}",
                    user["name"].as_str().unwrap_or("Karyawan")),
                "leave", false);
            resp(201, json!({"message":"Pengajuan izin/cuti terkirim.","leave":leave_json(&c, id)}))
        }
        Err(_) => resp(500, json!({"message":"Pengajuan gagal disimpan."})),
    }
}

pub async fn list_leave(request: Request) -> Response {
    let Some(user) = auth(&request) else { return unauthorized() };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let c = db::conn();
    let ids: Vec<i64> = c.prepare(
        "SELECT id FROM leave_requests WHERE user_id=?1 ORDER BY id DESC LIMIT 100")
        .and_then(|mut s| s.query_map(params![user_id], |r| r.get(0))
            .map(|rows| rows.filter_map(|r| r.ok()).collect()))
        .unwrap_or_default();
    let items: Vec<Value> = ids.iter().map(|id| leave_json(&c, *id)).collect();
    resp(200, json!({"leave_requests": items.clone(), "leaves": items}))
}

// ---------- Lembur ----------

pub(crate) fn overtime_json(c: &rusqlite::Connection, id: i64) -> Value {
    c.query_row(
        "SELECT id,date,start_time,end_time,hours,reason,status,amount,created_at,reviewed_by,reviewed_at,review_note,user_id,
                source,attendance_id,minutes,evidence_selfie_path,evidence_selfie_hash,evidence_lat,evidence_lng,
                base_salary_snapshot,rate_divisor,first_multiplier,next_multiplier,hourly_rate,
                first_hours,next_hours,first_amount,next_amount
         FROM overtimes WHERE id=?1",
        params![id],
        |r| {
            let amount = r.get::<_, i64>(7)?;
            let first_amount = r.get::<_, i64>(27)?;
            let next_amount = r.get::<_, i64>(28)?;
            Ok(json!({
                "id":r.get::<_,i64>(0)?,"date":r.get::<_,String>(1)?,
                "start_time":r.get::<_,String>(2)?,"end_time":r.get::<_,String>(3)?,
                "hours":r.get::<_,f64>(4)?,"reason":r.get::<_,String>(5)?,
                "status":r.get::<_,String>(6)?,"amount":amount,
                "created_at":r.get::<_,Option<String>>(8)?,
                "reviewed_by":r.get::<_,Option<i64>>(9)?,
                "reviewed_at":r.get::<_,Option<String>>(10)?,
                "review_note":r.get::<_,Option<String>>(11)?,
                "user_id":r.get::<_,i64>(12)?,
                "source":r.get::<_,String>(13)?,
                "attendance_id":r.get::<_,Option<i64>>(14)?,
                "minutes":r.get::<_,i64>(15)?,
                "evidence":{
                    "selfie_path":r.get::<_,Option<String>>(16)?,
                    "selfie_hash":r.get::<_,Option<String>>(17)?,
                    "latitude":r.get::<_,Option<f64>>(18)?,
                    "longitude":r.get::<_,Option<f64>>(19)?,
                    "lat":r.get::<_,Option<f64>>(18)?,
                    "lng":r.get::<_,Option<f64>>(19)?
                },
                "evidence_selfie_path":r.get::<_,Option<String>>(16)?,
                "evidence_selfie_hash":r.get::<_,Option<String>>(17)?,
                "evidence_lat":r.get::<_,Option<f64>>(18)?,
                "evidence_lng":r.get::<_,Option<f64>>(19)?,
                "breakdown":{
                    "base_salary":r.get::<_,i64>(20)?,
                    "divisor":r.get::<_,f64>(21)?,
                    "first_multiplier":r.get::<_,f64>(22)?,
                    "next_multiplier":r.get::<_,f64>(23)?,
                    "hourly_rate":r.get::<_,f64>(24)?,
                    "first_hours":r.get::<_,f64>(25)?,
                    "next_hours":r.get::<_,f64>(26)?,
                    "first_amount":first_amount,
                    "next_amount":next_amount,
                    "amount":amount,
                    "legacy": first_amount + next_amount == 0 && amount > 0
                }
            }))
        },
    ).unwrap_or_else(|_| json!(null))
}

pub async fn create_overtime(request: Request) -> Response {
    let Some(user) = auth(&request) else { return unauthorized() };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let body = body_json(&request);
    let date = body["date"].as_str().unwrap_or_default().trim().to_string();
    let start = body["start_time"].as_str().unwrap_or_default().trim().to_string();
    let end = body["end_time"].as_str().unwrap_or_default().trim().to_string();
    let reason = body["reason"].as_str().unwrap_or_default().trim().to_string();
    if !clock::valid_date(&date) {
        return resp(422, json!({"message":"Tanggal lembur tidak valid."}));
    }
    let (Some(start_min), Some(end_min)) = (clock::parse_hhmm(&start), clock::parse_hhmm(&end)) else {
        return resp(422, json!({"message":"Jam mulai/selesai lembur tidak valid (format HH:MM)."}));
    };
    let mut minutes = end_min - start_min;
    if minutes <= 0 {
        minutes += 24 * 60;
    }
    if minutes > 12 * 60 {
        return resp(422, json!({"message":"Durasi lembur maksimal 12 jam."}));
    }
    if reason.is_empty() {
        return resp(422, json!({"message":"Alasan lembur wajib diisi."}));
    }
    let c = db::conn();
    match overtime_app::insert_overtime(&c, &overtime_app::NewOvertime {
        user_id,
        date: &date,
        start_time: &start,
        end_time: &end,
        minutes,
        reason: &reason,
        source: "manual",
        attendance_id: None,
        evidence_selfie_path: None,
        evidence_selfie_hash: None,
        evidence_lat: None,
        evidence_lng: None,
    }) {
        Some(id) => {
            let hours = (minutes as f64 / 60.0 * 100.0).round() / 100.0;
            db::notify(&c, user_id, "Pengajuan lembur terkirim",
                &format!("Lembur {date} {start}-{end} ({hours} jam) menunggu persetujuan."), "overtime");
            notifications::notify_approvers(&c, user_id, "Lembur menunggu persetujuan",
                &format!("{} mengajukan lembur {date} {start}-{end} ({hours} jam): {reason}",
                    user["name"].as_str().unwrap_or("Karyawan")),
                "overtime", false);
            resp(201, json!({"message":"Pengajuan lembur terkirim.","overtime":overtime_json(&c, id)}))
        }
        None => resp(500, json!({"message":"Pengajuan lembur gagal disimpan."})),
    }
}

pub async fn list_overtime(request: Request) -> Response {
    let Some(user) = auth(&request) else { return unauthorized() };
    let user_id = user["id"].as_i64().unwrap_or_default();
    let c = db::conn();
    let ids: Vec<i64> = c.prepare(
        "SELECT id FROM overtimes WHERE user_id=?1 ORDER BY id DESC LIMIT 100")
        .and_then(|mut s| s.query_map(params![user_id], |r| r.get(0))
            .map(|rows| rows.filter_map(|r| r.ok()).collect()))
        .unwrap_or_default();
    let items: Vec<Value> = ids.iter().map(|id| overtime_json(&c, *id)).collect();
    resp(200, json!({"overtimes": items}))
}

