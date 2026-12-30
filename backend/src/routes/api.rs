use laravel::prelude::*;
use crate::http::{admin, handlers};

pub fn routes(route: &mut Router) {
    route.get("/api/health", handlers::health);
    route.post("/api/auth/register", handlers::register);
    route.post("/api/auth/login", handlers::login);
    route.post("/api/auth/google", handlers::google_login);
    route.get("/api/me", handlers::me);
    route.get("/api/dashboard", handlers::dashboard);
    route.get("/api/offices", handlers::offices);
    route.get("/api/shifts", handlers::shifts);
    route.post("/api/attendance/check-in", handlers::check_in);
    route.post("/api/attendance/check-out", handlers::check_out);
    route.post("/api/attendance/break-start", handlers::break_start);
    route.post("/api/attendance/break-end", handlers::break_end);
    route.post("/api/face/enroll", handlers::face_enroll);
    route.get("/api/face/status", handlers::face_status);
    route.get("/api/attendance/history", handlers::attendance_history);
    route.post("/api/leave", handlers::create_leave);
    route.get("/api/leave", handlers::list_leave);
    route.post("/api/overtime", handlers::create_overtime);
    route.get("/api/overtime", handlers::list_overtime);
    route.get("/api/payroll", handlers::payroll);
    route.get("/api/reports/monthly", handlers::monthly_report);
    route.get("/api/notifications", handlers::notifications);
    route.post("/api/notifications/read", handlers::read_notifications);

    // API admin (Bearer akun role admin): approval & kelola data.
    route.get("/api/admin/dashboard", admin::api_dashboard);
    route.get("/api/admin/employees", admin::api_employees);
    route.post("/api/admin/employees/{id}", admin::api_update_employee);
    route.post("/api/admin/employees/{id}/reset-device", admin::api_reset_device);
    route.post("/api/admin/employees/{id}/reset-face", admin::api_reset_face);
    route.get("/api/admin/attendance", admin::api_attendance);
    route.get("/api/admin/approvals", admin::api_approvals);
    route.post("/api/admin/leave/{id}/approve", admin::api_approve_leave);
    route.post("/api/admin/leave/{id}/reject", admin::api_reject_leave);
    route.post("/api/admin/overtime/{id}/approve", admin::api_approve_overtime);
    route.post("/api/admin/overtime/{id}/reject", admin::api_reject_overtime);
    route.post("/api/admin/offices", admin::api_create_office);
    route.post("/api/admin/offices/{id}", admin::api_update_office);
    route.post("/api/admin/shifts", admin::api_create_shift);
    route.post("/api/admin/shifts/{id}", admin::api_update_shift);
    route.get("/api/admin/reports/monthly", admin::api_report);
}
