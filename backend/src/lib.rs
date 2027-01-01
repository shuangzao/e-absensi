#![recursion_limit = "256"]

/// Versi backend yang dilaporkan health/system status,
/// mengikuti Cargo.toml.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

mod app;
pub mod application;
pub mod config;
pub mod domain;
pub mod http;
pub mod infrastructure;
pub mod models;
pub mod repositories;
pub mod routes;
#[path = "../database/seeders/mod.rs"]
pub mod seeders;
pub mod services;
pub use app::{configure, create};
