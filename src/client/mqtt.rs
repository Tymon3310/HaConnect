use crate::config::AppConfig;
use crate::models::AppState;
use crate::client::HaClient;
use crate::client::migration::run_mqtt_migration;
use rumqttc::{MqttOptions, AsyncClient, QoS, Event, Packet};
use std::sync::{Arc, Mutex};


pub async fn run_mqtt_loop(
    cfg: AppConfig,
    client_ha: Arc<HaClient>,
    state: Arc<Mutex<AppState>>,
    _window_weak: slint::Weak<crate::gui::AppWindow>,
    _tray_handle: ksni::Handle<crate::tray::HaTray>,
    update_notify: Arc<tokio::sync::Notify>,
) {
    let broker = cfg.mqtt_broker.as_deref().unwrap_or("127.0.0.1:1883");
    let broker_clean = broker.trim_start_matches("mqtt:
    let parts: Vec<&str> = broker_clean.split(':').collect();
    let host = parts[0];
    let port = if parts.len() > 1 {
        parts[1].parse::<u16>().unwrap_or(1883)
    } else {
        1883
    };

    println!("[MQTT] Connecting to broker {}:{}", host, port);
    let mut mqttoptions = MqttOptions::new(format!("haconnect_{}", cfg.device_name), host, port);
    mqttoptions.set_keep_alive(std::time::Duration::from_secs(5));

    if let (Some(u), Some(p)) = (&cfg.mqtt_username, &cfg.mqtt_password) {
        mqttoptions.set_credentials(u, p);
    }

    let (client, mut eventloop) = AsyncClient::new(mqttoptions, 100);

    
    {
        let mut s = state.lock().unwrap();
        s.connection_status = "Connecting...".to_string();
    }
    update_notify.notify_one();

    
    {
        let mut mqtt_lock = client_ha.mqtt_client.lock().await;
        *mqtt_lock = Some(client.clone());
    }

    
    let dev_name_clean = cfg.device_name.replace(|c: char| !c.is_alphanumeric(), "_").to_lowercase();
    let reboot_topic = format!("haconnect/button/{}_reboot/press", dev_name_clean);
    let shutdown_topic = format!("haconnect/button/{}_shutdown/press", dev_name_clean);
    let notify_topic = format!("haconnect/button/{}_notify/press", dev_name_clean);

    let receiver_update_notify = Arc::clone(&update_notify);
    let receiver_client = client.clone();
    let migration_client = client.clone();
    let migration_cfg = cfg.clone();

    
    tokio::spawn(async move {
        if let Some(ref old_name) = migration_cfg.last_device_name {
            if old_name != &migration_cfg.device_name {
                run_mqtt_migration(&migration_client, old_name).await;
            }
        }
        let mut config_to_save = migration_cfg.clone();
        config_to_save.last_device_name = Some(migration_cfg.device_name.clone());
        if let Err(e) = config_to_save.save() {
            eprintln!("[Migration Error] Failed to write last_device_name to config.jsonc: {}", e);
        }
    });

    loop {
        match eventloop.poll().await {
            Ok(notification) => {
                if let Event::Incoming(Packet::ConnAck(_)) = notification {
                    println!("[MQTT] Connected to broker successfully.");
                    {
                        let mut s = state.lock().unwrap();
                        s.connection_status = "Connected".to_string();
                    }
                    receiver_update_notify.notify_one();

                    
                    let _ = receiver_client.subscribe(&reboot_topic, QoS::AtLeastOnce).await;
                    let _ = receiver_client.subscribe(&shutdown_topic, QoS::AtLeastOnce).await;
                    let _ = receiver_client.subscribe(&notify_topic, QoS::AtLeastOnce).await;
                    let _ = receiver_client.subscribe("haconnect/media/+/cmd", QoS::AtLeastOnce).await;
                    let _ = receiver_client.subscribe("haconnect/media/+/volume/set", QoS::AtLeastOnce).await;
                    let _ = receiver_client.subscribe("haconnect/media/+/playmedia", QoS::AtLeastOnce).await;
                    let _ = receiver_client.subscribe("haconnect/notify", QoS::AtLeastOnce).await;
                    
                    let _ = receiver_client.subscribe("haconnect/media/+/play", QoS::AtLeastOnce).await;
                    let _ = receiver_client.subscribe("haconnect/media/+/pause", QoS::AtLeastOnce).await;
                    let _ = receiver_client.subscribe("haconnect/media/+/playpause", QoS::AtLeastOnce).await;
                    let _ = receiver_client.subscribe("haconnect/media/+/next", QoS::AtLeastOnce).await;
                    let _ = receiver_client.subscribe("haconnect/media/+/previous", QoS::AtLeastOnce).await;
                } else if let Event::Incoming(Packet::Publish(publish)) = notification {
                    let topic = publish.topic.clone();
                    if topic == reboot_topic {
                        println!("[MQTT Command] Received Reboot Command!");
                        crate::plugins::official::system_controls::system_reboot();
                    } else if topic == shutdown_topic {
                        println!("[MQTT Command] Received Shutdown Command!");
                        crate::plugins::official::system_controls::system_shutdown();
                    } else if topic == notify_topic {
                        println!("[MQTT Command] Received Notify Command!");
                        let _ = std::process::Command::new("notify-send")
                            .arg("HaConnect")
                            .arg("Test notification from Home Assistant")
                            .status();
                    } else if topic.starts_with("haconnect/media/") && topic.ends_with("/cmd") {
                        let parts: Vec<&str> = topic.split('/').collect();
                        if parts.len() >= 4 {
                            let player_clean = parts[2];
                            let player = resolve_player_name(player_clean);
                            let action = String::from_utf8_lossy(&publish.payload).trim().to_string();
                            println!("[MQTT Media Command] Player '{}' (resolved from '{}') action: '{}'", player, player_clean, action);
                            
                            if action.starts_with("seek:") {
                                if let Ok(pos) = action.strip_prefix("seek:").unwrap_or("").parse::<f32>() {
                                    let pos_us = (pos * 1_000_000.0) as u64;
                                    let _ = std::process::Command::new("playerctl")
                                        .arg("-p")
                                        .arg(&player)
                                        .arg("position")
                                        .arg(pos_us.to_string())
                                        .status();
                                }
                            } else if action == "playpause" {
                                let _ = std::process::Command::new("playerctl")
                                    .arg("-p")
                                    .arg(&player)
                                    .arg("play-pause")
                                    .status();
                            } else {
                                let act_arg = if action == "play-pause" { "play-pause" } else { &action };
                                let _ = std::process::Command::new("playerctl")
                                    .arg("-p")
                                    .arg(&player)
                                    .arg(act_arg)
                                    .status();
                            }
                        }
                    } else if topic.starts_with("haconnect/media/") && topic.ends_with("/volume/set") {
                        let parts: Vec<&str> = topic.split('/').collect();
                        if parts.len() >= 5 {
                            let player_clean = parts[2];
                            let player = resolve_player_name(player_clean);
                            let vol_payload = String::from_utf8_lossy(&publish.payload).trim().to_string();
                            println!("[MQTT Media Volume Command] Player '{}' volume set to: '{}'", player, vol_payload);
                            
                            if let Ok(vol_val) = vol_payload.parse::<f32>() {
                                let _ = std::process::Command::new("playerctl")
                                    .arg("-p")
                                    .arg(&player)
                                    .arg("volume")
                                    .arg(format!("{:.2}", vol_val.clamp(0.0, 1.0)))
                                    .status();
                            }
                            let pc = player_clean.to_string();
                            let po = player.to_string();
                            tokio::spawn(publish_player_state(client_ha.clone(), pc, po));
                        }
                    } else if topic.starts_with("haconnect/media/") && topic.ends_with("/playmedia") {
                        let parts: Vec<&str> = topic.split('/').collect();
                        if parts.len() >= 4 {
                            let player_clean = parts[2];
                            let player = resolve_player_name(player_clean);
                            let media_uri = String::from_utf8_lossy(&publish.payload).trim().to_string();
                            println!("[MQTT Media PlayMedia] Player '{}' play media: '{}'", player, media_uri);
                            
                            if !media_uri.is_empty() {
                                let _ = std::process::Command::new("playerctl")
                                    .arg("-p")
                                    .arg(&player)
                                    .arg("open")
                                    .arg(&media_uri)
                                    .status();
                            }
                        }
                    } else if topic == "haconnect/notify" {
                        let payload = String::from_utf8_lossy(&publish.payload).trim().to_string();
                        if !payload.is_empty() {
                            println!("[MQTT Notify] Sending desktop notification: '{}'", payload);
                            let _ = std::process::Command::new("notify-send")
                                .arg("HaConnect")
                                .arg(&payload)
                                .status();
                        }
                    } else if topic.starts_with("haconnect/media/") {
                        let parts: Vec<&str> = topic.split('/').collect();
                        if parts.len() >= 4 {
                            let player_clean = parts[2];
                            let action = parts[3];
                            let payload = String::from_utf8_lossy(&publish.payload).trim().to_string();
                            let player = resolve_player_name(player_clean);
                            println!("[MQTT Command] Player '{}' action='{}' payload='{}'", player, action, payload);
                            
                            match action {
                                "play" => {
                                    let _ = std::process::Command::new("playerctl").arg("-p").arg(&player).arg("play").status();
                                }
                                "pause" => {
                                    let _ = std::process::Command::new("playerctl").arg("-p").arg(&player).arg("pause").status();
                                }
                                "playpause" => {
                                    let _ = std::process::Command::new("playerctl").arg("-p").arg(&player).arg("play-pause").status();
                                }
                                "next" => {
                                    let _ = std::process::Command::new("playerctl").arg("-p").arg(&player).arg("next").status();
                                }
                                "previous" => {
                                    let _ = std::process::Command::new("playerctl").arg("-p").arg(&player).arg("previous").status();
                                }
                                "volume" => {
                                    if let Ok(vol) = payload.parse::<f32>() {
                                        let _ = std::process::Command::new("playerctl").arg("-p").arg(&player).arg("volume").arg(format!("{:.2}", vol)).status();
                                    }
                                }
                                _ => {}
                            }
                            
                            let pc = player_clean.to_string();
                            let po = player.to_string();
                            tokio::spawn(publish_player_state(client_ha.clone(), pc, po));
                        }
                    }
                }
            }
            Err(e) => {
                eprintln!("[MQTT Error] Connection poll failed: {}. Reconnecting in 5s...", e);
                {
                    let mut s = state.lock().unwrap();
                    s.connection_status = "Offline".to_string();
                }
                receiver_update_notify.notify_one();
                
                
                {
                    let mut mqtt_lock = client_ha.mqtt_client.lock().await;
                    *mqtt_lock = None;
                }
                
                tokio::time::sleep(tokio::time::Duration::from_secs(5)).await;
            }
        }
    }
}

async fn publish_player_state(client: Arc<HaClient>, player_clean: String, player_orig: String) {
    let (status, title, artist, album, _art_url, volume, position, duration) = 
        crate::plugins::official::media_player::get_player_metadata(&player_orig).await;
    
    let _ = client.publish_mqtt(&format!("haconnect/media/{}/state", player_clean), &status.to_lowercase(), false).await;
    let _ = client.publish_mqtt(&format!("haconnect/media/{}/title", player_clean), &title, false).await;
    let _ = client.publish_mqtt(&format!("haconnect/media/{}/artist", player_clean), &artist, false).await;
    let _ = client.publish_mqtt(&format!("haconnect/media/{}/album", player_clean), &album, false).await;
    let _ = client.publish_mqtt(&format!("haconnect/media/{}/volume", player_clean), &format!("{:.2}", volume.clamp(0.0, 1.0)), false).await;
    let _ = client.publish_mqtt(&format!("haconnect/media/{}/position", player_clean), &format!("{}", position.max(0.0).round() as i64), false).await;
    let _ = client.publish_mqtt(&format!("haconnect/media/{}/duration", player_clean), &format!("{}", duration.max(0.0).round() as i64), false).await;
}

fn resolve_player_name(player_clean: &str) -> String {
    if let Ok(output) = std::process::Command::new("playerctl").arg("-l").output() {
        let list = String::from_utf8_lossy(&output.stdout);
        for line in list.lines() {
            let orig = line.trim();
            if !orig.is_empty() {
                let cleaned = orig.replace(|c: char| !c.is_alphanumeric(), "_").to_lowercase();
                if cleaned == player_clean {
                    return orig.to_string();
                }
            }
        }
    }
    player_clean.to_string()
}
