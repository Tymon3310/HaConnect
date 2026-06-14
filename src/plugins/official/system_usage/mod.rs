pub mod metrics;

use crate::plugins::{Plugin, PluginContext};
use crate::error::AppError;
use std::future::Future;
use std::pin::Pin;

use metrics::{setting_bool, get_cpu_usage, get_cpu_power, get_ram_usage, get_disk_usage, get_uptime, get_gpu_metrics, get_cpu_temp, get_gpu_temp};

pub struct SystemUsagePlugin {
    pub device_name: String,
    discovery_published: std::sync::Mutex<bool>,
}

impl SystemUsagePlugin {
    pub fn new(device_name: String) -> Self {
        Self {
            device_name,
            discovery_published: std::sync::Mutex::new(false),
        }
    }
}

impl Plugin for SystemUsagePlugin {
    fn name(&self) -> &str {
        "SystemUsage"
    }

    fn config(&self) -> crate::plugins::PluginConfig {
        crate::plugins::PluginConfig {
            id: "system_usage".to_string(),
            name: "System Usage".to_string(),
            description: "Expose CPU, RAM, disk, and uptime metrics to Home Assistant".to_string(),
            options: vec![
                crate::plugins::PluginOption {
                    key: "expose_cpu".to_string(),
                    label: "CPU Load".to_string(),
                    description: "Expose CPU usage percentage".to_string(),
                    option_type: crate::plugins::PluginOptionType::Boolean,
                },
                crate::plugins::PluginOption {
                    key: "expose_ram".to_string(),
                    label: "RAM Usage".to_string(),
                    description: "Expose RAM usage percentage".to_string(),
                    option_type: crate::plugins::PluginOptionType::Boolean,
                },
                crate::plugins::PluginOption {
                    key: "expose_disk".to_string(),
                    label: "Disk Usage".to_string(),
                    description: "Expose disk usage percentage".to_string(),
                    option_type: crate::plugins::PluginOptionType::Boolean,
                },
                crate::plugins::PluginOption {
                    key: "expose_uptime".to_string(),
                    label: "System Uptime".to_string(),
                    description: "Expose system uptime".to_string(),
                    option_type: crate::plugins::PluginOptionType::Boolean,
                },
            ],
        }
    }

    fn on_init<'a>(&'a self, _ctx: &'a PluginContext) -> Pin<Box<dyn Future<Output = Result<(), AppError>> + Send + 'a>> {
        Box::pin(async move {
            Ok(())
        })
    }

