use laravel::prelude::*;
use crate::http::{admin, approvals, handlers, holidays, reports, settings, shift_swaps, sync};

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
    route.post("/api/admin/notifications/broadcast", handlers::broadcast_notification);
    // Token push FCM perangkat (auth): daftar saat login/rotasi,
    // lepas saat logout. DELETE alias untuk klien yang mendukungnya.
    route.post("/api/push-token", handlers::register_push_token);
    route.post("/api/push-token/unregister", handlers::unregister_push_token);
    route.delete("/api/push-token", handlers::unregister_push_token);

    // API admin (Bearer akun role admin): approval & kelola data.
    route.get("/api/admin/dashboard", admin::api_dashboard);
    route.get("/api/admin/employees", admin::api_employees);
    route.post("/api/admin/employees/{id}", admin::api_update_employee);
    route.post("/api/admin/employees/{id}/approve-registration", admin::api_approve_registration);
    route.post("/api/admin/employees/{id}/reject-registration", admin::api_reject_registration);
    route.post("/api/admin/employees/{id}/reset-device", admin::api_reset_device);
    route.post("/api/admin/employees/{id}/reset-face", admin::api_reset_face);
    route.get("/api/admin/attendance", admin::api_attendance);
    route.get("/api/admin/approvals", admin::api_approvals);
    route.post("/api/admin/attendance/{id}/approve", admin::api_approve_attendance);
    route.post("/api/admin/attendance/{id}/reject", admin::api_reject_attendance);
    route.post("/api/admin/leave/{id}/approve", admin::api_approve_leave);
    route.post("/api/admin/leave/{id}/reject", admin::api_reject_leave);
    route.post("/api/admin/overtime/{id}/approve", admin::api_approve_overtime);
    route.post("/api/admin/overtime/{id}/reject", admin::api_reject_overtime);
    route.post("/api/admin/shift-swap/{id}/approve", admin::api_approve_shift_swap);
    route.post("/api/admin/shift-swap/{id}/reject", admin::api_reject_shift_swap);
    route.post("/api/admin/face-change/{id}/approve", admin::api_approve_face_change);
    route.post("/api/admin/face-change/{id}/reject", admin::api_reject_face_change);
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
}
