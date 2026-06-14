
use std::fmt;

#[derive(Debug)]
pub enum AppError {
    Config(String),
    Network(reqwest::Error),
    WebSocket(String),
    Serialization(serde_json::Error),
    System(String),
}

impl std::error::Error for AppError {}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AppError::Config(msg) => write!(f, "Configuration Error: {}", msg),
            AppError::Network(err) => write!(f, "Network Error: {}", err),
            AppError::WebSocket(msg) => write!(f, "WebSocket Error: {}", msg),
            AppError::Serialization(err) => write!(f, "Serialization Error: {}", err),
            AppError::System(msg) => write!(f, "System Error: {}", msg),
        }
    }
}

impl From<reqwest::Error> for AppError {
    fn from(err: reqwest::Error) -> Self {
        AppError::Network(err)
    }
}

impl From<serde_json::Error> for AppError {
    fn from(err: serde_json::Error) -> Self {
        AppError::Serialization(err)
    }
}
