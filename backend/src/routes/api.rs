use crate::http::{
    admin, approvals, handlers, holidays, reports, settings, shift_swaps, sync, v020, v020_hr,
    lifecycle, v020_ops, v023, workflow,
};
use laravel::prelude::*;

pub fn routes(route: &mut Router) {
    route.get("/api/health", handlers::health);
    route.post("/api/auth/register", handlers::register);
    route.post("/api/auth/login", handlers::login);
    route.post("/api/auth/google", handlers::google_login);
    route.get("/api/me", handlers::me);
    route.patch("/api/me", handlers::update_me);
    route.post("/api/me/avatar", handlers::upload_avatar);
    // Berkas unggahan publik: avatar, lampiran, surat hari libur.
    route.get("/files/{kind}/{filename}", handlers::serve_file);
    route.get("/api/dashboard", handlers::dashboard);
    route.get("/api/offices", handlers::offices);
    route.get("/api/shifts", handlers::shifts);
    route.get("/api/holidays", holidays::list);
    route.post("/api/attendance/check-in", handlers::check_in);
    route.post("/api/attendance/check-out", handlers::check_out);
    route.post("/api/attendance/break-start", handlers::break_start);
    route.post("/api/attendance/break-end", handlers::break_end);
    route.post("/api/attendance/sync", sync::sync);
    route.post("/api/face/enroll", handlers::face_enroll);
    route.get("/api/face/status", handlers::face_status);
    route.get("/api/attendance/history", handlers::attendance_history);
    route.post("/api/leave", handlers::create_leave);
    route.get("/api/leave", handlers::list_leave);
    route.post("/api/overtime", handlers::create_overtime);
    route.get("/api/overtime", handlers::list_overtime);
    route.post("/api/shift-swaps", shift_swaps::create);
    route.get("/api/shift-swaps", shift_swaps::list);
    route.post("/api/shift-swaps/{id}/respond", shift_swaps::respond);
    route.post("/api/shift-swaps/{id}/accept", shift_swaps::accept);
    route.post("/api/shift-swaps/{id}/reject", shift_swaps::reject);
    route.get("/api/colleagues", shift_swaps::colleagues);
    // Approval mobile: atasan bawahan langsung, admin semua.
    route.get("/api/approvals", approvals::list);
    route.post("/api/approvals/{kind}/{id}/approve", approvals::approve);
    route.post("/api/approvals/{kind}/{id}/reject", approvals::reject);
    route.get("/api/payroll", handlers::payroll);
    route.get("/api/reports/monthly", handlers::monthly_report);
    route.get("/api/reports/recap", reports::recap_mine);
    route.get("/api/notifications", handlers::notifications);
    route.post("/api/notifications/read", handlers::read_notifications);
    route.post(
        "/api/admin/notifications/broadcast",
        handlers::broadcast_notification,
    );
    // Token push FCM perangkat (auth): daftar saat login/rotasi,
    // lepas saat logout. DELETE alias untuk klien yang mendukungnya.
    route.post("/api/push-token", handlers::register_push_token);
    route.post(
        "/api/push-token/unregister",
        handlers::unregister_push_token,
    );
    route.delete("/api/push-token", handlers::unregister_push_token);

    // API admin (Bearer akun role admin): approval & kelola data.
    route.get("/api/admin/dashboard", admin::api_dashboard);
    route.get("/api/admin/employees", admin::api_employees);
    route.post("/api/admin/employees/{id}", admin::api_update_employee);
    route.post(
        "/api/admin/employees/{id}/approve-registration",
        admin::api_approve_registration,
    );
    route.post(
        "/api/admin/employees/{id}/reject-registration",
        admin::api_reject_registration,
    );
    route.post(
        "/api/admin/employees/{id}/reset-device",
        admin::api_reset_device,
    );
    route.post(
        "/api/admin/employees/{id}/reset-face",
        admin::api_reset_face,
    );
    route.get("/api/admin/attendance", admin::api_attendance);
    route.get("/api/admin/approvals", admin::api_approvals);
    route.post(
        "/api/admin/attendance/{id}/approve",
        admin::api_approve_attendance,
    );
    route.post(
        "/api/admin/attendance/{id}/reject",
        admin::api_reject_attendance,
    );
    route.post("/api/admin/leave/{id}/approve", admin::api_approve_leave);
    route.post("/api/admin/leave/{id}/reject", admin::api_reject_leave);
    route.post(
        "/api/admin/overtime/{id}/approve",
        admin::api_approve_overtime,
    );
    route.post(
        "/api/admin/overtime/{id}/reject",
        admin::api_reject_overtime,
    );
    route.post(
        "/api/admin/shift-swap/{id}/approve",
        admin::api_approve_shift_swap,
    );
    route.post(
        "/api/admin/shift-swap/{id}/reject",
        admin::api_reject_shift_swap,
    );
    route.post(
        "/api/admin/face-change/{id}/approve",
        admin::api_approve_face_change,
    );
    route.post(
        "/api/admin/face-change/{id}/reject",
        admin::api_reject_face_change,
    );
    route.get("/api/admin/holidays", holidays::admin_list);
    route.post("/api/admin/holidays", holidays::admin_create);
    route.post("/api/admin/holidays/{id}", holidays::admin_update);
    route.post("/api/admin/holidays/{id}/delete", holidays::admin_delete);
    route.get("/api/admin/settings", settings::admin_get);
    route.post("/api/admin/settings", settings::admin_update);
    route.post("/api/admin/offices", admin::api_create_office);
    route.post("/api/admin/offices/{id}", admin::api_update_office);
    route.post("/api/admin/shifts", admin::api_create_shift);
    route.post("/api/admin/shifts/{id}", admin::api_update_shift);
    route.get("/api/admin/reports/monthly", admin::api_report);
    route.get("/api/admin/reports/recap", reports::admin_recap);

    // ---------- v0.2.0 ----------
    // Chat ejabberd: token JWT + kontak/grup divisi.
    route.get("/api/chat/token", v020::chat_token);
    route.get("/api/chat/contacts", v020::chat_contacts);
    // Divisi + atasan per divisi.
    route.get("/api/divisions", v020::divisions_list);
    route.post("/api/divisions", v020::divisions_create);
    route.post("/api/divisions/{id}", v020::divisions_update);
    route.post("/api/divisions/{id}/delete", v020::divisions_delete);
    route.post(
        "/api/admin/employees/{id}/division",
        v020::assign_employee_division,
    );
    // WFH.
    route.post("/api/wfh", v020::wfh_create);
    route.get("/api/wfh", v020::wfh_list);
    route.get("/api/wfh/approvals", v020::wfh_approvals);
    route.post("/api/wfh/{id}/approve", v020::wfh_approve);
    route.post("/api/wfh/{id}/reject", v020::wfh_reject);
    // Tugas + laporan progress + penilaian.
    route.post("/api/tasks", v020::tasks_create);
    route.get("/api/tasks", v020::tasks_list);
    route.get("/api/tasks/{id}", v020::tasks_get);
    route.post("/api/tasks/{id}/status", v020::tasks_status);
    route.post("/api/tasks/{id}/review", v020::tasks_review);
    route.post("/api/tasks/{id}/progress", v020::tasks_progress_create);
    route.get("/api/tasks/{id}/progress", v020::tasks_progress_list);
    route.post("/api/task-progress/{id}/review", v020::task_progress_review);
    // Pengumuman + dokumen karyawan terproteksi.
    route.get("/api/announcements", v020::announcements_list);
    route.post("/api/announcements", v020::announcements_create);
    route.post("/api/announcements/{id}/delete", v020::announcements_delete);
    route.get("/api/documents", v020::documents_list);
    route.post("/api/documents", v020::documents_create);
    route.get("/api/documents/{id}/download", v020::documents_download);
    route.post("/api/documents/{id}/delete", v020::documents_delete);
    route.get(
        "/api/admin/employees/{id}/documents",
        v020::documents_admin_list,
    );
    // Reimbursement.
    route.post("/api/reimbursements", v020_hr::reimbursements_create);
    route.get("/api/reimbursements", v020_hr::reimbursements_list);
    route.get(
        "/api/reimbursements/approvals",
        v020_hr::reimbursements_approvals,
    );
    route.post(
        "/api/reimbursements/{id}/approve",
        v020_hr::reimbursements_approve,
    );
    route.post(
        "/api/reimbursements/{id}/reject",
        v020_hr::reimbursements_reject,
    );
    route.post("/api/reimbursements/{id}/pay", v020_hr::reimbursements_pay);
    // Aset + peminjaman.
    route.get("/api/assets", v020_hr::assets_list);
    route.post("/api/assets", v020_hr::assets_create);
    route.post("/api/assets/{id}/borrow", v020_hr::assets_borrow);
    route.get("/api/asset-loans", v020_hr::asset_loans_list);
    route.post("/api/asset-loans/{id}/return", v020_hr::asset_loans_return);
    // Survei.
    route.get("/api/surveys", v020_hr::surveys_list);
    route.post("/api/surveys", v020_hr::surveys_create);
    route.post("/api/surveys/{id}/status", v020_hr::surveys_status);
    route.post("/api/surveys/{id}/respond", v020_hr::surveys_respond);
    route.get("/api/surveys/{id}/responses", v020_hr::surveys_responses);
    // Slip gaji: daftar metadata, unlock/download wajib PIN+wajah.
    route.get("/api/payslips", v020_hr::payslips_list);
    route.post("/api/payslips/{id}/unlock", v020_hr::payslips_unlock);
    route.post("/api/payslips/{id}/download", v020_hr::payslips_download);
    route.get("/api/payslips/{id}/pdf", v020_hr::payslips_pdf);
    route.get("/api/admin/payslips", v020_hr::payslips_admin_list);
    route.post("/api/admin/payslips", v020_hr::payslips_admin_create);
    // Absen lembur terpisah.
    route.post(
        "/api/overtime-sessions/start",
        v020_hr::overtime_session_start,
    );
    route.post(
        "/api/overtime-sessions/finish",
        v020_hr::overtime_session_finish,
    );
    route.get("/api/overtime-sessions", v020_hr::overtime_sessions_list);
    route.get(
        "/api/overtime-sessions/approvals",
        v020_hr::overtime_sessions_approvals,
    );
    route.post(
        "/api/overtime-sessions/{id}/approve",
        v020_hr::overtime_session_approve,
    );
    route.post(
        "/api/overtime-sessions/{id}/reject",
        v020_hr::overtime_session_reject,
    );
    // Session manager.
    route.post("/api/auth/logout", v020_ops::logout);
    route.get("/api/sessions", v020_ops::sessions_list);
    route.post("/api/sessions/rotate", v020_ops::sessions_rotate);
    route.post("/api/sessions/revoke-all", v020_ops::sessions_revoke_all);
    route.post(
        "/api/sessions/{session_id}/revoke",
        v020_ops::sessions_revoke,
    );
    // Audit, queue/scheduler, backup, status sistem.
    route.get("/api/admin/audit-logs", v020_ops::audit_logs_list);
    route.get("/api/admin/jobs", v020_ops::jobs_list);
    route.post("/api/admin/jobs", v020_ops::jobs_enqueue);
    route.post("/api/internal/scheduler/tick", v020_ops::scheduler_tick);
    route.post("/api/admin/backup", v020_ops::backup_create);
    route.get("/api/admin/backups", v020_ops::backups_list);
    route.get("/api/admin/system/status", v020_ops::system_status);
    // ---------- v0.2.3 ----------
    // Options pemilih HR (RBAC scoped) + unggahan terproteksi.
    route.get("/api/hr/options", v023::hr_options);
    route.post("/api/uploads", v023::uploads_create);
    route.get("/api/uploads/{id}/download", v023::uploads_download);
    // Detail + update kanonik per resource (handler generik yang
    // sama dengan /api/hr/{resource}/{id}, visibilitas per
    // resource di handler).
    route.get("/api/hr/{resource}/{id}", v020::hr_detail);
    route.get("/api/announcements/{id}", v020::hr_detail);
    route.post("/api/announcements/{id}", v020::hr_update);
    route.get("/api/documents/{id}", v020::hr_detail);
    route.post("/api/documents/{id}", v020::hr_update);
    route.get("/api/reimbursements/{id}", v020::hr_detail);
    route.post("/api/reimbursements/{id}", v020::hr_update);
    route.get("/api/assets/{id}", v020::hr_detail);
    route.post("/api/assets/{id}", v020::hr_update);
    route.get("/api/asset-loans/{id}", v020::hr_detail);
    route.post("/api/asset-loans/{id}", v020::hr_update);
    route.get("/api/surveys/{id}", v020::hr_detail);
    route.post("/api/surveys/{id}", v020::hr_update);
    route.get("/api/wfh/{id}", v020::hr_detail);
    route.post("/api/wfh/{id}", v020::hr_update);
    route.post("/api/tasks/{id}", v020::hr_update);
    route.get("/api/task-progress/{id}", v020::hr_detail);
    route.post("/api/task-progress/{id}", v020::hr_update);
    route.get("/api/overtime-sessions/{id}", v020::hr_detail);
    route.get("/api/overtime/{id}", v020::hr_detail);
    route.get("/api/payslips/{id}", v020::hr_detail);
    route.get("/api/leave/{id}", v020::hr_detail);
    route.post("/api/leave/{id}", v020::hr_update);
    route.get("/api/divisions/{id}", v020::hr_detail);

    // Lifecycle karyawan (tanpa payroll PPh 21/BPJS/THR).
    route.get(
        "/api/admin/employees/{id}/lifecycle",
        lifecycle::lifecycle_admin_get,
    );
    route.post(
        "/api/admin/employees/{id}/lifecycle",
        lifecycle::lifecycle_admin_update,
    );
    route.post(
        "/api/admin/employees/{id}/lifecycle/events",
        lifecycle::lifecycle_event_create,
    );
    route.post(
        "/api/admin/employees/{id}/family",
        lifecycle::family_admin_create,
    );
    route.post(
        "/api/admin/employees/{id}/family/{fid}/delete",
        lifecycle::family_admin_delete,
    );
    route.post(
        "/api/admin/employees/{id}/education",
        lifecycle::education_admin_create,
    );
    route.post(
        "/api/admin/employees/{id}/education/{eid}/delete",
        lifecycle::education_admin_delete,
    );
    route.get("/api/me/lifecycle", lifecycle::lifecycle_me_get);
    route.post("/api/me/family", lifecycle::family_me_create);
    route.post("/api/me/family/{fid}/delete", lifecycle::family_me_delete);
    route.post("/api/me/education", lifecycle::education_me_create);
    route.post(
        "/api/me/education/{eid}/delete",
        lifecycle::education_me_delete,
    );
    // Alias kontrak Android v0.2.0: XMPP + HR generik.
    route.get("/api/xmpp/token", v020::chat_token);
    route.get("/api/xmpp/contacts", v020::chat_contacts);
    route.get("/api/hr/{resource}", v020::hr_list);
    route.post("/api/hr/{resource}", v020::hr_create);
    route.post("/api/hr/{resource}/{id}/approve", v020::hr_decide);
    route.post("/api/hr/{resource}/{id}/reject", v020::hr_decide);
    route.post("/api/hr/{resource}/{id}", v020::hr_update);
    route.post("/api/hr/{resource}/{id}/{action}", v020::hr_action);
    // Workflow persetujuan bertingkat: konfigurasi, instance,
    // tugas saya, delegasi, eskalasi SLA.
    route.get("/api/workflow/definitions", workflow::definitions_list);
    route.put(
        "/api/workflow/definitions/{kind}",
        workflow::definitions_save,
    );
    route.post(
        "/api/workflow/definitions/{kind}",
        workflow::definitions_save,
    );
    route.get("/api/workflow/instances", workflow::instances_list);
    route.get("/api/workflow/my-tasks", workflow::my_tasks);
    route.get("/api/workflow/instance", workflow::instance_get);
    route.get("/api/workflow/delegations", workflow::delegations_list);
    route.post("/api/workflow/delegations", workflow::delegations_create);
    route.post(
        "/api/workflow/delegations/{id}/delete",
        workflow::delegations_delete,
    );
    route.post("/api/workflow/escalate-due", workflow::escalate_due);
}