    fn on_tick<'a>(&'a self, ctx: &'a PluginContext) -> Pin<Box<dyn Future<Output = Result<(), AppError>> + Send + 'a>> {
        Box::pin(async move {
            let dev_name = &self.device_name;
            let dev_name_clean = dev_name.replace(|c: char| !c.is_alphanumeric(), "_").to_lowercase();
            let legacy_settings = ctx.config.get_settings();
            let plugin_settings = ctx.config
                .get_plugin_settings()
                .remove("system_usage")
                .unwrap_or_else(|| serde_json::json!({}));
            let expose_cpu = setting_bool(&plugin_settings, "expose_cpu", legacy_settings.expose_cpu);
            let expose_ram = setting_bool(&plugin_settings, "expose_ram", legacy_settings.expose_ram);
            let expose_disk = setting_bool(&plugin_settings, "expose_disk", legacy_settings.expose_disk);
            let expose_uptime = setting_bool(&plugin_settings, "expose_uptime", legacy_settings.expose_uptime);
            let mode = &ctx.config.connection_mode;

            
            let is_mqtt = mode == "mqtt" || mode == "hybrid";
            if is_mqtt {
                let mqtt_ready = ctx.client.mqtt_client.lock().await.is_some();
                let should_publish = mqtt_ready && {
                    let published = self.discovery_published.lock().unwrap();
                    !*published
                };
                if should_publish {
                    println!("[Plugin SystemUsage] MQTT connected. Publishing auto-discovery topics...");
                    
                    let device = serde_json::json!({
                        "identifiers": [format!("haconnect_{}", dev_name_clean)],
                        "name": format!("{} Companion", dev_name),
                        "model": "Linux PC",
                        "manufacturer": "HaConnect"
                    });

                        
                        let cpu_topic = format!("homeassistant/sensor/haconnect_{}_cpu/config", dev_name_clean);
                        let cpu_payload = serde_json::json!({
                            "name": format!("{} CPU Load", dev_name),
                            "state_topic": format!("haconnect/sensor/{}_cpu/state", dev_name_clean),
                            "value_template": "{{ value }}",
                            "unit_of_measurement": "%",
                            "unique_id": format!("haconnect_{}_cpu", dev_name_clean),
                            "device": device
                        });
                        let _ = ctx.client.publish_mqtt(&cpu_topic, &cpu_payload.to_string(), true).await;

                        
                        let ram_topic = format!("homeassistant/sensor/haconnect_{}_ram/config", dev_name_clean);
                        let ram_payload = serde_json::json!({
                            "name": format!("{} RAM Usage", dev_name),
                            "state_topic": format!("haconnect/sensor/{}_ram/state", dev_name_clean),
                            "value_template": "{{ value }}",
                            "unit_of_measurement": "%",
                            "unique_id": format!("haconnect_{}_ram", dev_name_clean),
                            "device": device
                        });
                        let _ = ctx.client.publish_mqtt(&ram_topic, &ram_payload.to_string(), true).await;

                        
                        let disk_topic = format!("homeassistant/sensor/haconnect_{}_disk/config", dev_name_clean);
                        let disk_payload = serde_json::json!({
                            "name": format!("{} Disk Usage", dev_name),
                            "state_topic": format!("haconnect/sensor/{}_disk/state", dev_name_clean),
                            "value_template": "{{ value }}",
                            "unit_of_measurement": "%",
                            "unique_id": format!("haconnect_{}_disk", dev_name_clean),
                            "device": device
                        });
                        let _ = ctx.client.publish_mqtt(&disk_topic, &disk_payload.to_string(), true).await;

                        
                        let uptime_topic = format!("homeassistant/sensor/haconnect_{}_uptime/config", dev_name_clean);
                        let uptime_payload = serde_json::json!({
                            "name": format!("{} Uptime", dev_name),
                            "state_topic": format!("haconnect/sensor/{}_uptime/state", dev_name_clean),
                            "unique_id": format!("haconnect_{}_uptime", dev_name_clean),
                            "device": device
                        });
                        let _ = ctx.client.publish_mqtt(&uptime_topic, &uptime_payload.to_string(), true).await;

                        
                        let cpu_power_topic = format!("homeassistant/sensor/haconnect_{}_cpu_power/config", dev_name_clean);
                        let cpu_power_payload = serde_json::json!({
                            "name": format!("{} CPU Power", dev_name),
                            "state_topic": format!("haconnect/sensor/{}_cpu_power/state", dev_name_clean),
                            "value_template": "{{ value }}",
                            "unit_of_measurement": "W",
                            "unique_id": format!("haconnect_{}_cpu_power", dev_name_clean),
                            "device": device
                        });
                        let _ = ctx.client.publish_mqtt(&cpu_power_topic, &cpu_power_payload.to_string(), true).await;

                        let cpu_temp_topic = format!("homeassistant/sensor/haconnect_{}_cpu_temp/config", dev_name_clean);
                        let cpu_temp_payload = serde_json::json!({
                            "name": format!("{} CPU Temperature", dev_name),
                            "state_topic": format!("haconnect/sensor/{}_cpu_temp/state", dev_name_clean),
                            "value_template": "{{ value }}",
                            "unit_of_measurement": "°C",
                            "device_class": "temperature",
                            "unique_id": format!("haconnect_{}_cpu_temp", dev_name_clean),
                            "device": device
                        });
                        let _ = ctx.client.publish_mqtt(&cpu_temp_topic, &cpu_temp_payload.to_string(), true).await;

                        
                        let gpu_topic = format!("homeassistant/sensor/haconnect_{}_gpu/config", dev_name_clean);
                        let gpu_payload = serde_json::json!({
                            "name": format!("{} GPU Usage", dev_name),
                            "state_topic": format!("haconnect/sensor/{}_gpu/state", dev_name_clean),
                            "value_template": "{{ value }}",
                            "unit_of_measurement": "%",
                            "unique_id": format!("haconnect_{}_gpu", dev_name_clean),
                            "device": device
                        });
                        let _ = ctx.client.publish_mqtt(&gpu_topic, &gpu_payload.to_string(), true).await;

                        
                        let gpu_vram_topic = format!("homeassistant/sensor/haconnect_{}_gpu_vram/config", dev_name_clean);
                        let gpu_vram_payload = serde_json::json!({
                            "name": format!("{} GPU VRAM Usage", dev_name),
                            "state_topic": format!("haconnect/sensor/{}_gpu_vram/state", dev_name_clean),
                            "value_template": "{{ value }}",
                            "unit_of_measurement": "%",
                            "unique_id": format!("haconnect_{}_gpu_vram", dev_name_clean),
                            "device": device
                        });
                        let _ = ctx.client.publish_mqtt(&gpu_vram_topic, &gpu_vram_payload.to_string(), true).await;

                        
                        let gpu_power_topic = format!("homeassistant/sensor/haconnect_{}_gpu_power/config", dev_name_clean);
                        let gpu_power_payload = serde_json::json!({
                            "name": format!("{} GPU Power", dev_name),
                            "state_topic": format!("haconnect/sensor/{}_gpu_power/state", dev_name_clean),
                            "value_template": "{{ value }}",
                            "unit_of_measurement": "W",
                            "unique_id": format!("haconnect_{}_gpu_power", dev_name_clean),
                            "device": device
                        });
                        let _ = ctx.client.publish_mqtt(&gpu_power_topic, &gpu_power_payload.to_string(), true).await;

                        let gpu_temp_topic = format!("homeassistant/sensor/haconnect_{}_gpu_temp/config", dev_name_clean);
                        let gpu_temp_payload = serde_json::json!({
                            "name": format!("{} GPU Temperature", dev_name),
                            "state_topic": format!("haconnect/sensor/{}_gpu_temp/state", dev_name_clean),
                            "value_template": "{{ value }}",
                            "unit_of_measurement": "°C",
                            "device_class": "temperature",
                            "unique_id": format!("haconnect_{}_gpu_temp", dev_name_clean),
                            "device": device
                        });
                        let _ = ctx.client.publish_mqtt(&gpu_temp_topic, &gpu_temp_payload.to_string(), true).await;

                        let mut published = self.discovery_published.lock().unwrap();
                        *published = true;
                    }
            }

            
            let cpu = if expose_cpu {
                let v = get_cpu_usage();
                format!("{:.1}", v)
            } else {
                "0.0".to_string()
            };
            let cpu_val = cpu.parse::<f32>().unwrap_or(0.0);

            let cpu_power = if expose_cpu {
                let v = get_cpu_power();
                v
            } else {
                0.0
            };

            let ram = if expose_ram {
                let v = get_ram_usage();
                v
            } else {
                0.0
            };

            let disk = if expose_disk {
                let v = get_disk_usage();
                v
            } else {
                0.0
            };

            let uptime = if expose_uptime {
                let v = get_uptime();
                v
            } else {
                "Unknown".to_string()
            };

            let (gpu_util, gpu_vram, gpu_power) = if expose_cpu {
                let v = get_gpu_metrics();
                v
            } else {
                (0.0, 0.0, 0.0)
            };
            let cpu_temp = if expose_cpu {
                let v = get_cpu_temp();
                v
            } else {
                0.0
            };
            let gpu_temp = if expose_cpu {
                let v = get_gpu_temp();
                v
            } else {
                0.0
            };

            
            {
                let mut s = ctx.state.lock().unwrap();
                if expose_cpu {
                    s.system_cpu = cpu_val as f32;
                    s.system_cpu_power = cpu_power as f32;
                    s.system_gpu = gpu_util as f32;
                    s.system_gpu_vram = gpu_vram as f32;
                    s.system_gpu_power = gpu_power as f32;
                    s.system_cpu_temp = cpu_temp as f32;
                    s.system_gpu_temp = gpu_temp as f32;
                }
                if expose_ram {
                    s.system_ram = ram as f32;
                }
                if expose_disk {
                    s.system_disk = disk as f32;
                }
                if expose_uptime {
                    s.system_uptime = uptime.clone();
                }
            }
            if let Some(n) = &ctx.update_notify {
                n.notify_waiters();
            }

            
            
            if mode == "api" {
                if expose_cpu {
                    let _ = ctx.client.send_custom_sensor(&format!("{}_cpu_load", dev_name_clean), &cpu).await;
                    let _ = ctx.client.send_custom_sensor(&format!("{}_cpu_power", dev_name_clean), &format!("{:.1}", cpu_power)).await;
                    let _ = ctx.client.send_custom_sensor(&format!("{}_gpu_usage", dev_name_clean), &format!("{:.1}", gpu_util)).await;
                    let _ = ctx.client.send_custom_sensor(&format!("{}_gpu_vram", dev_name_clean), &format!("{:.1}", gpu_vram)).await;
                    let _ = ctx.client.send_custom_sensor(&format!("{}_gpu_power", dev_name_clean), &format!("{:.1}", gpu_power)).await;
                    let _ = ctx.client.send_custom_sensor(&format!("{}_cpu_temp", dev_name_clean), &format!("{:.1}", cpu_temp)).await;
                    let _ = ctx.client.send_custom_sensor(&format!("{}_gpu_temp", dev_name_clean), &format!("{:.1}", gpu_temp)).await;
                }
                if expose_ram {
                    let _ = ctx.client.send_custom_sensor(&format!("{}_ram_usage", dev_name_clean), &format!("{:.1}", ram)).await;
                }
                if expose_disk {
                    let _ = ctx.client.send_custom_sensor(&format!("{}_disk_usage", dev_name_clean), &format!("{:.1}", disk)).await;
                }
                if expose_uptime {
                    let _ = ctx.client.send_custom_sensor(&format!("{}_uptime", dev_name_clean), &uptime).await;
                }
            }

            
            if mode == "mqtt" || mode == "hybrid" {
                if expose_cpu {
                    let _ = ctx.client.publish_mqtt(&format!("haconnect/sensor/{}_cpu/state", dev_name_clean), &cpu, false).await;
                    let _ = ctx.client.publish_mqtt(&format!("haconnect/sensor/{}_cpu_power/state", dev_name_clean), &format!("{:.1}", cpu_power), false).await;
                    let _ = ctx.client.publish_mqtt(&format!("haconnect/sensor/{}_gpu/state", dev_name_clean), &format!("{:.1}", gpu_util), false).await;
                    let _ = ctx.client.publish_mqtt(&format!("haconnect/sensor/{}_gpu_vram/state", dev_name_clean), &format!("{:.1}", gpu_vram), false).await;
                    let _ = ctx.client.publish_mqtt(&format!("haconnect/sensor/{}_gpu_power/state", dev_name_clean), &format!("{:.1}", gpu_power), false).await;
                    let _ = ctx.client.publish_mqtt(&format!("haconnect/sensor/{}_cpu_temp/state", dev_name_clean), &format!("{:.1}", cpu_temp), false).await;
                    let _ = ctx.client.publish_mqtt(&format!("haconnect/sensor/{}_gpu_temp/state", dev_name_clean), &format!("{:.1}", gpu_temp), false).await;
                }
                if expose_ram {
                    let _ = ctx.client.publish_mqtt(&format!("haconnect/sensor/{}_ram/state", dev_name_clean), &format!("{:.1}", ram), false).await;
                }
                if expose_disk {
                    let _ = ctx.client.publish_mqtt(&format!("haconnect/sensor/{}_disk/state", dev_name_clean), &format!("{:.1}", disk), false).await;
                }
                if expose_uptime {
                    let _ = ctx.client.publish_mqtt(&format!("haconnect/sensor/{}_uptime/state", dev_name_clean), &uptime, false).await;
                }
            }


            
            let window_weak = ctx.window_weak.clone();
            let uptime_slint = uptime.clone();
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(w) = window_weak.upgrade() {
                    if expose_cpu {
                        w.set_system_cpu(cpu_val);
                        w.set_system_cpu_power(cpu_power);
                        w.set_system_gpu(gpu_util);
                        w.set_system_gpu_vram(gpu_vram);
                        w.set_system_gpu_power(gpu_power);
                        w.set_system_cpu_temp(cpu_temp);
                        w.set_system_gpu_temp(gpu_temp);
                    }
                    if expose_ram {
                        w.set_system_ram(ram);
                    }
                    if expose_disk {
                        w.set_system_disk(disk);
                    }
                    if expose_uptime {
                        w.set_system_uptime(uptime_slint.into());
                    }
                }
            });

            
            {
                let mut s = ctx.state.lock().unwrap();
                let mut metrics = vec![
                    ("ram_usage", "RAM Usage", format!("{:.1}%", ram)),
                    ("disk_usage", "Disk Space", format!("{:.1}%", disk)),
                    ("uptime", "Host Uptime", uptime.clone()),
                ];
                    if expose_cpu {
                    metrics.push(("cpu_load", "CPU Load", format!("{}%", cpu)));
                    metrics.push(("cpu_power", "CPU Power", format!("{:.1} W", cpu_power)));
                    metrics.push(("gpu_usage", "GPU Usage", format!("{:.1}%", gpu_util)));
                    metrics.push(("gpu_vram", "GPU VRAM", format!("{:.1}%", gpu_vram)));
                    metrics.push(("gpu_power", "GPU Power", format!("{:.1} W", gpu_power)));
                    metrics.push(("cpu_temp", "CPU Temperature", format!("{:.1} °C", cpu_temp)));
                    metrics.push(("gpu_temp", "GPU Temperature", format!("{:.1} °C", gpu_temp)));
                }

                for (suffix, name, state_val) in metrics {
                    let id = format!("sensor.{}_{}", dev_name_clean, suffix);
                    if let Some(existing) = s.entities.iter_mut().find(|e| e.id == id) {
                        existing.state = state_val;
                    } else {
                        s.entities.push(crate::models::Entity {
                            id,
                            name: name.to_string(),
                            state: state_val,
                            entity_type: "sensor".to_string(),
                        });
                    }
                }
            }

            Ok(())
        })
    }
}
