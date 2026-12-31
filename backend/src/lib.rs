mod app;
pub mod application;
pub mod config;
pub mod domain;
pub mod infrastructure;
pub mod http;
pub mod models;
pub mod repositories;
pub mod routes;
pub mod services;
#[path = "../database/seeders/mod.rs"]
pub mod seeders;
pub use app::{configure, create};
