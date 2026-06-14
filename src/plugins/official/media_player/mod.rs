use crate::plugins::{Plugin, PluginContext};
use crate::error::AppError;
use crate::models::MediaPlayerState;
use std::future::Future;
use std::pin::Pin;
use std::sync::Mutex;
use std::collections::HashSet;

pub mod art;
pub mod metadata;

pub use metadata::get_player_metadata;

pub struct MediaPlayerPlugin {
    pub registered_players: Mutex<HashSet<String>>,
}

impl MediaPlayerPlugin {
    pub fn new() -> Self {
        Self {
            registered_players: Mutex::new(HashSet::new()),
        }
    }
}

impl Default for MediaPlayerPlugin {
    fn default() -> Self {
        Self::new()
    }
}

pub fn clean_player_name(player: &str) -> String {
    player.replace(|c: char| !c.is_alphanumeric(), "_").to_lowercase()
}

fn should_ignore_player(player: &str, ignore_players: &str) -> bool {
    let player_lower = player.to_lowercase();
    let player_clean = clean_player_name(player);
    ignore_players
        .split(',')
        .map(|entry| entry.trim().to_lowercase())
        .filter(|entry| !entry.is_empty())
        .any(|entry| {
            let entry_clean = entry.replace('-', "_");
            player_lower.contains(&entry) 
                || player_clean.contains(&entry_clean)
                || player_lower.replace(' ', "").contains(&entry.replace(' ', ""))
        })
}

impl Plugin for MediaPlayerPlugin {
    fn name(&self) -> &str {
        "MediaPlayer"
    }

    fn config(&self) -> crate::plugins::PluginConfig {
        crate::plugins::PluginConfig {
            id: "media_player".to_string(),
            name: "Media Player (MPRIS)".to_string(),
            description: "Expose media player controls and metadata to Home Assistant".to_string(),
            options: vec![
                crate::plugins::PluginOption {
                    key: "enable_play_media".to_string(),
                    label: "Play media commands".to_string(),
                    description: "Expose command_playmedia_topic for Home Assistant media playback".to_string(),
                    option_type: crate::plugins::PluginOptionType::Boolean,
                },
                crate::plugins::PluginOption {
                    key: "publish_album_art".to_string(),
                    label: "Publish album art".to_string(),
                    description: "Publish album art through MQTT".to_string(),
                    option_type: crate::plugins::PluginOptionType::Boolean,
                },
                crate::plugins::PluginOption {
                    key: "ignore_players".to_string(),
                    label: "Ignored players".to_string(),
                    description: "Comma-separated MPRIS player name fragments to hide".to_string(),
                    option_type: crate::plugins::PluginOptionType::String,
                },
            ],
        }
    }

    fn on_init<'a>(&'a self, ctx: &'a PluginContext) -> Pin<Box<dyn Future<Output = Result<(), AppError>> + Send + 'a>> {
        Box::pin(async move {
            
            let mode = &ctx.config.connection_mode;
            let is_mqtt = mode == "mqtt" || mode == "hybrid";
            if is_mqtt {
                let dev_name_clean = ctx.config.device_name.replace(|c: char| !c.is_alphanumeric(), "_").to_lowercase();
                let common_players = vec!["spotify", "firefox", "chrome", "vlc", "mpv", "audacious", "rhythmbox", "clementine", "kdeconnect"];
                for player in &common_players {
                    for stale_topic in [
                        format!("homeassistant/sensor/haconnect_{}_media_{}_state/config", dev_name_clean, player),
                        format!("homeassistant/sensor/haconnect_{}_media_{}_title/config", dev_name_clean, player),
                        format!("homeassistant/sensor/haconnect_{}_media_{}_artist/config", dev_name_clean, player),
                        format!("homeassistant/button/haconnect_{}_media_{}_play_pause/config", dev_name_clean, player),
                        format!("homeassistant/button/haconnect_{}_media_{}_next/config", dev_name_clean, player),
                        format!("homeassistant/button/haconnect_{}_media_{}_previous/config", dev_name_clean, player),
                    ] {
                        let _ = ctx.client.publish_mqtt(&stale_topic, "", true).await;
                    }
                }
            }
            Ok(())
        })
    }

