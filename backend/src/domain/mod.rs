//! Domain murni (DDD): aturan bisnis tanpa database/HTTP.
//! Payroll, kalender, otorisasi approval, dan kebijakan jam kerja
//! di sini supaya bisa diuji unit tanpa server.

pub mod approval;
pub mod attendance_policy;
pub mod calendar;
pub mod hr;
pub mod hr_contract;
pub mod payroll;
pub mod rbac;
pub mod workflow;
