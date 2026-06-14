pub mod mqtt;
pub mod migration;

pub use mqtt::run_mqtt_loop;

use crate::error::AppError;
use crate::models::HaStateResponse;
use reqwest::header::{HeaderMap, HeaderValue, AUTHORIZATION, CONTENT_TYPE};
use rumqttc::AsyncClient;
use serde::Serialize;
use std::sync::Arc;

#[derive(Serialize)]
struct SensorPayload {
    state: String,
}

#[derive(Serialize)]
struct TogglePayload {
    entity_id: String,
}

pub struct HaClient {
    pub url: std::sync::Mutex<String>,
    pub token: std::sync::Mutex<String>,
    client: reqwest::Client,
    pub mqtt_client: Arc<tokio::sync::Mutex<Option<AsyncClient>>>,
}

impl HaClient {
    pub fn new(url: &str, token: &str) -> Self {
        Self {
            url: std::sync::Mutex::new(url.to_string()),
            token: std::sync::Mutex::new(token.to_string()),
            client: reqwest::Client::new(),
            mqtt_client: Arc::new(tokio::sync::Mutex::new(None)),
        }
    }

    pub async fn publish_mqtt(&self, topic: &str, payload: &str, retain: bool) -> Result<(), AppError> {
        let client_opt = {
            let lock = self.mqtt_client.lock().await;
            lock.clone()
        };
        if let Some(mqtt) = client_opt {
            let topic = topic.to_string();
            let payload = payload.to_string();
            tokio::spawn(async move {
                let _ = mqtt.publish(topic, rumqttc::QoS::AtLeastOnce, retain, payload.into_bytes()).await;
            });
        }
        Ok(())
    }

    pub fn get_url(&self) -> String {
        self.url.lock().unwrap().clone()
    }

    pub fn get_token(&self) -> String {
        self.token.lock().unwrap().clone()
    }

    pub fn update_credentials(&self, url: &str, token: &str) {
        *self.url.lock().unwrap() = url.to_string();
        *self.token.lock().unwrap() = token.to_string();
    }

    
    pub fn get_ws_url(&self) -> String {
        let url = self.url.lock().unwrap().clone();
        let ws_base = url
            .replace("http://", "ws://")
            .replace("https://", "wss://");
        format!("{}/api/websocket", ws_base)
    }

    
    pub async fn post_toggle(&self, entity_id: &str) -> Result<(), AppError> {
        let url = self.url.lock().unwrap().clone();
        let token = self.token.lock().unwrap().clone();
        let domain_service = if entity_id.starts_with("scene.") {
            "scene/turn_on"
        } else {
            "homeassistant/toggle"
        };
        let endpoint = format!("{}/api/services/{}", url, domain_service);

        let mut headers = HeaderMap::new();
        let auth_val = format!("Bearer {}", token);
        headers.insert(AUTHORIZATION, HeaderValue::from_str(&auth_val).unwrap());
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));

        let payload = TogglePayload {
            entity_id: entity_id.to_string(),
        };

        let response = self.client.post(&endpoint)
            .headers(headers)
            .json(&payload)
            .send()
            .await?;

        if !response.status().is_success() {
            return Err(AppError::WebSocket(format!(
                "HA service {} failed with status: {}",
                domain_service,
                response.status()
            )));
        }

        Ok(())
    }

    
    pub async fn send_custom_sensor(&self, sensor_name: &str, value: &str) -> Result<(), AppError> {
        let url = self.url.lock().unwrap().clone();
        let token = self.token.lock().unwrap().clone();
        let endpoint = format!("{}/api/states/sensor.{}", url, sensor_name);
        
        let mut headers = HeaderMap::new();
        let auth_val = format!("Bearer {}", token);
        headers.insert(AUTHORIZATION, HeaderValue::from_str(&auth_val).unwrap());
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));

        let payload = SensorPayload {
            state: value.to_string(),
        };

        let response = self.client.post(&endpoint)
            .headers(headers)
            .json(&payload)
            .send()
            .await?;

        if !response.status().is_success() {
            return Err(AppError::WebSocket(format!(
                "HA update sensor state failed with status: {}",
                response.status()
            )));
        }

        Ok(())
    }

    
    pub async fn send_notification(&self, title: &str, message: &str) -> Result<(), AppError> {
        let url = self.url.lock().unwrap().clone();
        let token = self.token.lock().unwrap().clone();
        let endpoint = format!("{}/api/services/notify/notify", url);

        let mut headers = HeaderMap::new();
        let auth_val = format!("Bearer {}", token);
        headers.insert(AUTHORIZATION, HeaderValue::from_str(&auth_val).unwrap());
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));

        let payload = serde_json::json!({
            "title": title,
            "message": message,
        });

        let response = self.client.post(&endpoint)
            .headers(headers)
            .json(&payload)
            .send()
            .await?;

        if !response.status().is_success() {
            return Err(AppError::WebSocket(format!(
                "HA notification failed with status: {}",
                response.status()
            )));
        }

        Ok(())
    }

    
    pub async fn fetch_entities(&self) -> Result<Vec<HaStateResponse>, AppError> {
        let url = self.url.lock().unwrap().clone();
        let token = self.token.lock().unwrap().clone();
        let endpoint = format!("{}/api/states", url);

        let mut headers = HeaderMap::new();
        let auth_val = format!("Bearer {}", token);
        headers.insert(AUTHORIZATION, HeaderValue::from_str(&auth_val).unwrap());

        let response = self.client.get(&endpoint)
            .headers(headers)
            .send()
            .await?;

        if response.status().is_success() {
            let states: Vec<HaStateResponse> = response.json().await?;
            Ok(states)
        } else {
            Err(AppError::Network(response.error_for_status().unwrap_err()))
        }
    }
}
