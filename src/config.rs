
use crate::error::AppError;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Deserialize, Serialize, Clone, Debug)]
pub struct AppSettings {
    pub tray_entities: Option<Vec<String>>,
    pub pinned_entities: Option<Vec<String>>,
    #[serde(default = "default_true")]
    pub expose_cpu: bool,
    #[serde(default = "default_true")]
    pub expose_ram: bool,
    #[serde(default = "default_true")]
    pub expose_disk: bool,
    #[serde(default = "default_true")]
    pub expose_uptime: bool,
    #[serde(default = "default_true")]
    pub expose_media: bool,
    
    pub plugins: Option<std::collections::HashMap<String, serde_json::Value>>,
}

fn default_true() -> bool {
    true
}

#[derive(Deserialize, Serialize, Clone, Debug)]
pub struct AppConfig {
    pub ha_url: Option<String>,
    pub ha_token: Option<String>,
    pub device_name: String,
    pub last_device_name: Option<String>,
    pub connection_mode: String, 
    pub mqtt_broker: Option<String>,
    pub mqtt_username: Option<String>,
    pub mqtt_password: Option<String>,
    pub settings: Option<AppSettings>,
}

impl AppConfig {
    pub fn load() -> Result<Self, AppError> {
        let config_path = Path::new("config.jsonc");

        if !config_path.exists() {
            return Err(AppError::Config(
                "config.jsonc is missing! Please create it in the project root.".to_string(),
            ));
        }

        let file_content = fs::read_to_string(config_path)
            .map_err(|e| AppError::Config(format!("Failed to read config.jsonc: {}", e)))?;

        let mut parsed_config: AppConfig = json5::from_str(&file_content)
            .map_err(|e| AppError::Config(format!("Malformed JSONC inside config.jsonc: {}", e)))?;

        
        if parsed_config.device_name.is_empty() {
            parsed_config.device_name = hostname::get()
                .map(|h| h.to_string_lossy().to_string())
                .unwrap_or_else(|_| "haconnect".to_string());
            let _ = parsed_config.save();
        }

        
        parsed_config.validate()?;

        Ok(parsed_config)
    }

    
    pub fn validate(&self) -> Result<(), AppError> {
        if self.connection_mode == "api" {
            if self.ha_url.is_none() || self.ha_url.as_deref().unwrap_or("").is_empty() {
                return Err(AppError::Config("ha_url is required when connection_mode is 'api'".to_string()));
            }
            if self.ha_token.is_none() || self.ha_token.as_deref().unwrap_or("").is_empty() {
                return Err(AppError::Config("ha_token is required when connection_mode is 'api'".to_string()));
            }
        } else if self.connection_mode == "mqtt" {
            if self.mqtt_broker.is_none() || self.mqtt_broker.as_deref().unwrap_or("").is_empty() {
                return Err(AppError::Config("mqtt_broker is required when connection_mode is 'mqtt'".to_string()));
            }
        } else if self.connection_mode == "hybrid" {
            if self.ha_url.is_none() || self.ha_url.as_deref().unwrap_or("").is_empty() {
                return Err(AppError::Config("ha_url is required when connection_mode is 'hybrid'".to_string()));
            }
            if self.ha_token.is_none() || self.ha_token.as_deref().unwrap_or("").is_empty() {
                return Err(AppError::Config("ha_token is required when connection_mode is 'hybrid'".to_string()));
            }
            if self.mqtt_broker.is_none() || self.mqtt_broker.as_deref().unwrap_or("").is_empty() {
                return Err(AppError::Config("mqtt_broker is required when connection_mode is 'hybrid'".to_string()));
            }
        } else {
            return Err(AppError::Config(format!("Invalid connection_mode '{}'. Must be 'api', 'mqtt', or 'hybrid'", self.connection_mode)));
        }
        Ok(())
    }

    
    pub fn save(&self) -> Result<(), AppError> {
        let content = serde_json::to_string_pretty(self)
            .map_err(|e| AppError::Serialization(e))?;
        fs::write("config.jsonc", content)
            .map_err(|e| AppError::Config(format!("Failed to write config.jsonc: {}", e)))?;
        Ok(())
    }

    pub fn get_settings(&self) -> AppSettings {
        self.settings.clone().unwrap_or_else(|| AppSettings {
            tray_entities: None,
            pinned_entities: None,
            expose_cpu: true,
            expose_ram: true,
            expose_disk: true,
            expose_uptime: true,
            expose_media: true,
            plugins: None,
        })
    }

    pub fn get_plugin_settings(&self) -> std::collections::HashMap<String, serde_json::Value> {
        let settings = self.get_settings();
        
        
        let mut defaults = std::collections::HashMap::new();
        
        
        let system_usage = serde_json::json!({
            "enabled": settings.expose_cpu || settings.expose_ram || settings.expose_disk || settings.expose_uptime,
            "expose_cpu": settings.expose_cpu,
            "expose_ram": settings.expose_ram,
            "expose_disk": settings.expose_disk,
            "expose_uptime": settings.expose_uptime,
        });
        defaults.insert("system_usage".to_string(), system_usage);
        
        
        defaults.insert("media_player".to_string(), serde_json::json!({
            "enabled": settings.expose_media,
            "enable_play_media": true,
            "publish_album_art": true,
            "ignore_players": "kdeconnect,kde-connect,kde connect",
        }));
        
        
        defaults.insert("system_controls".to_string(), serde_json::json!({
            "enabled": true,
        }));
        
        
        if let Some(user_plugins) = settings.plugins {
            for (plugin_id, user_config) in user_plugins {
                if let Some(default_config) = defaults.get_mut(&plugin_id) {
                    
                    if let (serde_json::Value::Object(default_obj), serde_json::Value::Object(user_obj)) = (default_config, user_config) {
                        for (key, value) in user_obj {
                            default_obj.insert(key, value);
                        }
                    }
                } else {
                    defaults.insert(plugin_id, user_config);
                }
            }
        }
        
        defaults
    }
}
