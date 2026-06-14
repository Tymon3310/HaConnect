
pub mod error;
pub mod config;
pub mod models;
pub mod client;
pub mod gui;
pub mod tray;
pub mod plugins;
pub mod cli;
pub mod daemon;
pub mod ipc;

pub use error::AppError;
pub use config::AppConfig;
pub use client::HaClient;
