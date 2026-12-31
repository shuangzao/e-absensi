use laravel::prelude::*;

use crate::http::admin;

/// Panel admin Inertia React. Rute web = sesi + CSRF framework;
/// otorisasi admin dicek di tiap handler (cookie token role admin).
pub fn routes(route: &mut Router) {
    route.get("/admin/login", admin::login_page);
    route.post("/admin/login", admin::login);
    route.post("/admin/logout", admin::logout);

    route.get("/admin", admin::dashboard_page);
    route.get("/admin/employees", admin::employees_page);
    route.get("/admin/attendance", admin::attendance_page);
    route.get("/admin/approvals", admin::approvals_page);
    route.get("/admin/offices", admin::offices_page);
    route.get("/admin/shifts", admin::shifts_page);
    route.get("/admin/reports", admin::reports_page);
    route.get("/admin/holidays", admin::holidays_page);
    route.get("/admin/settings", admin::settings_page);
    route.get("/admin/hr/{slug}", admin::hr_page);

    route.post("/admin/approvals/attendance/{id}/approve", admin::approve_attendance);
    route.post("/admin/approvals/attendance/{id}/reject", admin::reject_attendance);
    route.post("/admin/approvals/leave/{id}/approve", admin::approve_leave);
    route.post("/admin/approvals/leave/{id}/reject", admin::reject_leave);
    route.post("/admin/approvals/overtime/{id}/approve", admin::approve_overtime);
    route.post("/admin/approvals/overtime/{id}/reject", admin::reject_overtime);
    route.post("/admin/approvals/shift-swap/{id}/approve", admin::approve_shift_swap);
    route.post("/admin/approvals/shift-swap/{id}/reject", admin::reject_shift_swap);
    route.post("/admin/approvals/face-change/{id}/approve", admin::approve_face_change);
    route.post("/admin/approvals/face-change/{id}/reject", admin::reject_face_change);

    route.post("/admin/holidays", admin::create_holiday);
    route.post("/admin/holidays/{id}", admin::update_holiday);
    route.post("/admin/holidays/{id}/delete", admin::delete_holiday);
    route.post("/admin/settings", admin::update_settings);

    route.post("/admin/offices", admin::create_office);
    route.post("/admin/offices/{id}", admin::update_office);
    route.post("/admin/offices/{id}/delete", admin::delete_office);

    route.post("/admin/shifts", admin::create_shift);
    route.post("/admin/shifts/{id}", admin::update_shift);
    route.post("/admin/shifts/{id}/delete", admin::delete_shift);

    route.post("/admin/employees/{id}", admin::update_employee_page);
    route.post("/admin/employees/{id}/approve-registration", admin::approve_registration);
    route.post("/admin/employees/{id}/reject-registration", admin::reject_registration);
    route.post("/admin/employees/{id}/reset-device", admin::reset_device);
    route.post("/admin/employees/{id}/reset-face", admin::reset_face);

    // Pintu masuk root port khusus: langsung ke panel admin.
    route.get("/", async || Redirect::to("/admin"));
}
