//! Handler v0.2.0 bagian HR: reimbursement, aset + peminjaman,
//! survei, slip gaji (PIN + wajah + PDF), dan absen lembur
//! terpisah (start/finish selfie + lokasi + approval atasan).

use laravel::prelude::*;
use serde_json::{Value, json};

use super::v020_common::*;
use crate::domain::approval::ApprovalKind;
use crate::domain::hr::{decision_label, payslip_totals};
use crate::http::handlers::{
    attachment_from_body, body_json, check_device, err_code, query_param, require_selfie,
    user_json, verify_face, with_hsts,
};
use crate::infrastructure::notifications as notify_infra;
use crate::repositories::{face as face_repo, v020 as repo};
use crate::services::{auth as authsvc, clock, db, files, geo, pdf};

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
    if title.is_empty() {
        return validation("Judul reimbursement wajib diisi.");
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
    let user = match require_manager(&request).await {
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
    if name.is_empty() {
        return validation("Nama aset wajib diisi.");
    }
    let generated_code;
    let code = match str_field(&body, "code") {
        "" => {
            generated_code = format!("AST-{}-{}", clock::now_wib().2.replace(':', ""), uid(&user));
            generated_code.as_str()
        }
        other => other,
    };
    match repo::insert_asset(&repo::NewAsset {
        code,
        name,
        category: opt_str_field(&body, "category").unwrap_or("umum"),
        serial_number: str_field(&body, "serial_number"),
        condition: opt_str_field(&body, "condition").unwrap_or("baik"),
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

/// POST /api/assets/{id}/borrow {user_id?, due_at?, notes?}
/// Karyawan meminjam untuk diri sendiri; manager/HR/owner boleh
/// meminjamkan ke karyawan lain.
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
    if asset["status"].as_str() != Some("available") || repo::active_loan_for_asset(asset_id).await
    {
        return conflict("Aset sedang dipinjam/tidak tersedia.");
    }
    let body = body_json(&request);
    let borrower_id = body["user_id"].as_i64().unwrap_or_else(|| uid(&user));
    if borrower_id != uid(&user) && !role_of(&user).can_manage_content() {
        return forbidden("Hanya manager/HR/owner yang boleh meminjamkan aset ke karyawan lain.");
    }
    if user_json(borrower_id).await.is_null() {
        return validation("Karyawan peminjam tidak ditemukan.");
    }
    let due_at = opt_str_field(&body, "due_at");
    if let Some(due_at) = due_at {
        if !clock::valid_date(due_at.get(..10).unwrap_or(due_at)) {
            return validation("Tanggal pengembalian aset tidak valid.");
        }
    }
    let (today, _, _) = clock::now_wib();
    match repo::insert_asset_loan(
        asset_id,
        borrower_id,
        due_at,
        asset["condition"].as_str().unwrap_or("baik"),
        str_field(&body, "notes"),
        uid(&user),
    )
    .await
    {
        Some(loan_id) => {
            repo::update_asset_status(
                asset_id,
                "borrowed",
                asset["condition"].as_str().unwrap_or("baik"),
            )
            .await;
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
        None => err_code(500, "server_error", "Peminjaman aset gagal disimpan."),
    }
}

pub async fn asset_loans_list(request: Request) -> Response {
    let user = match require_auth(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let (today, _, _) = clock::now_wib();
    let scope = if role_of(&user).can_manage_content() {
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
    if loan["user_id"].as_i64() != Some(uid(&user)) && !role_of(&user).can_manage_content() {
        return forbidden(
            "Hanya peminjam atau manager/HR/owner yang boleh mengembalikan aset ini.",
        );
    }
    let body = body_json(&request);
    let condition_in = opt_str_field(&body, "condition_in").unwrap_or("baik");
    if repo::return_asset_loan(loan_id, condition_in).await == 0 {
        return conflict("Aset ini sudah dikembalikan sebelumnya.");
    }
    let asset_id = loan["asset_id"].as_i64().unwrap_or_default();
    repo::update_asset_status(asset_id, "available", condition_in).await;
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
            "surveys": repo::surveys_list(role_of(&user).can_manage_content()).await,
        }),
    )
}

pub async fn surveys_create(request: Request) -> Response {
    let user = match require_manager(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let body = body_json(&request);
    let title = str_field(&body, "title");
    if title.is_empty() {
        return validation("Judul survei wajib diisi.");
    }
    // Form generik Android hanya judul+keterangan: jadikan satu
    // pertanyaan teks terbuka agar survei langsung bisa diisi.
    let questions = if body["questions"].is_array() {
        body["questions"].clone()
    } else if let Some(text) = body["questions"].as_str().filter(|v| !v.trim().is_empty()) {
        // Panel admin mengirim satu pertanyaan per baris.
        json!(
            text.lines()
                .map(str::trim)
                .filter(|v| !v.is_empty())
                .map(|line| json!({"text": line, "type": "text"}))
                .collect::<Vec<_>>()
        )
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
        if text.is_none_or(|v| v.trim().is_empty()) {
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
        starts_at: opt_str_field(&body, "starts_at"),
        ends_at: opt_str_field(&body, "ends_at"),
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
    let user = match require_manager(&request).await {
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
        .is_some_and(|v| v.get(..10).unwrap_or(v) > today.as_str())
    {
        return conflict("Survei ini belum dimulai.");
    }
    if survey["ends_at"]
        .as_str()
        .is_some_and(|v| v.get(..10).unwrap_or(v) < today.as_str())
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
    let anonymous = survey["anonymous"].as_bool().unwrap_or(false);
    if !anonymous && repo::survey_has_responded(id, uid(&user)).await {
        return conflict("Kamu sudah mengisi survei ini.");
    }
    let stored_user = if anonymous { None } else { Some(uid(&user)) };
    match repo::insert_survey_response(id, stored_user, answers.to_string(), anonymous).await {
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

/// GET /api/surveys/{id}/responses — manager/HR/owner.
pub async fn surveys_responses(request: Request) -> Response {
    if let Err(r) = require_manager(&request).await {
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

/// Verifikasi gerbang sensitif slip gaji: PIN wajah benar +
/// verifikasi wajah. Bila klien mengirim template wajah, server
/// membandingkannya sendiri (verify_face); bila hanya flag
/// face_verified + liveness blink, itu klaim klien yang dicatat
/// apa adanya di audit (jujur: bukan bukti server).
async fn payslip_gate(user: &Value, body: &Value) -> Result<&'static str, Response> {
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
    match face_repo::existing_pin_hash(uid(user)).await {
        Some(Some(hash)) => {
            if !authsvc::verify_password(pin, &hash) {
                return Err(err_code(
                    403,
                    "pin_invalid",
                    "PIN wajah salah. Slip gaji tidak dibuka.",
                ));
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
    if body["face_template"].is_array() || body["template"].is_array() {
        verify_face(uid(user), body)
            .await
            .map_err(|e| e.into_response())?;
        Ok("server_template")
    } else if body["face_verified"].as_bool() == Some(true)
        && body["liveness"].as_str() == Some("blink")
    {
        Ok("client_liveness_flag")
    } else {
        Err(err_code(
            422,
            "face_verification_required",
            "Verifikasi wajah (liveness kedip) wajib untuk membuka slip gaji.",
        ))
    }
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

/// POST /api/payslips/{id}/unlock {pin, face_verified, liveness}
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
    let method = match payslip_gate(&user, &body).await {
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
    let unlock_token = payslip_unlock_token(&request, payslip["id"].as_i64().unwrap_or_default());
    secure_resp(
        &request,
        200,
        json!({
            "message": "Slip gaji dibuka.",
            "payslip": payslip,
            "face_method": method,
            "unlock_token": unlock_token,
            "pdf_url": format!(
                "/api/payslips/{}/pdf",
                payslip["id"].as_i64().unwrap_or_default()
            ),
        }),
    )
}

/// Token unduh PDF berumur 10 menit, terikat token sesi pemilik:
/// "{exp}.{sha256(hash_bearer:payslip_id:exp:secret_env)}".
/// Tanpa unlock (PIN+wajah) token ini tidak pernah diterbitkan.
fn payslip_unlock_token(request: &Request, payslip_id: i64) -> String {
    let exp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64 + 600)
        .unwrap_or_default();
    format!(
        "{exp}.{}",
        payslip_unlock_signature(request, payslip_id, exp)
    )
}

fn payslip_unlock_signature(request: &Request, payslip_id: i64, exp: i64) -> String {
    let bearer_hash = authsvc::sha256_hex(request.bearer_token().unwrap_or_default());
    let secret = std::env::var("APP_KEY")
        .or_else(|_| std::env::var("XMPP_JWT_SECRET"))
        .unwrap_or_default();
    authsvc::sha256_hex(&format!("{bearer_hash}:{payslip_id}:{exp}:{secret}"))
}

fn payslip_unlock_token_valid(request: &Request, payslip_id: i64, token: &str) -> bool {
    let Some((exp, signature)) = token.split_once('.') else {
        return false;
    };
    let Ok(exp) = exp.parse::<i64>() else {
        return false;
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or_default();
    exp >= now && signature == payslip_unlock_signature(request, payslip_id, exp)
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

/// POST /api/payslips/{id}/download {pin, face_verified, liveness}
/// PDF dibuat server saat itu juga. PDF TIDAK terenkripsi/
/// berpassword; perlindungan = gerbang PIN+wajah + audit log.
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
    let method = match payslip_gate(&user, &body).await {
        Ok(v) => v,
        Err(r) => return r,
    };
    payslip_pdf_response(&request, &user, &payslip, method).await
}

/// GET /api/payslips/{id}/pdf?unlock_token=... — jalur Android:
/// PDF hanya sesudah unlock PIN+wajah menerbitkan unlock_token
/// berumur 10 menit yang terikat token sesi pemilik.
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
    if !payslip_unlock_token_valid(&request, payslip["id"].as_i64().unwrap_or_default(), &token) {
        return err_code(
            403,
            "payslip_locked",
            "Slip gaji terkunci. Buka dulu dengan PIN dan verifikasi wajah.",
        );
    }
    payslip_pdf_response(&request, &user, &payslip, "unlock_token").await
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

/// POST /api/admin/payslips {user_id, period, components, status, pay_date}
pub async fn payslips_admin_create(request: Request) -> Response {
    let user = match require_admin_like(&request).await {
        Ok(user) => user,
        Err(r) => return r,
    };
    let body = body_json(&request);
    let Some(employee_id) = body["user_id"].as_i64() else {
        return validation("user_id karyawan wajib diisi.");
    };
    if user_json(employee_id).await.is_null() {
        return validation("Karyawan tidak ditemukan.");
    }
    let period = str_field(&body, "period");
    if !clock::valid_month(period) {
        return validation("Periode slip gaji harus YYYY-MM.");
    }
    // Panel admin mengirim bruto/potongan tanpa komponen: susun
    // komponen dari nominal itu, total tetap dihitung server.
    let components = if body["components"].is_array() {
        body["components"].clone()
    } else {
        let gross = body["gross_amount"].as_i64().unwrap_or(0);
        let deduction = body["deduction_amount"].as_i64().unwrap_or(0);
        if gross <= 0 && deduction <= 0 {
            return validation("Komponen atau bruto slip gaji wajib diisi.");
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
        return validation("Komponen slip gaji wajib 1-50 baris.");
    };
    for item in items {
        if item["name"].as_str().is_none_or(|v| v.trim().is_empty()) {
            return validation("Setiap komponen slip gaji wajib punya nama.");
        }
        if item["amount"].as_i64().is_none_or(|v| v < 0) {
            return validation("Nominal komponen slip gaji harus angka >= 0.");
        }
        let kind = item["type"].as_str().unwrap_or("earning");
        if !["earning", "deduction"].contains(&kind) {
            return validation("Tipe komponen harus earning atau deduction.");
        }
    }
    let status = match opt_str_field(&body, "status").unwrap_or("published") {
        "issued" => "published",
        other => other,
    };
    if !["draft", "published", "paid"].contains(&status) {
        return validation("Status slip gaji harus draft, published, atau paid.");
    }
    let (gross, deduction, net) = payslip_totals(&components);
    match repo::upsert_payslip(&repo::PayslipInput {
        user_id: employee_id,
        period,
        components_json: components.to_string(),
        gross_amount: gross,
        deduction_amount: deduction,
        net_amount: net,
        status,
        pay_date: opt_str_field(&body, "pay_date"),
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
                status,
                "",
                json!({
                    "employee_id": employee_id, "period": period, "net_amount": net,
                }),
            )
            .await;
            if status != "draft" {
                db::notify(
                    employee_id,
                    "Slip gaji tersedia",
                    &format!("Slip gaji periode {period} sudah bisa dibuka dengan PIN + verifikasi wajah."),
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
    if reason.is_empty() {
        return validation("Alasan lembur wajib diisi.");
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
        None => err_code(500, "server_error", "Sesi lembur gagal disimpan."),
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
    let (today, now_minutes, hms) = clock::now_wib();
    let selfie = match require_selfie(&body, uid(&user), &today, "overtime-finish").await {
        Ok(v) => v,
        Err(e) => return e.into_response(),
    };
    let started_at = active["started_at"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    let start_date = started_at.get(..10).unwrap_or(&today).to_string();
    let start_minutes = started_at
        .get(11..16)
        .and_then(clock::parse_hhmm)
        .unwrap_or(now_minutes);
    let mut minutes = now_minutes - start_minutes;
    if today != start_date {
        minutes += 24 * 60;
    }
    if minutes <= 0 {
        return validation("Durasi lembur belum tercatat (kurang dari 1 menit).");
    }
    if minutes > 12 * 60 {
        return validation("Durasi lembur maksimal 12 jam per sesi.");
    }
    // Baris lembur resmi (pending) agar payroll memakai amount
    // snapshot yang sama seperti lembur manual/luar jam.
    let overtime_id =
        crate::application::overtime::insert_overtime(&crate::application::overtime::NewOvertime {
            user_id: uid(&user),
            date: &start_date,
            start_time: started_at.get(11..16).unwrap_or("00:00"),
            end_time: &hms[..5],
            minutes,
            reason: active["reason"].as_str().unwrap_or("Lembur"),
            source: "overtime_session",
            attendance_id: None,
            evidence_selfie_path: Some(&selfie.0),
            evidence_selfie_hash: Some(&selfie.1),
            evidence_lat: Some(lat),
            evidence_lng: Some(lng),
            attachment_name: None,
            attachment_path: None,
            attachment_mime: None,
        })
        .await;
    let amount = match overtime_id {
        Some(id) => crate::repositories::leave_overtime::overtime_json(id).await["amount"]
            .as_i64()
            .unwrap_or(0),
        None => 0,
    };
    let session_id = active["id"].as_i64().unwrap_or_default();
    if repo::finish_overtime_session(
        session_id,
        &repo::OvertimeSessionFinish {
            finished_at: format!("{today} {hms}"),
            lat,
            lng,
            selfie_path: &selfie.0,
            selfie_hash: &selfie.1,
            minutes,
            amount,
            overtime_id,
        },
    )
    .await
        == 0
    {
        return conflict("Sesi lembur ini sudah diselesaikan sebelumnya.");
    }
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
    let status = if approve { "disetujui" } else { "ditolak" };
    if repo::decide_overtime_session(id, status, uid(&user), note).await == 0 {
        return err_code(
            409,
            "already_reviewed",
            "Sesi lembur ini sudah diputuskan sebelumnya.",
        );
    }
    // Samakan keputusan baris lembur resmi agar payroll konsisten.
    let mut linked_status = Value::Null;
    if let Some(overtime_id) = session["overtime_id"].as_i64() {
        match crate::application::approvals::review(
            uid(&user),
            user["role"].as_str().unwrap_or("karyawan"),
            ApprovalKind::Overtime,
            overtime_id,
            approve,
            note,
        )
        .await
        {
            Ok(result) => linked_status = result["status"].clone(),
            Err((_, body)) => linked_status = body["code"].clone(),
        }
    }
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
