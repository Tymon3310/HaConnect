pub mod state;
pub mod clipboard;

use crate::ipc::{IpcRequest, IpcStateUpdate};
use slint::ComponentHandle;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt};
use serde_json::{json, Map, Value};

slint::include_modules!();

use clipboard::copy_to_clipboard;
use state::update_slint_properties;

async fn connect_to_daemon_with_autostart() -> Result<tokio::net::UnixStream, String> {
    let socket_path = "haconnect.sock";
    
    if let Ok(stream) = tokio::net::UnixStream::connect(socket_path).await {
        return Ok(stream);
    }
    
    println!("[GUI] Daemon not running. Spawning haconnect daemon in the background...");
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let _ = std::process::Command::new(exe)
        .arg("daemon")
        .spawn()
        .map_err(|e| e.to_string())?;
        
    for _ in 0..20 {
        tokio::time::sleep(tokio::time::Duration::from_millis(150)).await;
        if let Ok(stream) = tokio::net::UnixStream::connect(socket_path).await {
            println!("[GUI] Successfully connected to spawned daemon.");
            return Ok(stream);
        }
    }
    
    Err("Could not connect to haconnect daemon after spawning it".into())
}

pub async fn run_gui(_cfg: crate::config::AppConfig, _client: Arc<crate::client::HaClient>) {
    let main_window = AppWindow::new().expect("Failed to initialize Slint AppWindow");
    let window_weak = main_window.as_weak();
    
    let (tx_req, mut rx_req) = tokio::sync::mpsc::channel::<IpcRequest>(100);
    let plugin_settings_state = Arc::new(std::sync::Mutex::new(HashMap::<String, Map<String, Value>>::new()));
    
    
    let write_half: Arc<tokio::sync::Mutex<Option<tokio::net::unix::OwnedWriteHalf>>> = Arc::new(tokio::sync::Mutex::new(None));
    
    
    let write_half_writer = write_half.clone();
    tokio::spawn(async move {
        while let Some(req) = rx_req.recv().await {
            let mut wh = write_half_writer.lock().await;
            if let Some(ref mut ws) = *wh {
                let mut req_str = match serde_json::to_string(&req) {
                    Ok(s) => s,
                    Err(e) => {
                        eprintln!("[GUI] Failed to serialize request: {}", e);
                        continue;
                    }
                };
                req_str.push('\n');
                if let Err(e) = ws.write_all(req_str.as_bytes()).await {
                    eprintln!("[GUI] IPC write error: {}", e);
                    break;
                }
            }
        }
    });
    
    
    let window_weak_reconnect = window_weak.clone();
    let plugin_settings_for_updates = Arc::clone(&plugin_settings_state);
    let write_half_reconnect = write_half.clone();
    tokio::spawn(async move {
        loop {
            println!("[GUI] Connecting to daemon...");
            let stream = match connect_to_daemon_with_autostart().await {
                Ok(s) => s,
                Err(_) => {
                    eprintln!("[GUI] Failed to connect. Retrying in 2s...");
                    tokio::time::sleep(tokio::time::Duration::from_secs(2)).await;
                    continue;
                }
            };
            
            println!("[GUI] Connected to daemon.");
            let w_weak = window_weak_reconnect.clone();
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(w) = w_weak.upgrade() {
                    w.set_connection_status("Connected".into());
                }
            });
            
            let (read_stream, write_stream) = stream.into_split();
            
            
            {
                let mut wh = write_half_reconnect.lock().await;
                *wh = Some(write_stream);
            }
            
            let mut reader = tokio::io::BufReader::new(read_stream);
            let mut line = String::new();
            loop {
                line.clear();
                match reader.read_line(&mut line).await {
                    Ok(0) => {
                        println!("[GUI] Daemon closed connection. Reconnecting...");
                        break;
                    }
                    Ok(_) => {
                        let update: IpcStateUpdate = match serde_json::from_str(&line) {
                            Ok(u) => u,
                            Err(e) => {
                                eprintln!("[GUI] Failed to parse state update: {}", e);
                                continue;
                            }
                        };
                        
                        let w_weak = window_weak_reconnect.clone();
                        let plugin_settings_for_update = Arc::clone(&plugin_settings_for_updates);
                        let _ = slint::invoke_from_event_loop(move || {
                            if let Some(w) = w_weak.upgrade() {
                                update_slint_properties(&w, update, &plugin_settings_for_update);
                            }
                        });
                    }
                    Err(e) => {
                        eprintln!("[GUI] IPC read error: {}. Reconnecting...", e);
                        break;
                    }
                }
            }
            
            
            {
                let mut wh = write_half_reconnect.lock().await;
                *wh = None;
            }
            
            let w_weak = window_weak_reconnect.clone();
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(w) = w_weak.upgrade() {
                    w.set_connection_status("Reconnecting...".into());
                }
            });
            
            tokio::time::sleep(tokio::time::Duration::from_secs(2)).await;
        }
    });

    let tx = tx_req.clone();
    main_window.on_toggle_clicked(move |id| {
        let _ = tx.try_send(IpcRequest::Toggle { entity_id: id.to_string() });
    });

    let tx = tx_req.clone();
    main_window.on_toggle_pin_entity(move |id| {
        let _ = tx.try_send(IpcRequest::TogglePin { entity_id: id.to_string() });
    });

    let tx = tx_req.clone();
    main_window.on_refresh_entities(move || {
        let _ = tx.try_send(IpcRequest::Refresh);
    });

    let tx = tx_req.clone();
    main_window.on_search_changed(move |query| {
        let _ = tx.try_send(IpcRequest::Search { query: query.to_string() });
    });

    let tx = tx_req.clone();
    main_window.on_filter_changed(move |filter| {
        let _ = tx.try_send(IpcRequest::Filter { filter: filter.to_string() });
    });

    let tx = tx_req.clone();
    main_window.on_system_action(move |action| {
        let _ = tx.try_send(IpcRequest::SystemAction { action: action.to_string() });
    });

    let tx = tx_req.clone();
    main_window.on_media_action(move |action| {
        let _ = tx.try_send(IpcRequest::MediaAction { action: action.to_string() });
    });

    let tx = tx_req.clone();
    main_window.on_media_player_action(move |player, action| {
        let _ = tx.try_send(IpcRequest::MediaActionForPlayer {
            player: player.to_string(),
            action: action.to_string(),
        });
    });

    let tx = tx_req.clone();
    main_window.on_media_player_selected(move |player| {
        let _ = tx.try_send(IpcRequest::MediaPlayerSelected { player: player.to_string() });
    });

    let tx = tx_req.clone();
    main_window.on_media_volume_set(move |volume| {
        let _ = tx.try_send(IpcRequest::MediaVolumeSet { volume });
    });

    let tx = tx_req.clone();
    main_window.on_media_player_volume_set(move |player, volume| {
        let _ = tx.try_send(IpcRequest::MediaPlayerVolumeSet {
            player: player.to_string(),
            volume,
        });
    });

    let plugin_settings_for_toggle = Arc::clone(&plugin_settings_state);
    main_window.on_plugin_toggled(move |plugin_id, enabled| {
        let mut settings = plugin_settings_for_toggle.lock().unwrap();
        settings
            .entry(plugin_id.to_string())
            .or_default()
            .insert("enabled".to_string(), json!(enabled));
    });

    let plugin_settings_for_bool = Arc::clone(&plugin_settings_state);
    main_window.on_plugin_bool_option_toggled(move |plugin_id, option_key, enabled| {
        let mut settings = plugin_settings_for_bool.lock().unwrap();
        settings
            .entry(plugin_id.to_string())
            .or_default()
            .insert(option_key.to_string(), json!(enabled));
    });

    let plugin_settings_for_string = Arc::clone(&plugin_settings_state);
    main_window.on_plugin_string_option_changed(move |plugin_id, option_key, value| {
        let mut settings = plugin_settings_for_string.lock().unwrap();
        settings
            .entry(plugin_id.to_string())
            .or_default()
            .insert(option_key.to_string(), json!(value.to_string()));
    });

    let tx = tx_req.clone();
    let plugin_settings_for_save = Arc::clone(&plugin_settings_state);
    main_window.on_save_settings(move |mode, ha_url, ha_token, mqtt_broker, mqtt_username, mqtt_password, cpu, ram, disk, uptime, media, _plugins_json| {
        let mut plugin_settings = serde_json::Map::new();
        for (plugin_id, settings) in plugin_settings_for_save.lock().unwrap().iter() {
            plugin_settings.insert(plugin_id.clone(), Value::Object(settings.clone()));
        }
        let system_usage = plugin_settings
            .get("system_usage")
            .and_then(|v| v.as_object());
        let media_player = plugin_settings
            .get("media_player")
            .and_then(|v| v.as_object());
        let expose_cpu = system_usage.and_then(|s| s.get("expose_cpu")).and_then(|v| v.as_bool()).unwrap_or(cpu);
        let expose_ram = system_usage.and_then(|s| s.get("expose_ram")).and_then(|v| v.as_bool()).unwrap_or(ram);
        let expose_disk = system_usage.and_then(|s| s.get("expose_disk")).and_then(|v| v.as_bool()).unwrap_or(disk);
        let expose_uptime = system_usage.and_then(|s| s.get("expose_uptime")).and_then(|v| v.as_bool()).unwrap_or(uptime);
        let expose_media = media_player.and_then(|s| s.get("enabled")).and_then(|v| v.as_bool()).unwrap_or(media);
        
        let settings = json!({
            "tray_entities": serde_json::Value::Null,
            "pinned_entities": serde_json::Value::Null,
            "expose_cpu": expose_cpu,
            "expose_ram": expose_ram,
            "expose_disk": expose_disk,
            "expose_uptime": expose_uptime,
            "expose_media": expose_media,
            "plugins": plugin_settings
        });
        
        let config_val = json!({
            "ha_url": if ha_url.is_empty() { serde_json::Value::Null } else { json!(ha_url.to_string()) },
            "ha_token": if ha_token.is_empty() { serde_json::Value::Null } else { json!(ha_token.to_string()) },
            "device_name": "",
            "last_device_name": serde_json::Value::Null,
            "connection_mode": mode.to_string(),
            "mqtt_broker": if mqtt_broker.is_empty() { serde_json::Value::Null } else { json!(mqtt_broker.to_string()) },
            "mqtt_username": if mqtt_username.is_empty() { serde_json::Value::Null } else { json!(mqtt_username.to_string()) },
            "mqtt_password": if mqtt_password.is_empty() { serde_json::Value::Null } else { json!(mqtt_password.to_string()) },
            "settings": settings
        });

        let _ = tx.try_send(IpcRequest::SaveSettings { config_val });
    });

    let tx = tx_req.clone();
    main_window.on_add_tray_entity(move |id| {
        let _ = tx.try_send(IpcRequest::AddTrayEntity { entity_id: id.to_string() });
    });

    let tx = tx_req.clone();
    main_window.on_remove_tray_entity(move |idx| {
        let _ = tx.try_send(IpcRequest::RemoveTrayEntity { index: idx as usize });
    });

    let tx = tx_req.clone();
    main_window.on_move_tray_entity_up(move |idx| {
        let _ = tx.try_send(IpcRequest::MoveTrayEntityUp { index: idx as usize });
    });

    let tx = tx_req.clone();
    main_window.on_move_tray_entity_down(move |idx| {
        let _ = tx.try_send(IpcRequest::MoveTrayEntityDown { index: idx as usize });
    });

    let tx = tx_req.clone();
    main_window.on_move_pinned_entity_up(move |idx| {
        let _ = tx.try_send(IpcRequest::MovePinnedEntityUp { index: idx as usize });
    });

    let tx = tx_req.clone();
    main_window.on_move_pinned_entity_down(move |idx| {
        let _ = tx.try_send(IpcRequest::MovePinnedEntityDown { index: idx as usize });
    });

    let tx = tx_req.clone();
    main_window.on_tray_entity_search_changed(move |query| {
        let _ = tx.try_send(IpcRequest::TraySearch { query: query.to_string() });
    });

    main_window.on_copy_text(move |text| {
        copy_to_clipboard(&text);
    });

    let tx = tx_req.clone();
    main_window.on_climate_select(move |entity_id| {
        let _ = tx.try_send(IpcRequest::ClimateSelect { entity_id: entity_id.to_string() });
    });

    let tx = tx_req.clone();
    main_window.on_climate_set_hvac_mode(move |entity_id, mode| {
        let _ = tx.try_send(IpcRequest::ClimateSetHvacMode { entity_id: entity_id.to_string(), mode: mode.to_string() });
    });

    let tx = tx_req.clone();
    main_window.on_climate_set_temperature(move |entity_id, temperature| {
        let _ = tx.try_send(IpcRequest::ClimateSetTemperature { entity_id: entity_id.to_string(), temperature });
    });

    let tx = tx_req.clone();
    main_window.on_climate_set_fan_mode(move |entity_id, mode| {
        let _ = tx.try_send(IpcRequest::ClimateSetFanMode { entity_id: entity_id.to_string(), mode: mode.to_string() });
    });

    let tx = tx_req.clone();
    main_window.on_climate_set_preset_mode(move |entity_id, mode| {
        let _ = tx.try_send(IpcRequest::ClimateSetPresetMode { entity_id: entity_id.to_string(), mode: mode.to_string() });
    });

    let tx = tx_req.clone();
    main_window.on_climate_set_swing_mode(move |entity_id, mode| {
        let _ = tx.try_send(IpcRequest::ClimateSetSwingMode { entity_id: entity_id.to_string(), mode: mode.to_string() });
    });

    let tx = tx_req.clone();
    main_window.on_climate_turn_on(move |entity_id| {
        let _ = tx.try_send(IpcRequest::ClimateTurnOn { entity_id: entity_id.to_string() });
    });

    let tx = tx_req.clone();
    main_window.on_climate_turn_off(move |entity_id| {
        let _ = tx.try_send(IpcRequest::ClimateTurnOff { entity_id: entity_id.to_string() });
    });

    let tx = tx_req.clone();
    main_window.on_climate_toggle(move |entity_id| {
        let _ = tx.try_send(IpcRequest::ClimateToggle { entity_id: entity_id.to_string() });
    });

    let window_close_weak = window_weak.clone();
    main_window.window().on_close_requested(move || {
        if let Some(w) = window_close_weak.upgrade() {
            let _ = w.hide();
        }
        slint::CloseRequestResponse::KeepWindowShown
    });

    main_window.run().expect("Slint GUI failed to run");
}
