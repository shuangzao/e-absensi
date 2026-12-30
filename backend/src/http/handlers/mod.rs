//! Handler HTTP mobile, terpisah kecil per konteks. Logika bisnis
//! ada di domain/application; modul ini hanya adaptasi HTTP.

mod attendance;
mod auth;
pub(crate) mod common;
mod dashboard;
mod face;
mod notifications;
pub(crate) mod presenters;
mod reports;
mod requests;

pub use attendance::{attendance_history, break_end, break_start, check_in, check_out};
pub(crate) use attendance::{do_break_end, do_break_start, do_check_in, do_check_out, moment_from_unix};
pub use auth::{google_login, health, login, me, offices, register, shifts};
pub(crate) use common::{
    admin_user, auth, body_json, err_code, issue_token, month_param, office_json, query_param,
    resp, shift_json, unauthorized, user_json,
};
pub use dashboard::dashboard;
pub use face::{face_enroll, face_status};
pub use notifications::{notifications, read_notifications};
pub(crate) use presenters::attendance_json;
pub use reports::{monthly_report, payroll};
pub use requests::{create_leave, create_overtime, list_leave, list_overtime};
pub(crate) use requests::{leave_json, overtime_json};
