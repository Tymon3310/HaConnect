
use crate::plugins::{Plugin, PluginContext};
use crate::error::AppError;
use std::future::Future;
use std::pin::Pin;
use std::process::Command;
use std::sync::Mutex;

pub fn system_reboot() {
    println!("[SystemControls] Dispatching reboot...");
    let _ = Command::new("systemctl").arg("reboot").status();
}

pub fn system_shutdown() {
    println!("[SystemControls] Dispatching shutdown...");
    let _ = Command::new("systemctl").arg("poweroff").status();
}

pub struct SystemControlsPlugin {
    discovery_published: Mutex<bool>,
}

impl SystemControlsPlugin {
    pub fn new() -> Self {
        Self {
            discovery_published: Mutex::new(false),
        }
    }
}

impl Plugin for SystemControlsPlugin {
    fn name(&self) -> &str {
        "SystemControls"
    }

    fn config(&self) -> crate::plugins::PluginConfig {
        crate::plugins::PluginConfig {
            id: "system_controls".to_string(),
            name: "System Controls".to_string(),
            description: "Expose system control buttons (reboot, poweroff) to Home Assistant".to_string(),
            options: vec![],
        }
    }

    fn on_init<'a>(&'a self, _ctx: &'a PluginContext) -> Pin<Box<dyn Future<Output = Result<(), AppError>> + Send + 'a>> {
        Box::pin(async move {
            Ok(())
        })
    }

    fn on_tick<'a>(&'a self, ctx: &'a PluginContext) -> Pin<Box<dyn Future<Output = Result<(), AppError>> + Send + 'a>> {
        Box::pin(async move {
            let dev_name = &ctx.config.device_name;
            let dev_name_clean = dev_name.replace(|c: char| !c.is_alphanumeric(), "_").to_lowercase();
            let mode = &ctx.config.connection_mode;

            
            if mode == "mqtt" || mode == "hybrid" {
                let mqtt_ready = ctx.client.mqtt_client.lock().await.is_some();
                let should_publish = mqtt_ready && {
                    let published = self.discovery_published.lock().unwrap();
                    !*published
                };
                if should_publish {
                    println!("[Plugin SystemControls] MQTT connected. Publishing auto-discovery topics...");
                    
                    let device = serde_json::json!({
                        "identifiers": [format!("haconnect_{}", dev_name_clean)],
                        "name": format!("{} Companion", dev_name),
                        "model": "Linux PC",
                        "manufacturer": "HaConnect"
                    });

                        let reboot_topic = format!("homeassistant/button/haconnect_{}_reboot/config", dev_name_clean);
                        let reboot_payload = serde_json::json!({
                            "name": format!("{} Reboot Host", dev_name),
                            "command_topic": format!("haconnect/button/{}_reboot/press", dev_name_clean),
                            "unique_id": format!("haconnect_{}_reboot", dev_name_clean),
                            "device": device
                        });
                        let _ = ctx.client.publish_mqtt(&reboot_topic, &reboot_payload.to_string(), true).await;

                        let shutdown_topic = format!("homeassistant/button/haconnect_{}_shutdown/config", dev_name_clean);
                        let shutdown_payload = serde_json::json!({
                            "name": format!("{} Shutdown Host", dev_name),
                            "command_topic": format!("haconnect/button/{}_shutdown/press", dev_name_clean),
                            "unique_id": format!("haconnect_{}_shutdown", dev_name_clean),
                            "device": device
                        });
                        let _ = ctx.client.publish_mqtt(&shutdown_topic, &shutdown_payload.to_string(), true).await;

                        let notify_topic = format!("homeassistant/button/haconnect_{}_notify/config", dev_name_clean);
                        let notify_payload = serde_json::json!({
                            "name": format!("{} Send Notification", dev_name),
                            "command_topic": format!("haconnect/button/{}_notify/press", dev_name_clean),
                            "unique_id": format!("haconnect_{}_notify", dev_name_clean),
                            "device": device
                        });
                        let _ = ctx.client.publish_mqtt(&notify_topic, &notify_payload.to_string(), true).await;

                        let mut published = self.discovery_published.lock().unwrap();
                        *published = true;
                    }
            }

            Ok(())
        })
    }
}