    fn on_tick<'a>(&'a self, ctx: &'a PluginContext) -> Pin<Box<dyn Future<Output = Result<(), AppError>> + Send + 'a>> {
        Box::pin(async move {
            let settings = ctx.config.get_settings();
            let plugin_settings = ctx.config
                .get_plugin_settings()
                .remove("media_player")
                .unwrap_or_else(|| serde_json::json!({ "enabled": settings.expose_media }));
            if !plugin_settings.get("enabled").and_then(|v| v.as_bool()).unwrap_or(settings.expose_media) {
                return Ok(());
            }
            let enable_play_media = plugin_settings
                .get("enable_play_media")
                .and_then(|v| v.as_bool())
                .unwrap_or(true);
            let publish_album_art = plugin_settings
                .get("publish_album_art")
                .and_then(|v| v.as_bool())
                .unwrap_or(true);
            let ignore_players = plugin_settings
                .get("ignore_players")
                .and_then(|v| v.as_str())
                .unwrap_or("kdeconnect,kde-connect,kde connect");

            let mode = &ctx.config.connection_mode;
            let is_mqtt = mode == "mqtt" || mode == "hybrid";

            
            let list_out = tokio::process::Command::new("playerctl")
                .arg("-l")
                .output()
                .await;
            
            let mut active_players = Vec::new();
            if let Ok(o) = list_out {
                let stdout = String::from_utf8_lossy(&o.stdout);
                for line in stdout.lines() {
                    let player = line.trim().to_string();
                    if !player.is_empty() && !should_ignore_player(&player, ignore_players) {
                        active_players.push(player);
                    }
                }
            }

            
            if is_mqtt {
                let mqtt_ready = ctx.client.mqtt_client.lock().await.is_some();
                for player in &active_players {
                    let player_clean = clean_player_name(player);
                    
                    
                    if !mqtt_ready {
                        continue;
                    }

                    
                    let is_new = {
                        let mut registered = self.registered_players.lock().unwrap();
                        if !registered.contains(&player_clean) {
                            registered.insert(player_clean.clone());
                            true
                        } else {
                            false
                        }
                    };

                    if is_new {
                        let dev_name = &ctx.config.device_name;
                        let dev_name_clean = dev_name.replace(|c: char| !c.is_alphanumeric(), "_").to_lowercase();
                        println!("[Media Discovery] Registering native media player '{}' for device '{}'...", player, dev_name_clean);

                        
                        let device = serde_json::json!({
                            "identifiers": [format!("haconnect_{}", dev_name_clean)],
                            "name": format!("{} Companion", dev_name),
                            "model": "Linux PC",
                            "manufacturer": "HaConnect"
                        });

                        let base_topic = format!("haconnect/media/{}", player_clean);
                        let state_topic = format!("{}/state", base_topic);
                        let availability_topic = format!("haconnect/media/{}/availability", player_clean);

                        let mut media_conf = serde_json::json!({
                            "name": format!("Media Player - {}", player),
                            "unique_id": format!("haconnect_{}_media_{}", dev_name_clean, player_clean),
                            "state_state_topic": state_topic,
                            "state_title_topic": format!("{}/title", base_topic),
                            "state_artist_topic": format!("{}/artist", base_topic),
                            "state_album_topic": format!("{}/album", base_topic),
                            "state_duration_topic": format!("{}/duration", base_topic),
                            "state_position_topic": format!("{}/position", base_topic),
                            "state_volume_topic": format!("{}/volume", base_topic),
                            "state_albumart_topic": format!("{}/albumart", base_topic),
                            "state_mediatype_topic": format!("{}/mediatype", base_topic),
                            "command_volume_topic": format!("{}/volume/set", base_topic),
                            "command_play_topic": format!("{}/play", base_topic),
                            "command_play_payload": "play",
                            "command_pause_topic": format!("{}/pause", base_topic),
                            "command_pause_payload": "pause",
                            "command_playpause_topic": format!("{}/playpause", base_topic),
                            "command_playpause_payload": "playpause",
                            "command_next_topic": format!("{}/next", base_topic),
                            "command_next_payload": "next",
                            "command_previous_topic": format!("{}/previous", base_topic),
                            "command_previous_payload": "previous",
                            "availability": {
                                "topic": availability_topic,
                                "payload_available": "online",
                                "payload_not_available": "offline"
                            },
                            "availability_topic": availability_topic,
                            "payload_available": "online",
                            "payload_not_available": "offline",
                            "device": device
                        });
                        if enable_play_media {
                            media_conf["command_playmedia_topic"] = serde_json::json!(format!("{}/playmedia", base_topic));
                        }

                        let _ = ctx.client.publish_mqtt(
                            &format!("homeassistant/media_player/haconnect_{}_media_{}/config", dev_name_clean, player_clean),
                            &media_conf.to_string(),
                            true
                        ).await;

                        for stale_topic in [
                            format!("homeassistant/sensor/haconnect_{}_media_{}_state/config", dev_name_clean, player_clean),
                            format!("homeassistant/sensor/haconnect_{}_media_{}_title/config", dev_name_clean, player_clean),
                            format!("homeassistant/sensor/haconnect_{}_media_{}_artist/config", dev_name_clean, player_clean),
                            format!("homeassistant/button/haconnect_{}_media_{}_play_pause/config", dev_name_clean, player_clean),
                            format!("homeassistant/button/haconnect_{}_media_{}_next/config", dev_name_clean, player_clean),
                            format!("homeassistant/button/haconnect_{}_media_{}_previous/config", dev_name_clean, player_clean),
                        ] {
                            let _ = ctx.client.publish_mqtt(&stale_topic, "", true).await;
                        }

                        let _ = ctx.client.publish_mqtt(&availability_topic, "online", true).await;
                    }
                }
            }

            
            let registered = {
                let r = self.registered_players.lock().unwrap();
                r.clone()
            };

            let selected = {
                let mut s = ctx.state.lock().unwrap();
                if s.selected_media_player.is_empty() || !active_players.iter().any(|p| p == &s.selected_media_player) {
                    s.selected_media_player = active_players.first().cloned().unwrap_or_default();
                }
                s.selected_media_player.clone()
            };

            if active_players.is_empty() {
                {
                    let mut s = ctx.state.lock().unwrap();
                    s.selected_media_player.clear();
                    s.media_status = "Stopped".to_string();
                    s.media_title = "No Media Active".to_string();
                    s.media_artist.clear();
                    s.media_album.clear();
                    s.media_volume = 0.0;
                    s.media_position = 0.0;
                    s.media_duration = 0.0;
                    s.media_active_players.clear();
                    s.media_players.clear();
                }
                if let Some(n) = &ctx.update_notify {
                    n.notify_waiters();
                }
                
                for player_clean in &registered {
                    if is_mqtt {
                        let _ = ctx.client.publish_mqtt(&format!("haconnect/media/{}/state", player_clean), "off", false).await;
                        let _ = ctx.client.publish_mqtt(&format!("haconnect/media/{}/availability", player_clean), "offline", false).await;
                    }
                }
            } else {
                let mut player_states = Vec::new();
                for player in &active_players {
                    let (status, title, artist, album, art_url, volume, position, duration) = metadata::get_player_metadata(player).await;
                    let player_clean = clean_player_name(player);
                    let cover_art_path = art::download_art(&art_url, player)
                        .await
                        .map(|path| path.to_string_lossy().to_string())
                        .unwrap_or_default();

                    player_states.push(MediaPlayerState {
                        player: player.clone(),
                        status,
                        title,
                        artist,
                        album,
                        volume,
                        position,
                        duration,
                        cover_art_path,
                    });
                }

                
                for player_clean in &registered {
                    if !player_states.iter().any(|p| clean_player_name(&p.player) == player_clean.as_str()) {
                        if is_mqtt {
                            let _ = ctx.client.publish_mqtt(&format!("haconnect/media/{}/state", player_clean), "off", false).await;
                            let _ = ctx.client.publish_mqtt(&format!("haconnect/media/{}/availability", player_clean), "offline", false).await;
                        }
                    }
                }

                let selected_state = player_states
                    .iter()
                    .find(|p| p.player == selected)
                    .cloned()
                    .unwrap_or_else(|| player_states[0].clone());

                
                let mqtt_data: Vec<(String, String, String, String, String, f32, f32, f32, String)> = player_states.iter()
                    .map(|ps| {
                        let pc = clean_player_name(&ps.player);
                        (pc, ps.status.clone(), ps.title.clone(), ps.artist.clone(), ps.album.clone(), ps.volume, ps.position, ps.duration, ps.cover_art_path.clone())
                    })
                    .collect();

                
                {
                    let mut s = ctx.state.lock().unwrap();
                    s.media_status = selected_state.status.clone();
                    s.media_title = selected_state.title.clone();
                    s.media_artist = selected_state.artist.clone();
                    s.media_album = selected_state.album.clone();
                    s.media_volume = selected_state.volume;
                    s.media_position = selected_state.position;
                    s.media_duration = selected_state.duration;
                    s.media_active_players = active_players.clone();
                    s.media_players = player_states;
                }

                
                if let Some(n) = &ctx.update_notify {
                    n.notify_waiters();
                }

                
                if is_mqtt {
                    for (player_clean, status, title, artist, album, volume, position, duration, cover_art_path) in &mqtt_data {
                        let _ = ctx.client.publish_mqtt(&format!("haconnect/media/{}/availability", player_clean), "online", false).await;
                        let _ = ctx.client.publish_mqtt(&format!("haconnect/media/{}/state", player_clean), &status.to_lowercase(), false).await;
                        let _ = ctx.client.publish_mqtt(&format!("haconnect/media/{}/title", player_clean), title, false).await;
                        let _ = ctx.client.publish_mqtt(&format!("haconnect/media/{}/artist", player_clean), artist, false).await;
                        let _ = ctx.client.publish_mqtt(&format!("haconnect/media/{}/album", player_clean), album, false).await;
                        let _ = ctx.client.publish_mqtt(&format!("haconnect/media/{}/volume", player_clean), &format!("{:.2}", volume.clamp(0.0, 1.0)), false).await;
                        let _ = ctx.client.publish_mqtt(&format!("haconnect/media/{}/position", player_clean), &format!("{}", position.max(0.0).round() as i64), false).await;
                        let _ = ctx.client.publish_mqtt(&format!("haconnect/media/{}/duration", player_clean), &format!("{}", duration.max(0.0).round() as i64), false).await;
                        let _ = ctx.client.publish_mqtt(&format!("haconnect/media/{}/mediatype", player_clean), "music", false).await;

                        if publish_album_art && !cover_art_path.is_empty() {
                            let art_url_for_b64 = format!("file:
                            let art_b64 = art::get_art_base64(&art_url_for_b64).await;
                            if !art_b64.is_empty() {
                                let _ = ctx.client.publish_mqtt(&format!("haconnect/media/{}/albumart", player_clean), &art_b64, false).await;
                            }
                        }
                    }
                }
            }

            
            if let Some(n) = &ctx.update_notify {
                n.notify_waiters();
            }

            Ok(())
        })
    }
}
