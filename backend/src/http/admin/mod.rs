//! Panel admin: halaman Inertia React di `/admin` + API admin JSON
//! di `/api/admin/*`. Terpisah kecil: common (data + aksi inti),
//! pages, actions, api.

mod actions;
mod api;
pub(crate) mod common;
mod pages;

pub use actions::{
    approve_attendance, approve_face_change, approve_leave, approve_overtime, approve_registration, approve_shift_swap, create_holiday,
    create_office, create_shift, delete_holiday, delete_office, delete_shift, reject_face_change,
    reject_attendance, reject_leave, reject_overtime, reject_registration, reject_shift_swap, reset_device, reset_face, update_employee_page,
    update_holiday, update_office, update_settings, update_shift,
};
pub use api::{
    api_approve_attendance, api_approve_face_change, api_approve_leave, api_approve_overtime, api_approve_registration, api_approve_shift_swap,
    api_approvals, api_attendance, api_create_office, api_create_shift, api_dashboard,
    api_employees, api_reject_attendance, api_reject_face_change, api_reject_leave, api_reject_overtime, api_reject_registration,
    api_reject_shift_swap, api_report, api_reset_device, api_reset_face, api_update_employee,
    api_update_office, api_update_shift,
};
pub use common::ADMIN_COOKIE;
pub use pages::{
    approvals_page, attendance_page, dashboard_page, employees_page, holidays_page, hr_page, login,
    login_page, logout, offices_page, reports_page, settings_page, shifts_page,
};
