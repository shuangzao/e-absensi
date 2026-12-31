//! Handler HTTP mobile, terpisah kecil per konteks. Logika bisnis
//! ada di domain/application; modul ini hanya adaptasi HTTP.

mod attendance;
mod auth;
pub(crate) mod common;
mod dashboard;
mod face;
mod notifications;
mod profile;
pub(crate) mod presenters;
mod reports;
mod requests;

pub use attendance::{attendance_history, break_end, break_start, check_in, check_out};
pub(crate) use attendance::{do_break_end, do_break_start, do_check_in, do_check_out, moment_from_unix};
pub use auth::{google_login, health, login, me, offices, register, shifts};
pub(crate) use common::{
    admin_user, auth, body_json, err_code, issue_token, month_param, month_range, office_json,
    offices_json, query_param, resp, shift_json, shifts_json, unauthorized, user_json, users_json,
};
pub use profile::{serve_file, update_me, upload_avatar};
pub use dashboard::dashboard;
pub use face::{face_enroll, face_status};
pub use notifications::{
    broadcast_notification, notifications, read_notifications, register_push_token,
    unregister_push_token,
};
pub(crate) use presenters::{attendance_json, attendances_json};
pub use reports::{monthly_report, payroll};
pub use requests::{create_leave, create_overtime, list_leave, list_overtime};
pub(crate) use requests::{leave_json, leaves_json, overtime_json, overtimes_json};
