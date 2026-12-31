//! Handler HTTP mobile, terpisah kecil per konteks. Logika bisnis
//! ada di domain/application; modul ini hanya adaptasi HTTP.

mod attendance;
mod auth;
pub(crate) mod common;
mod dashboard;
mod face;
mod notifications;
mod profile;
mod reports;
mod requests;

pub(crate) use crate::repositories::attendances::attendance_json;
pub use attendance::{attendance_history, break_end, break_start, check_in, check_out};
pub(crate) use attendance::{
    do_break_end, do_break_start, do_check_in, do_check_out, moment_from_unix,
};
pub use auth::{google_login, health, login, me, offices, register, shifts};
pub(crate) use common::{
    admin_user, auth, body_json, check_device, err_code, issue_token, month_param, month_range,
    office_json, offices_json, query_param, resp, shift_json, shifts_json, unauthorized, user_json,
    user_json_admin, users_json, users_json_admin, with_hsts,
};
pub use dashboard::dashboard;
pub use face::{face_enroll, face_status};
pub(crate) use face::{require_selfie, verify_face, verify_face_strict};
pub use notifications::{
    broadcast_notification, notifications, read_notifications, register_push_token,
    unregister_push_token,
};
pub use profile::{serve_file, update_me, upload_avatar};
pub use reports::{monthly_report, payroll};
pub(crate) use requests::{attachment_from_body, leave_json, overtime_json};
pub use requests::{create_leave, create_overtime, list_leave, list_overtime};
