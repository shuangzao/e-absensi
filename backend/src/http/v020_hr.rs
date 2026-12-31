//! Handler v0.2.0 bagian HR: reimbursement, aset + peminjaman,
//! survei, slip gaji (PIN + wajah + PDF), dan absen lembur
//! terpisah (start/finish selfie + lokasi + approval atasan).

use laravel::prelude::*;
use serde_json::{json, Value};

use super::v020_common::*;
use crate::domain::hr::{decision_label, payslip_totals};
use crate::http::handlers::{
    attachment_from_body, body_json, check_device, err_code, query_param, require_selfie,
    user_json, verify_face, verify_face_strict, with_hsts,
};
use crate::infrastructure::notifications as notify_infra;
use crate::repositories::{face as face_repo, v020 as repo};
use crate::services::{auth as authsvc, clock, db, files, geo, pdf, security};

// ---------- Reimbursement ----------

pub async fn reimbursements_create(request: Request) -> Response {
    let user = match require_auth(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let body = body_json(&request);
    let title = str_field(&body, "title");
    let amount = body["amount"].as_i64().unwrap_or(0);
    let expense_date = match str_field(&body, "expense_date") {
        "" => str_field(&body, "date"),
        other => other,
    };
    if title.is_empty() || title.chars().count() > 200 {
        return validation("Judul reimbursement wajib diisi (maks 200 karakter).");
    }
    if opt_str_field(&body, "category").is_some_and(|v| v.chars().count() > 64)
        || str_field(&body, "description").chars().count() > 2000
    {
        return validation("Kategori/keterangan reimbursement terlalu panjang.");
    }
    if amount <= 0 || amount > 1_000_000_000 {
        return validation("Nominal reimbursement harus lebih dari 0.");
    }
    if !clock::valid_date(expense_date) {
        return validation("Tanggal pengeluaran tidak valid.");
    }
    // Bukti struk/nota didukung dan ditandai has_evidence, tetapi
    // tidak wajib: form Android v0.2.0 belum punya pemilih berkas,
    // atasan menilai dari keterangan + flag bukti saat persetujuan.
    let attachment = match attachment_from_body(&body, uid(&user)) {
        Ok(v) => v,
        Err(r) => return r,
    };
    match repo::insert_reimbursement(&repo::NewReimbursement {
        user_id: uid(&user),
        title,
        category: opt_str_field(&body, "category").unwrap_or("umum"),
        amount,
        expense_date,
        description: str_field(&body, "description"),
        attachment_name: attachment.as_ref().map(|a| a.name.as_str()),
        attachment_path: attachment.as_ref().map(|a| a.path.as_str()),
        attachment_mime: attachment.as_ref().map(|a| a.mime.as_str()),
    })
    .await
    {
        Some(id) => {
            notify_infra::notify_approvers(
                uid(&user),
                "Reimbursement menunggu persetujuan",
                &format!(
                    "{} mengajukan reimbursement {title} Rp{amount}.",
                    user["name"].as_str().unwrap_or("Karyawan")
                ),
                "approval",
                false,
            )
            .await;
            secure_resp(
                &request,
                201,
                json!({
                    "message": "Reimbursement terkirim dan menunggu persetujuan.",
                    "reimbursement": repo::reimbursement_json(id).await,
                }),
            )
        }
        None => {
            if let Some(a) = &attachment {
                files::delete_upload("attachments", &a.path);
            }
            err_code(500, "server_error", "Reimbursement gagal disimpan.")
        }
    }
}

pub async fn reimbursements_list(request: Request) -> Response {
    let user = match require_auth(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    secure_resp(
        &request,
        200,
        json!({
            "reimbursements": repo::reimbursements_mine(uid(&user)).await,
        }),
    )
}

pub async fn reimbursements_approvals(request: Request) -> Response {
    let user = match require_approver(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let items =
        repo::reimbursements_for_approver(uid(&user), role_of(&user).can_approve_any()).await;
    secure_resp(
        &request,
        200,
        json!({
            "approvals": items.clone(),
            "reimbursements": items,
        }),
    )
}

async fn reimbursement_decide(request: &Request, approve: bool) -> Response {
    let user = match require_approver(request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let Some(id) = path_id(request, 2) else {
        return not_found("Reimbursement tidak ditemukan.");
    };
    let item = repo::reimbursement_json(id).await;
    if item.is_null() {
        return not_found("Reimbursement tidak ditemukan.");
    }
    let owner_id = item["user_id"].as_i64().unwrap_or_default();
    if !can_decide_for(&user, owner_id).await {
        return forbidden(
            "Kamu hanya boleh memutuskan reimbursement bawahan langsung/anggota divisimu.",
        );
    }
    let body = body_json(request);
    let note = str_field(&body, "note");
    if note.chars().count() > 1000 {
        return validation("Catatan keputusan maksimal 1000 karakter.");
    }
    let status = if approve { "disetujui" } else { "ditolak" };
    if repo::decide_reimbursement(id, status, uid(&user), note).await == 0 {
        return err_code(
            409,
            "already_reviewed",
            "Reimbursement ini sudah diputuskan sebelumnya.",
        );
    }
    audit(
        &user,
        "approval.reimbursement",
        "reimbursement",
        Some(id),
        status,
        note,
        json!({
            "owner_id": owner_id, "amount": item["amount"],
        }),
    )
    .await;
    let label = decision_label(
        status,
        user["name"].as_str().unwrap_or_default(),
        user["position"].as_str().unwrap_or_default(),
    );
    db::notify(
        owner_id,
        &format!("Reimbursement {status}"),
        &format!("{label}. {}", item["title"].as_str().unwrap_or_default()),
        "approval",
    )
    .await;
    secure_resp(
        request,
        200,
        json!({
            "message": format!("Reimbursement {status}. {label}."),
            "reimbursement": repo::reimbursement_json(id).await,
        }),
    )
}

pub async fn reimbursements_approve(request: Request) -> Response {
    reimbursement_decide(&request, true).await
}

pub async fn reimbursements_reject(request: Request) -> Response {
    reimbursement_decide(&request, false).await
}

/// POST /api/reimbursements/{id}/pay — owner/HR menandai dibayar
/// setelah disetujui.
pub async fn reimbursements_pay(request: Request) -> Response {
    let user = match require_admin_like(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let Some(id) = path_id(&request, 2) else {
        return not_found("Reimbursement tidak ditemukan.");
    };
    let item = repo::reimbursement_json(id).await;
    if item.is_null() {
        return not_found("Reimbursement tidak ditemukan.");
    }
    let body = body_json(&request);
    let note = str_field(&body, "note");
    if note.chars().count() > 1000 {
        return validation("Catatan pembayaran maksimal 1000 karakter.");
    }
    if repo::pay_reimbursement(id, uid(&user), note).await == 0 {
        return conflict("Reimbursement belum disetujui atau sudah dibayar.");
    }
    audit(
        &user,
        "reimbursement.pay",
        "reimbursement",
        Some(id),
        "paid",
        note,
        json!({
            "owner_id": item["user_id"], "amount": item["amount"],
        }),
    )
    .await;
    let label = decision_label(
        "paid",
        user["name"].as_str().unwrap_or_default(),
        user["position"].as_str().unwrap_or_default(),
    );
    db::notify(
        item["user_id"].as_i64().unwrap_or_default(),
        "Reimbursement dibayar",
        &format!("{label}. {}", item["title"].as_str().unwrap_or_default()),
        "approval",
    )
    .await;
    secure_resp(
        &request,
        200,
        json!({
            "message": format!("Reimbursement ditandai dibayar. {label}."),
            "reimbursement": repo::reimbursement_json(id).await,
        }),
    )
}

// ---------- Aset & peminjaman ----------

pub async fn assets_list(request: Request) -> Response {
    if let Err(r) = require_auth(&request).await {
        return r;
    }
    secure_resp(&request, 200, json!({"assets": repo::assets_list().await}))
}

pub async fn assets_create(request: Request) -> Response {
    let user = match require_admin_like(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let body = body_json(&request);
    // Form generik Android mengirim title tanpa code: kode dibuat
    // server agar aset tetap punya kode unik.
    let name = match str_field(&body, "name") {
        "" => str_field(&body, "title"),
        other => other,
    };
    if name.is_empty() || name.chars().count() > 200 {
        return validation("Nama aset wajib diisi (maks 200 karakter).");
    }
    let condition = opt_str_field(&body, "condition").unwrap_or("baik");
    if !["baik", "rusak_ringan", "rusak_berat", "hilang"].contains(&condition) {
        return validation("Kondisi aset tidak dikenal.");
    }
    if opt_str_field(&body, "category").is_some_and(|v| v.chars().count() > 100)
        || str_field(&body, "serial_number").chars().count() > 128
        || str_field(&body, "notes").chars().count() > 1000
        || str_field(&body, "description").chars().count() > 1000
        || str_field(&body, "code").chars().count() > 64
    {
        return validation("Data aset terlalu panjang.");
    }
    let generated_code;
    let code = match str_field(&body, "code") {
        "" => {
            // Sufiks acak: kode otomatis tidak tabrakan walau user
            // yang sama membuat dua aset dalam detik yang sama.
            generated_code = format!(
                "AST-{}-{}-{}",
                clock::now_wib().2.replace(':', ""),
                uid(&user),
                &authsvc::random_token()[..8]
            );
            generated_code.as_str()
        }
        other => other,
    };
    match repo::insert_asset(&repo::NewAsset {
        code,
        name,
        category: opt_str_field(&body, "category").unwrap_or("umum"),
        serial_number: str_field(&body, "serial_number"),
        condition,
        notes: match str_field(&body, "notes") {
            "" => str_field(&body, "description"),
            other => other,
        },
        created_by: uid(&user),
    })
    .await
    {
        Some(id) => {
            audit(
                &user,
                "asset.create",
                "asset",
                Some(id),
                "",
                "",
                json!({"code": code}),
            )
            .await;
            secure_resp(
                &request,
                201,
                json!({
                    "message": "Aset ditambahkan.",
                    "asset": repo::asset_json(id).await,
                }),
            )
        }
        None => conflict("Kode aset sudah dipakai."),
    }
}

/// POST /api/assets/{id}/borrow {user_id|employee_id|borrower_id?,
/// due_at?, notes?} Karyawan meminjam untuk diri sendiri;
/// owner/HR boleh meminjamkan ke karyawan lain (peminjam eksplisit
/// dari panel dihormati, tidak jatuh ke admin sendiri). Manager
/// hanya bawahan langsungnya.
pub async fn assets_borrow(request: Request) -> Response {
    let user = match require_auth(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let Some(asset_id) = path_id(&request, 2) else {
        return not_found("Aset tidak ditemukan.");
    };
    let asset = repo::asset_json(asset_id).await;
    if asset.is_null() {
        return not_found("Aset tidak ditemukan.");
    }
    let body = body_json(&request);
    let borrower_id = body["user_id"]
        .as_i64()
        .or_else(|| body["employee_id"].as_i64())
        .or_else(|| body["borrower_id"].as_i64())
        .unwrap_or_else(|| uid(&user));
    if borrower_id != uid(&user) {
        let allowed = role_of(&user).is_admin_like()
            || (role_of(&user).can_approve() && can_decide_for(&user, borrower_id).await);
        if !allowed {
            return forbidden(
                "Hanya owner/HR (atau atasan langsung peminjam) yang boleh meminjamkan aset ke karyawan lain.",
            );
        }
    }
    if user_json(borrower_id).await.is_null() {
        return validation("Karyawan peminjam tidak ditemukan.");
    }
    let due_at = opt_str_field(&body, "due_at");
    if let Some(due_at) = due_at {
        if !clock::valid_date(due_at) {
            return validation("Tanggal pengembalian aset tidak valid (YYYY-MM-DD).");
        }
    }
    if str_field(&body, "notes").chars().count() > 1000 {
        return validation("Catatan peminjaman maksimal 1000 karakter.");
    }
    let (today, _, _) = clock::now_wib();
    match repo::borrow_asset_atomic(
        asset_id,
        borrower_id,
        due_at,
        asset["condition"].as_str().unwrap_or("baik"),
        str_field(&body, "notes"),
        uid(&user),
    )
    .await
    {
        repo::AssetBorrow::Created(loan_id) => {
            audit(
                &user,
                "asset.borrow",
                "asset_loan",
                Some(loan_id),
                "",
                "",
                json!({
                    "asset_id": asset_id, "borrower_id": borrower_id, "due_at": due_at,
                }),
            )
            .await;
            if borrower_id != uid(&user) {
                db::notify(
                    borrower_id,
                    "Aset dipinjamkan untukmu",
                    &format!(
                        "Aset {} dipinjamkan atas namamu.",
                        asset["name"].as_str().unwrap_or_default()
                    ),
                    "system",
                )
                .await;
            }
            secure_resp(
                &request,
                201,
                json!({
                    "message": "Aset dipinjam.",
                    "loan": repo::asset_loan_json(loan_id, &today).await,
                    "asset": repo::asset_json(asset_id).await,
                }),
            )
        }
        repo::AssetBorrow::Unavailable => conflict("Aset sedang dipinjam/tidak tersedia."),
        repo::AssetBorrow::Failed => {
            err_code(500, "server_error", "Peminjaman aset gagal disimpan.")
        }
    }
}

pub async fn asset_loans_list(request: Request) -> Response {
    let user = match require_auth(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let (today, _, _) = clock::now_wib();
    let scope = if role_of(&user).is_admin_like() {
        None
    } else {
        Some(uid(&user))
    };
    secure_resp(
        &request,
        200,
        json!({
            "loans": repo::asset_loans_for(scope, &today).await,
        }),
    )
}

/// POST /api/asset-loans/{id}/return {condition_in?}
pub async fn asset_loans_return(request: Request) -> Response {
    let user = match require_auth(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let Some(loan_id) = path_id(&request, 2) else {
        return not_found("Peminjaman tidak ditemukan.");
    };
    let (today, _, _) = clock::now_wib();
    let loan = repo::asset_loan_json(loan_id, &today).await;
    if loan.is_null() {
        return not_found("Peminjaman tidak ditemukan.");
    }
    if loan["user_id"].as_i64() != Some(uid(&user)) && !role_of(&user).is_admin_like() {
        return forbidden("Hanya peminjam atau owner/HR yang boleh mengembalikan aset ini.");
    }
    let body = body_json(&request);
    let condition_in = opt_str_field(&body, "condition_in").unwrap_or("baik");
    if !["baik", "rusak_ringan", "rusak_berat", "hilang"].contains(&condition_in) {
        return validation("Kondisi aset saat kembali tidak dikenal.");
    }
    if repo::return_asset_loan_atomic(loan_id, condition_in).await == 0 {
        return conflict("Aset ini sudah dikembalikan sebelumnya.");
    }
    let asset_id = loan["asset_id"].as_i64().unwrap_or_default();
    audit(
        &user,
        "asset.return",
        "asset_loan",
        Some(loan_id),
        "",
        "",
        json!({
            "asset_id": asset_id, "condition_in": condition_in,
        }),
    )
    .await;
    secure_resp(
        &request,
        200,
        json!({
            "message": "Aset dikembalikan.",
            "loan": repo::asset_loan_json(loan_id, &today).await,
            "asset": repo::asset_json(asset_id).await,
        }),
    )
}

// ---------- Survei ----------

pub async fn surveys_list(request: Request) -> Response {
    let user = match require_auth(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    secure_resp(
        &request,
        200,
        json!({
            "surveys": repo::surveys_list(role_of(&user).is_admin_like()).await,
        }),
    )
}

pub async fn surveys_create(request: Request) -> Response {
    let user = match require_admin_like(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let body = body_json(&request);
    let title = str_field(&body, "title");
    if title.is_empty() || title.chars().count() > 200 {
        return validation("Judul survei wajib diisi (maks 200 karakter).");
    }
    if str_field(&body, "description").chars().count() > 5000 {
        return validation("Deskripsi survei maksimal 5000 karakter.");
    }
    let starts_at = opt_str_field(&body, "starts_at");
    let ends_at = opt_str_field(&body, "ends_at");
    if starts_at.is_some_and(|v| !clock::valid_date(v))
        || ends_at.is_some_and(|v| !clock::valid_date(v))
        || matches!((starts_at, ends_at), (Some(a), Some(b)) if b < a)
    {
        return validation("Rentang tanggal survei tidak valid.");
    }
    // Form generik Android hanya judul+keterangan: jadikan satu
    // pertanyaan teks terbuka agar survei langsung bisa diisi.
    let questions = if body["questions"].is_array() {
        body["questions"].clone()
    } else if let Some(text) = body["questions"].as_str().filter(|v| !v.trim().is_empty()) {
        // Panel admin mengirim satu pertanyaan per baris.
        json!(text
            .lines()
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(|line| json!({"text": line, "type": "text"}))
            .collect::<Vec<_>>())
    } else {
        let prompt = match str_field(&body, "description") {
            "" => "Pendapat kamu?",
            other => other,
        };
        json!([{"text": prompt, "type": "text"}])
    };
    let Some(items) = questions
        .as_array()
        .filter(|v| !v.is_empty() && v.len() <= 50)
    else {
        return validation("Survei wajib punya 1-50 pertanyaan (questions).");
    };
    for item in items {
        let text = item["text"].as_str().or_else(|| item["question"].as_str());
        if text.is_none_or(|v| v.trim().is_empty() || v.chars().count() > 500) {
            return validation("Setiap pertanyaan survei wajib punya teks.");
        }
        let kind = item["type"].as_str().unwrap_or("text");
        if ![
            "text",
            "choice",
            "multiple_choice",
            "scale",
            "rating",
            "yes_no",
        ]
        .contains(&kind)
        {
            return validation(
                "Tipe pertanyaan harus text, choice, multiple_choice, scale, rating, atau yes_no.",
            );
        }
    }
    let status = opt_str_field(&body, "status").unwrap_or("active");
    if !["draft", "active", "closed"].contains(&status) {
        return validation("Status survei harus draft, active, atau closed.");
    }
    match repo::insert_survey(&repo::NewSurvey {
        title,
        description: str_field(&body, "description"),
        questions_json: questions.to_string(),
        anonymous: body["anonymous"].as_bool().unwrap_or(false),
        status,
        starts_at,
        ends_at,
        created_by: uid(&user),
    })
    .await
    {
        Some(id) => {
            audit(
                &user,
                "survey.create",
                "survey",
                Some(id),
                "",
                "",
                json!({
                    "title": title, "anonymous": body["anonymous"],
                }),
            )
            .await;
            secure_resp(
                &request,
                201,
                json!({
                    "message": "Survei dibuat.",
                    "survey": repo::survey_json(id).await,
                }),
            )
        }
        None => err_code(500, "server_error", "Survei gagal disimpan."),
    }
}

/// POST /api/surveys/{id}/status {status}
pub async fn surveys_status(request: Request) -> Response {
    let user = match require_admin_like(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let Some(id) = path_id(&request, 2) else {
        return not_found("Survei tidak ditemukan.");
    };
    let body = body_json(&request);
    let status = str_field(&body, "status");
    if !["draft", "active", "closed"].contains(&status) {
        return validation("Status survei harus draft, active, atau closed.");
    }
    if repo::update_survey_status(id, status).await == 0 {
        return not_found("Survei tidak ditemukan.");
    }
    audit(
        &user,
        "survey.status",
        "survey",
        Some(id),
        status,
        "",
        json!({}),
    )
    .await;
    secure_resp(
        &request,
        200,
        json!({
            "message": "Status survei diperbarui.",
            "survey": repo::survey_json(id).await,
        }),
    )
}

/// POST /api/surveys/{id}/respond {answers: {...}}
/// Survei anonim: user_id TIDAK disimpan sama sekali.
pub async fn surveys_respond(request: Request) -> Response {
    let user = match require_auth(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let body = body_json(&request);
    let Some(id) = path_id(&request, 2).or_else(|| body["survey_id"].as_i64()) else {
        return not_found("Survei tidak ditemukan.");
    };
    let survey = repo::survey_json(id).await;
    if survey.is_null() {
        return not_found("Survei tidak ditemukan.");
    }
    if survey["status"].as_str() != Some("active") {
        return conflict("Survei ini tidak sedang aktif.");
    }
    let (today, _, _) = clock::now_wib();
    if survey["starts_at"]
        .as_str()
        .is_some_and(|v| v > today.as_str())
    {
        return conflict("Survei ini belum dimulai.");
    }
    if survey["ends_at"]
        .as_str()
        .is_some_and(|v| v < today.as_str())
    {
        return conflict("Survei ini sudah berakhir.");
    }
    let answers = if body["answers"].is_object() {
        body["answers"].clone()
    } else if !str_field(&body, "answer").is_empty() {
        json!({"answer": str_field(&body, "answer")})
    } else {
        Value::Null
    };
    if !answers.is_object() || answers.as_object().is_some_and(|v| v.is_empty()) {
        return validation("Jawaban survei wajib dikirim (answers).");
    }
    // Batas jawaban: maks 100 kunci, teks maks 2000 karakter,
    // total payload maks 64 KiB; kunci tidak dikenal ditolak bila
    // survei punya daftar pertanyaan terstruktur.
    let answers_text = answers.to_string();
    if answers_text.len() > 65_536 {
        return validation("Jawaban survei terlalu besar.");
    }
    if let Some(map) = answers.as_object() {
        if map.len() > 100 {
            return validation("Jawaban survei terlalu banyak.");
        }
        for (key, value) in map {
            if key.chars().count() > 128 {
                return validation("Kunci jawaban survei tidak valid.");
            }
            match value {
                Value::String(text) if text.chars().count() > 2000 => {
                    return validation("Jawaban teks maksimal 2000 karakter.");
                }
                Value::Array(items) if items.len() > 50 => {
                    return validation("Pilihan jawaban terlalu banyak.");
                }
                Value::Object(_) => {
                    return validation("Format jawaban survei tidak valid.");
                }
                _ => {}
            }
        }
    }
    let anonymous = survey["anonymous"].as_bool().unwrap_or(false);
    // Dedup termasuk anonim: hash (survey,user) dicek + indeks
    // unik menegakkannya saat balapan; identitas tidak disimpan.
    if repo::survey_has_responded(id, uid(&user)).await {
        return conflict("Kamu sudah mengisi survei ini.");
    }
    let stored_user = if anonymous { None } else { Some(uid(&user)) };
    match repo::insert_survey_response(id, stored_user, answers_text, anonymous, uid(&user)).await {
        Some(response_id) => secure_resp(
            &request,
            201,
            json!({
                "message": if anonymous {
                    "Terima kasih, jawaban anonim kamu tersimpan tanpa identitas."
                } else {
                    "Terima kasih, jawaban kamu tersimpan."
                },
                "response_id": response_id,
                "anonymous": anonymous,
            }),
        ),
        None => conflict("Kamu sudah mengisi survei ini."),
    }
}

/// GET /api/surveys/{id}/responses — owner/HR saja.
pub async fn surveys_responses(request: Request) -> Response {
    if let Err(r) = require_admin_like(&request).await {
        return r;
    }
    let Some(id) = path_id(&request, 2) else {
        return not_found("Survei tidak ditemukan.");
    };
    let survey = repo::survey_json(id).await;
    if survey.is_null() {
        return not_found("Survei tidak ditemukan.");
    }
    secure_resp(
        &request,
        200,
        json!({
            "survey": survey,
            "responses": repo::survey_responses(id).await,
        }),
    )
}

// ---------- Slip gaji ----------

/// Daftar slip sendiri: metadata saja. Nominal/komponen hanya
/// keluar lewat unlock PIN + wajah.
pub async fn payslips_list(request: Request) -> Response {
    let user = match require_auth(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let items: Vec<Value> = repo::payslips_mine(uid(&user))
        .await
        .into_iter()
        .map(|item| {
            json!({
                "id": item["id"],
                "period": item["period"],
                "status": item["status"],
                "pay_date": item["pay_date"],
                "published_at": item["published_at"],
                "locked": true,
            })
        })
        .collect();
    secure_resp(&request, 200, json!({"payslips": items}))
}

/// Gerbang sensitif slip gaji: PIN benar (KDF kuat, lockout
/// percobaan) + template wajah yang cocok dengan template
/// terdaftar di SERVER + liveness kedip. Flag klien
/// `face_verified=true` tanpa template DITOLAK (audit v0.2.0),
/// dan saklar darurat FACE_REQUIRED absensi tidak berlaku di sini.
async fn payslip_gate(
    request: &Request,
    user: &Value,
    body: &Value,
) -> Result<&'static str, Response> {
    let pin = body["pin"]
        .as_str()
        .or_else(|| body["face_pin"].as_str())
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .ok_or_else(|| {
            err_code(
                422,
                "pin_required",
                "PIN wajah wajib untuk membuka slip gaji.",
            )
        })?;
    if pin.len() != 6 || !pin.bytes().all(|b| b.is_ascii_digit()) {
        return Err(err_code(
            422,
            "pin_invalid_format",
            "PIN wajah harus 6 digit angka.",
        ));
    }
    let key = security::attempt_key(request, "payslip-pin", &uid(user).to_string());
    security::check_not_locked(&key).await?;
    match face_repo::existing_pin_hash(uid(user)).await {
        Some(Some(hash)) => {
            if !authsvc::verify_password(pin, &hash) {
                if let Some(locked) = security::record_failure(
                    &key,
                    security::PIN_MAX_FAILURES,
                    security::WINDOW_SECONDS,
                    security::LOCK_SECONDS,
                )
                .await
                {
                    return Err(locked);
                }
                return Err(err_code(
                    403,
                    "pin_invalid",
                    "PIN wajah salah. Slip gaji tidak dibuka.",
                ));
            }
            // Upgrade hash PIN lama ke KDF kuat secara transparan.
            if authsvc::needs_rehash(&hash) {
                face_repo::set_pin_hash(uid(user), &authsvc::hash_password(pin)).await;
            }
        }
        _ => {
            return Err(err_code(
                422,
                "pin_not_set",
                "PIN wajah belum dibuat. Daftarkan wajah + PIN dulu.",
            ));
        }
    }
    if !(body["face_template"].is_array() || body["template"].is_array()) {
        return Err(err_code(
            422,
            "face_template_required",
            "Verifikasi wajah wajib: kirim template wajah + liveness kedip. \
             Flag face_verified saja tidak diterima.",
        ));
    }
    if let Err(error) = verify_face_strict(uid(user), body).await {
        // Kegagalan wajah berulang ikut dihitung lockout yang sama
        // agar tebakan template tidak bebas tanpa batas.
        if let Some(locked) = security::record_failure(
            &key,
            security::PIN_MAX_FAILURES,
            security::WINDOW_SECONDS,
            security::LOCK_SECONDS,
        )
        .await
        {
            return Err(locked);
        }
        return Err(error.into_response());
    }
    security::clear(&key).await;
    Ok("server_template")
}

async fn payslip_for_owner(request: &Request, user: &Value) -> Result<Value, Response> {
    let Some(id) = path_id(request, 2) else {
        return Err(not_found("Slip gaji tidak ditemukan."));
    };
    let payslip = repo::payslip_json(id).await;
    if payslip.is_null()
        || payslip["user_id"].as_i64() != Some(uid(user))
        || !["published", "paid"].contains(&payslip["status"].as_str().unwrap_or_default())
    {
        return Err(not_found("Slip gaji tidak ditemukan."));
    }
    Ok(payslip)
}

/// Hash sesi pemilik saat ini (Bearer; cookie admin tidak dipakai
/// untuk slip pribadi) untuk mengikat unlock_token.
fn session_hash(request: &Request) -> String {
    authsvc::sha256_hex(request.bearer_token().unwrap_or_default())
}

/// POST /api/payslips/{id}/unlock {pin, face_template, liveness:"blink"}
pub async fn payslips_unlock(request: Request) -> Response {
    let user = match require_auth(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let payslip = match payslip_for_owner(&request, &user).await {
        Ok(v) => v,
        Err(r) => return r,
    };
    let body = body_json(&request);
    let method = match payslip_gate(&request, &user, &body).await {
        Ok(v) => v,
        Err(r) => return r,
    };
    audit(
        &user,
        "payslip.unlock",
        "payslip",
        payslip["id"].as_i64(),
        "",
        "",
        json!({"period": payslip["period"], "face_method": method}),
    )
    .await;
    // Token PDF sekali pakai, 5 menit, terikat user+slip+sesi;
    // hanya hash-nya yang disimpan di database.
    let unlock_token = crate::repositories::security::issue_payslip_unlock(
        uid(&user),
        payslip["id"].as_i64().unwrap_or_default(),
        &session_hash(&request),
        300,
    )
    .await;
    secure_resp(
        &request,
        200,
        json!({
            "message": "Slip gaji dibuka.",
            "payslip": payslip,
            "face_method": method,
            "unlock_token": unlock_token,
            "unlock_token_expires_in_seconds": 300,
            "pdf_url": format!(
                "/api/payslips/{}/pdf",
                payslip["id"].as_i64().unwrap_or_default()
            ),
        }),
    )
}

fn rupiah(amount: i64) -> String {
    let digits = amount.abs().to_string();
    let mut grouped = String::new();
    for (index, ch) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index) % 3 == 0 {
            grouped.push('.');
        }
        grouped.push(ch);
    }
    format!("{}Rp{}", if amount < 0 { "-" } else { "" }, grouped)
}

/// POST /api/payslips/{id}/download {pin, face_template, liveness}
/// PDF dibuat server saat itu juga sesudah gerbang penuh.
/// PDF TIDAK terenkripsi/berpassword; perlindungan = gerbang
/// PIN+wajah server-side + audit log.
pub async fn payslips_download(request: Request) -> Response {
    let user = match require_auth(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let payslip = match payslip_for_owner(&request, &user).await {
        Ok(v) => v,
        Err(r) => return r,
    };
    let body = body_json(&request);
    let method = match payslip_gate(&request, &user, &body).await {
        Ok(v) => v,
        Err(r) => return r,
    };
    payslip_pdf_response(&request, &user, &payslip, method).await
}

/// GET /api/payslips/{id}/pdf?unlock_token=...
/// Token sekali pakai dari unlock; pemakaian kedua ditolak.
pub async fn payslips_pdf(request: Request) -> Response {
    let user = match require_auth(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let payslip = match payslip_for_owner(&request, &user).await {
        Ok(v) => v,
        Err(r) => return r,
    };
    let token = query_param(&request, "unlock_token").unwrap_or_default();
    let consumed = crate::repositories::security::consume_payslip_unlock(
        uid(&user),
        payslip["id"].as_i64().unwrap_or_default(),
        &session_hash(&request),
        &token,
    )
    .await;
    if !consumed {
        return err_code(
            403,
            "payslip_locked",
            "Slip gaji terkunci. Buka dulu dengan PIN dan verifikasi wajah.",
        );
    }
    payslip_pdf_response(&request, &user, &payslip, "unlock_token_once").await
}

async fn payslip_pdf_response(
    request: &Request,
    user: &Value,
    payslip: &Value,
    method: &str,
) -> Response {
    audit(
        user,
        "payslip.download",
        "payslip",
        payslip["id"].as_i64(),
        "",
        "",
        json!({"period": payslip["period"], "face_method": method, "pdf_encrypted": false}),
    )
    .await;
    let mut lines = vec![
        format!(
            "Nama: {}",
            payslip["employee_name"].as_str().unwrap_or_default()
        ),
        format!(
            "Nomor pegawai: {}",
            payslip["employee_number"].as_str().unwrap_or("-")
        ),
        format!(
            "Jabatan: {}",
            payslip["position"].as_str().unwrap_or_default()
        ),
        format!(
            "Periode: {}",
            payslip["period"].as_str().unwrap_or_default()
        ),
        format!(
            "Tanggal bayar: {}",
            payslip["pay_date"].as_str().unwrap_or("-")
        ),
        String::new(),
        "Komponen:".to_string(),
    ];
    if let Some(components) = payslip["components"].as_array() {
        for component in components {
            let sign = if component["type"].as_str() == Some("deduction") {
                "-"
            } else {
                "+"
            };
            lines.push(format!(
                "{} {}: {}",
                sign,
                component["name"].as_str().unwrap_or("Komponen"),
                rupiah(component["amount"].as_i64().unwrap_or(0))
            ));
        }
    }
    lines.push(String::new());
    lines.push(format!(
        "Total penghasilan: {}",
        rupiah(payslip["gross_amount"].as_i64().unwrap_or(0))
    ));
    lines.push(format!(
        "Total potongan: {}",
        rupiah(payslip["deduction_amount"].as_i64().unwrap_or(0))
    ));
    lines.push(format!(
        "Gaji bersih: {}",
        rupiah(payslip["net_amount"].as_i64().unwrap_or(0))
    ));
    lines.push(String::new());
    lines.push(
        "Dokumen ini dihasilkan server E-ABSENSI setelah verifikasi PIN + wajah.".to_string(),
    );
    let bytes = pdf::text_pdf(
        &format!(
            "Slip Gaji {}",
            payslip["period"].as_str().unwrap_or_default()
        ),
        &lines,
    );
    let response = Response::new(bytes)
        .with_header("content-type", "application/pdf")
        .with_header("cache-control", "private, no-store")
        .with_header("x-content-type-options", "nosniff")
        .with_header(
            "content-disposition",
            &format!(
                "attachment; filename=\"slip-gaji-{}.pdf\"",
                payslip["period"].as_str().unwrap_or("periode")
            ),
        );
    with_hsts(request, response)
}

/// GET /api/admin/payslips?period=YYYY-MM (owner/HR)
pub async fn payslips_admin_list(request: Request) -> Response {
    if let Err(r) = require_admin_like(&request).await {
        return r;
    }
    let period = query_param(&request, "period").filter(|v| clock::valid_month(v));
    secure_resp(
        &request,
        200,
        json!({
            "payslips": repo::payslips_admin(period.as_deref()).await,
        }),
    )
}

/// Input slip panel admin yang sudah divalidasi penuh.
struct PayslipAdminInput {
    employee_id: i64,
    period: String,
    components: Value,
    gross: i64,
    deduction: i64,
    net: i64,
    status: &'static str,
    pay_date: Option<String>,
}

async fn payslip_admin_input(body: &Value) -> Result<PayslipAdminInput, Response> {
    let Some(employee_id) = body["user_id"].as_i64() else {
        return Err(validation("user_id karyawan wajib diisi."));
    };
    if user_json(employee_id).await.is_null() {
        return Err(validation("Karyawan tidak ditemukan."));
    }
    let period = str_field(body, "period");
    if !clock::valid_month(period) {
        return Err(validation("Periode slip gaji harus YYYY-MM."));
    }
    // Panel admin mengirim bruto/potongan tanpa komponen: susun
    // komponen dari nominal itu, total tetap dihitung server.
    let components = if body["components"].is_array() {
        body["components"].clone()
    } else {
        let gross = body["gross_amount"].as_i64().unwrap_or(0);
        let deduction = body["deduction_amount"].as_i64().unwrap_or(0);
        if gross <= 0 && deduction <= 0 {
            return Err(validation("Komponen atau bruto slip gaji wajib diisi."));
        }
        let mut rows = vec![json!({"name": "Gaji bruto", "type": "earning", "amount": gross})];
        if deduction > 0 {
            rows.push(json!({"name": "Potongan", "type": "deduction", "amount": deduction}));
        }
        json!(rows)
    };
    let Some(items) = components
        .as_array()
        .filter(|v| !v.is_empty() && v.len() <= 50)
    else {
        return Err(validation("Komponen slip gaji wajib 1-50 baris."));
    };
    for item in items {
        if item["name"]
            .as_str()
            .is_none_or(|v| v.trim().is_empty() || v.chars().count() > 128)
        {
            return Err(validation(
                "Setiap komponen slip gaji wajib punya nama (maks 128 karakter).",
            ));
        }
        let kind = item["type"].as_str().unwrap_or("earning");
        if !["earning", "deduction"].contains(&kind) {
            return Err(validation("Tipe komponen harus earning atau deduction."));
        }
    }
    let status = match opt_str_field(body, "status").unwrap_or("published") {
        "issued" => "published",
        "draft" => "draft",
        "published" => "published",
        "paid" => "paid",
        _ => {
            return Err(validation(
                "Status slip gaji harus draft, published, atau paid.",
            ));
        }
    };
    let pay_date = opt_str_field(body, "pay_date").map(str::to_string);
    if pay_date.as_deref().is_some_and(|v| !clock::valid_date(v)) {
        return Err(validation("Tanggal bayar slip gaji tidak valid."));
    }
    // Checked arithmetic + batas nominal: overflow ditolak 422.
    let Some((gross, deduction, net)) = payslip_totals(&components) else {
        return Err(validation(
            "Nominal komponen slip gaji tidak valid atau terlalu besar.",
        ));
    };
    Ok(PayslipAdminInput {
        employee_id,
        period: period.to_string(),
        components,
        gross,
        deduction,
        net,
        status,
        pay_date,
    })
}

/// POST /api/admin/payslips {user_id, period, components, status, pay_date}
/// Upsert per karyawan+periode; error database dipropagasi jujur.
pub async fn payslips_admin_create(request: Request) -> Response {
    let user = match require_admin_like(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let body = body_json(&request);
    let input = match payslip_admin_input(&body).await {
        Ok(v) => v,
        Err(r) => return r,
    };
    match repo::upsert_payslip(&repo::PayslipInput {
        user_id: input.employee_id,
        period: &input.period,
        components_json: input.components.to_string(),
        gross_amount: input.gross,
        deduction_amount: input.deduction,
        net_amount: input.net,
        status: input.status,
        pay_date: input.pay_date.as_deref(),
        created_by: uid(&user),
    })
    .await
    {
        Some(id) => {
            audit(
                &user,
                "payslip.upsert",
                "payslip",
                Some(id),
                input.status,
                "",
                json!({
                    "employee_id": input.employee_id, "period": input.period,
                    "net_amount": input.net,
                }),
            )
            .await;
            if input.status != "draft" {
                db::notify(
                    input.employee_id,
                    "Slip gaji tersedia",
                    &format!(
                        "Slip gaji periode {} sudah bisa dibuka dengan PIN + verifikasi wajah.",
                        input.period
                    ),
                    "system",
                )
                .await;
            }
            secure_resp(
                &request,
                201,
                json!({
                    "message": "Slip gaji tersimpan.",
                    "payslip": repo::payslip_json(id).await,
                }),
            )
        }
        None => err_code(500, "server_error", "Slip gaji gagal disimpan."),
    }
}

/// POST /api/hr/payslips/{id} — edit slip BENAR-BENAR menurut id.
/// Karyawan/periode tidak bisa diganti lewat edit; konflik/error
/// dipropagasi, bukan sukses palsu dari baris lain.
pub async fn payslips_admin_update(request: Request, id: i64) -> Response {
    let user = match require_admin_like(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let current = repo::payslip_json(id).await;
    if current.is_null() {
        return not_found("Slip gaji tidak ditemukan.");
    }
    let mut body = body_json(&request);
    // Panel boleh tidak mengirim ulang user_id/period saat edit:
    // pakai nilai slip yang ada, tetapi bila dikirim dan berbeda
    // itu ditolak repository (bukan upsert diam-diam).
    if body["user_id"].as_i64().is_none() {
        body["user_id"] = current["user_id"].clone();
    }
    if opt_str_field(&body, "period").is_none() {
        body["period"] = current["period"].clone();
    }
    if !body["components"].is_array()
        && body["gross_amount"].as_i64().is_none()
        && body["deduction_amount"].as_i64().is_none()
    {
        body["components"] = current["components"].clone();
    }
    let input = match payslip_admin_input(&body).await {
        Ok(v) => v,
        Err(r) => return r,
    };
    match repo::update_payslip_by_id(
        id,
        &repo::PayslipInput {
            user_id: input.employee_id,
            period: &input.period,
            components_json: input.components.to_string(),
            gross_amount: input.gross,
            deduction_amount: input.deduction,
            net_amount: input.net,
            status: input.status,
            pay_date: input.pay_date.as_deref(),
            created_by: uid(&user),
        },
    )
    .await
    {
        Ok(1) => {
            audit(
                &user,
                "payslip.update",
                "payslip",
                Some(id),
                input.status,
                "",
                json!({
                    "employee_id": input.employee_id, "period": input.period,
                    "net_amount": input.net,
                }),
            )
            .await;
            secure_resp(
                &request,
                200,
                json!({
                    "message": "Slip gaji diperbarui.",
                    "payslip": repo::payslip_json(id).await,
                }),
            )
        }
        Ok(_) => not_found("Slip gaji tidak ditemukan."),
        Err(()) => conflict(
            "Slip gaji gagal diperbarui: karyawan/periode tidak bisa diganti lewat edit, \
             atau data bertabrakan dengan slip lain.",
        ),
    }
}

// ---------- Absen lembur terpisah ----------

fn location_from(body: &Value) -> Result<(f64, f64), Response> {
    let lat = body["latitude"].as_f64().or_else(|| body["lat"].as_f64());
    let lng = body["longitude"].as_f64().or_else(|| body["lng"].as_f64());
    let (Some(lat), Some(lng)) = (lat, lng) else {
        return Err(validation("Koordinat latitude/longitude wajib dikirim."));
    };
    if !geo::valid_coord(lat, lng) {
        return Err(validation("Koordinat tidak valid."));
    }
    match body["is_mock"]
        .as_bool()
        .or_else(|| body["isMock"].as_bool())
    {
        Some(false) => {}
        Some(true) => {
            return Err(err_code(
                422,
                "mock_location",
                "Lokasi palsu (mock GPS) terdeteksi.",
            ));
        }
        None => {
            return Err(err_code(
                422,
                "location_incomplete",
                "Flag mock GPS wajib dikirim. Perbarui aplikasi lalu coba lagi.",
            ));
        }
    }
    if let Some(accuracy) = body["accuracy_m"]
        .as_f64()
        .or_else(|| body["accuracy"].as_f64())
    {
        if !accuracy.is_finite() || accuracy <= 0.0 || accuracy > 100.0 {
            return Err(err_code(
                422,
                "poor_accuracy",
                "Akurasi GPS terlalu buruk untuk absen lembur.",
            ));
        }
    }
    Ok((lat, lng))
}

/// POST /api/overtime-sessions/start {reason, lat, lng, is_mock,
/// selfie_base64, face_template, device_id, liveness}
pub async fn overtime_session_start(request: Request) -> Response {
    let user = match require_auth(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let body = body_json(&request);
    let reason = str_field(&body, "reason");
    if reason.is_empty() || reason.chars().count() > 1000 {
        return validation("Alasan lembur wajib diisi (maks 1000 karakter).");
    }
    if !repo::active_overtime_session(uid(&user)).await.is_null() {
        return conflict("Kamu masih punya sesi lembur aktif. Selesaikan dulu sebelum mulai lagi.");
    }
    let (lat, lng) = match location_from(&body) {
        Ok(v) => v,
        Err(r) => return r,
    };
    if let Err(e) = check_device(uid(&user), &body).await {
        return e.into_response();
    }
    if let Err(e) = verify_face(uid(&user), &body).await {
        return e.into_response();
    }
    let (today, _, hms) = clock::now_wib();
    let selfie = match require_selfie(&body, uid(&user), &today, "overtime-start").await {
        Ok(v) => v,
        Err(e) => return e.into_response(),
    };
    match repo::insert_overtime_session(&repo::OvertimeSessionStart {
        user_id: uid(&user),
        date: &today,
        started_at: format!("{today} {hms}"),
        lat,
        lng,
        selfie_path: &selfie.0,
        selfie_hash: &selfie.1,
        reason,
    })
    .await
    {
        Some(id) => secure_resp(
            &request,
            201,
            json!({
                "message": "Absen lembur dimulai.",
                "overtime_session": repo::overtime_session_json(id).await,
            }),
        ),
        None => conflict("Kamu masih punya sesi lembur aktif. Selesaikan dulu sebelum mulai lagi."),
    }
}

/// POST /api/overtime-sessions/finish — selesai + buat baris
/// lembur pending (tarif gaji/173) menunggu approval atasan.
pub async fn overtime_session_finish(request: Request) -> Response {
    let user = match require_auth(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let body = body_json(&request);
    let active = repo::active_overtime_session(uid(&user)).await;
    if active.is_null() {
        // Idempotent: finish ulang sesudah sesi selesai
        // mengembalikan sesi terakhir yang sudah selesai tanpa
        // membuat baris lembur kedua (retry jaringan aman).
        let mine = repo::overtime_sessions_mine(uid(&user)).await;
        if let Some(done) = mine.iter().find(|item| {
            matches!(
                item["status"].as_str(),
                Some("pending" | "disetujui" | "ditolak")
            ) && item["overtime_id"].as_i64().is_some()
        }) {
            return secure_resp(
                &request,
                200,
                json!({
                    "message": "Absen lembur sudah selesai sebelumnya.",
                    "overtime_session": done,
                    "idempotent": true,
                }),
            );
        }
        return conflict("Tidak ada sesi lembur aktif.");
    }
    let (lat, lng) = match location_from(&body) {
        Ok(v) => v,
        Err(r) => return r,
    };
    if let Err(e) = check_device(uid(&user), &body).await {
        return e.into_response();
    }
    if let Err(e) = verify_face(uid(&user), &body).await {
        return e.into_response();
    }
    let (today, _, hms) = clock::now_wib();
    let selfie = match require_selfie(&body, uid(&user), &today, "overtime-finish").await {
        Ok(v) => v,
        Err(e) => return e.into_response(),
    };
    let started_at = active["started_at"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    let start_date = started_at.get(..10).unwrap_or(&today).to_string();
    // Durasi dari timestamp penuh tanggal+jam: sesi lintas hari
    // (termasuk >1 hari) dihitung benar, bukan +24 jam membabi buta.
    let minutes = match (
        crate::domain::calendar::parse_date(&start_date),
        crate::domain::calendar::parse_date(&today),
        started_at.get(11..16).and_then(clock::parse_hhmm),
        clock::parse_hhmm(&hms[..5]),
    ) {
        (Some(start), Some(end), Some(start_min), Some(end_min)) => {
            (end.3 - start.3) * 24 * 60 + (end_min - start_min)
        }
        _ => 0,
    };
    if minutes <= 0 {
        return validation("Durasi lembur belum tercatat (kurang dari 1 menit).");
    }
    if minutes > 12 * 60 {
        return validation("Durasi lembur maksimal 12 jam per sesi.");
    }
    // Breakdown tarif snapshot; insert baris resmi + transisi sesi
    // dilakukan atomik di repository (satu transaksi).
    let base_salary = crate::repositories::users::base_salary_of(uid(&user))
        .await
        .unwrap_or_else(db::default_base_salary);
    let hours = (minutes as f64 / 60.0 * 100.0).round() / 100.0;
    let breakdown = crate::application::overtime::breakdown_for(base_salary, hours).await;
    let reason = active["reason"].as_str().unwrap_or("Lembur").to_string();
    let start_time = started_at.get(11..16).unwrap_or("00:00").to_string();
    let end_time = hms[..5].to_string();
    let session_id = active["id"].as_i64().unwrap_or_default();
    let outcome = repo::finish_overtime_atomic(
        session_id,
        uid(&user),
        &repo::OvertimeSessionFinish {
            finished_at: format!("{today} {hms}"),
            lat,
            lng,
            selfie_path: &selfie.0,
            selfie_hash: &selfie.1,
            minutes,
            amount: breakdown.amount,
            overtime_id: None,
        },
        &crate::repositories::leave_overtime::NewOvertimeRow {
            user_id: uid(&user),
            date: &start_date,
            start_time: &start_time,
            end_time: &end_time,
            hours: breakdown.hours,
            reason: &reason,
            amount: breakdown.amount,
            source: "overtime_session",
            attendance_id: None,
            minutes,
            evidence_selfie_path: Some(&selfie.0),
            evidence_selfie_hash: Some(&selfie.1),
            evidence_lat: Some(lat),
            evidence_lng: Some(lng),
            base_salary_snapshot: breakdown.base_salary,
            rate_divisor: breakdown.rates.divisor,
            first_multiplier: breakdown.rates.first_multiplier,
            next_multiplier: breakdown.rates.next_multiplier,
            hourly_rate: breakdown.hourly_rate,
            first_hours: breakdown.first_hours,
            next_hours: breakdown.next_hours,
            first_amount: breakdown.first_amount,
            next_amount: breakdown.next_amount,
            attachment_name: None,
            attachment_path: None,
            attachment_mime: None,
        },
    )
    .await;
    match outcome {
        repo::OvertimeFinish::Finished(_) => {
            notify_infra::notify_approvers(
                uid(&user),
                "Absen lembur menunggu persetujuan",
                &format!(
                    "{} selesai lembur {minutes} menit pada {start_date} dan menunggu persetujuan.",
                    user["name"].as_str().unwrap_or("Karyawan")
                ),
                "overtime",
                false,
            )
            .await;
            secure_resp(
                &request,
                200,
                json!({
                    "message": "Absen lembur selesai dan menunggu persetujuan atasan/admin.",
                    "overtime_session": repo::overtime_session_json(session_id).await,
                }),
            )
        }
        repo::OvertimeFinish::AlreadyFinished(id) => secure_resp(
            &request,
            200,
            json!({
                "message": "Absen lembur sudah selesai sebelumnya.",
                "overtime_session": repo::overtime_session_json(id).await,
                "idempotent": true,
            }),
        ),
        repo::OvertimeFinish::NotActive => conflict("Tidak ada sesi lembur aktif."),
        repo::OvertimeFinish::Failed => err_code(
            500,
            "server_error",
            "Sesi lembur gagal diselesaikan. Coba lagi.",
        ),
    }
}

pub async fn overtime_sessions_list(request: Request) -> Response {
    let user = match require_auth(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    secure_resp(
        &request,
        200,
        json!({
            "overtime_sessions": repo::overtime_sessions_mine(uid(&user)).await,
            "active": repo::active_overtime_session(uid(&user)).await,
        }),
    )
}

pub async fn overtime_sessions_approvals(request: Request) -> Response {
    let user = match require_approver(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let items = repo::overtime_sessions_pending(uid(&user), role_of(&user).can_approve_any()).await;
    secure_resp(
        &request,
        200,
        json!({
            "approvals": items.clone(),
            "overtime_sessions": items,
        }),
    )
}

async fn overtime_session_decide(request: &Request, approve: bool) -> Response {
    let user = match require_approver(request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let Some(id) = path_id(request, 2) else {
        return not_found("Sesi lembur tidak ditemukan.");
    };
    let session = repo::overtime_session_json(id).await;
    if session.is_null() {
        return not_found("Sesi lembur tidak ditemukan.");
    }
    let owner_id = session["user_id"].as_i64().unwrap_or_default();
    if !can_decide_for(&user, owner_id).await {
        return forbidden("Kamu hanya boleh memutuskan lembur bawahan langsung/anggota divisimu.");
    }
    let body = body_json(request);
    let note = str_field(&body, "note");
    if note.chars().count() > 1000 {
        return validation("Catatan keputusan maksimal 1000 karakter.");
    }
    let status = if approve { "disetujui" } else { "ditolak" };
    // Sesi + baris lembur resmi berubah atomik; tidak ada lagi
    // keputusan divergen atau linked_overtime_status error.
    if repo::decide_overtime_atomic(id, status, uid(&user), note).await == 0 {
        return err_code(
            409,
            "already_reviewed",
            "Sesi lembur ini sudah diputuskan sebelumnya.",
        );
    }
    let linked_status = session["overtime_id"]
        .as_i64()
        .map(|_| json!(status))
        .unwrap_or(Value::Null);
    audit(
        &user,
        "approval.overtime_session",
        "overtime_session",
        Some(id),
        status,
        note,
        json!({"owner_id": owner_id, "overtime_id": session["overtime_id"]}),
    )
    .await;
    let label = decision_label(
        status,
        user["name"].as_str().unwrap_or_default(),
        user["position"].as_str().unwrap_or_default(),
    );
    db::notify(
        owner_id,
        &format!("Absen lembur {status}"),
        &format!(
            "{label}. Lembur {} menit.",
            session["minutes"].as_i64().unwrap_or(0)
        ),
        "overtime",
    )
    .await;
    secure_resp(
        request,
        200,
        json!({
            "message": format!("Absen lembur {status}. {label}."),
            "overtime_session": repo::overtime_session_json(id).await,
            "linked_overtime_status": linked_status,
        }),
    )
}

pub async fn overtime_session_approve(request: Request) -> Response {
    overtime_session_decide(&request, true).await
}

pub async fn overtime_session_reject(request: Request) -> Response {
    overtime_session_decide(&request, false).await
}
