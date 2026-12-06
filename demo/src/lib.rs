pub mod admin;
mod app;
mod config;
pub mod http;
pub mod models;
pub mod notifications;
pub mod plugins;
pub mod routes;
#[path = "../database/seeders/mod.rs"]
pub mod seeders;
pub mod support;
pub mod testing;
pub mod workspace;

pub use app::{configure, create};
