use crate::client::HaClient;
use crate::models::AppState;
use crate::ipc::IpcRequest;
use crate::tray::HaTray;
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt};

pub async fn handle_ipc_client(
    stream: tokio::net::UnixStream,
    state: Arc<Mutex<AppState>>,
    client: Arc<HaClient>,
    update_notify: Arc<tokio::sync::Notify>,
    conn_cfg: Arc<Mutex<crate::config::AppConfig>>,
    reconnect_notify: Arc<tokio::sync::Notify>,
    running_plugins: Arc<Mutex<Vec<tokio::task::JoinHandle<()>>>>,
    tray_handle: ksni::Handle<HaTray>,
    rt_handle: tokio::runtime::Handle,
) -> Result<(), Box<dyn std::error::Error>> {
    let (read_stream, mut write_stream) = stream.into_split();
    let mut reader = tokio::io::BufReader::new(read_stream);
    let (tx, mut rx) = tokio::sync::mpsc::channel::<String>(100);

    
    tokio::spawn(async move {
        while let Some(msg) = rx.recv().await {
            if let Err(e) = write_stream.write_all(msg.as_bytes()).await {
                eprintln!("[Daemon] IPC write error: {}", e);
                break;
            }
        }
    });

    
    let initial_json = super::state::build_state_update_json(&state, &conn_cfg)? + "\n";
    let _ = tx.send(initial_json).await;

    
    let state_notifier = Arc::clone(&state);
    let conn_cfg_notifier = Arc::clone(&conn_cfg);
    let update_notify_notifier = Arc::clone(&update_notify);
    let tx_notifier = tx.clone();
    tokio::spawn(async move {
        loop {
            update_notify_notifier.notified().await;
            let update_json = match super::state::build_state_update_json(&state_notifier, &conn_cfg_notifier) {
                Ok(json) => json + "\n",
                Err(e) => {
                    eprintln!("[Daemon] Failed to serialize state: {}", e);
                    continue;
                }
            };
            if tx_notifier.send(update_json).await.is_err() {
                break; 
            }
        }
    });

    let mut buffer = String::new();
    loop {
        buffer.clear();
        let _bytes_read = match reader.read_line(&mut buffer).await {
            Ok(0) => break, 
            Ok(n) => n,
            Err(e) => {
                eprintln!("[Daemon] IPC read error: {}", e);
                break;
            }
        };

        let req: IpcRequest = match serde_json::from_str(&buffer) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("[Daemon] IPC parse request error: {}. Buffer: {}", e, buffer);
                continue;
            }
        };

        
        match req {
            IpcRequest::GetState => {
                let update_json = super::state::build_state_update_json(&state, &conn_cfg)? + "\n";
                let _ = tx.send(update_json).await;
            }
            IpcRequest::Toggle { entity_id } => {
                let client = Arc::clone(&client);
                let id = entity_id.clone();
                let state_clone = Arc::clone(&state);
                let update_notify = Arc::clone(&update_notify);
                let mode = conn_cfg.lock().unwrap().connection_mode.clone();
                
                tokio::spawn(async move {
                    if mode == "mqtt" {
                        println!("[Daemon Toggle] Toggling via MQTT requires trigger switch: {}", id);
                        return;
                    }
                    
                    {
                        let mut s = state_clone.lock().unwrap();
                        if let Some(ent) = s.entities.iter_mut().find(|e| e.id == id) {
                            ent.state = if ent.state == "on" { "off".to_string() } else { "on".to_string() };
                        }
                    }
                    update_notify.notify_waiters();
                    
                    if let Err(e) = client.post_toggle(&id).await {
                        eprintln!("[Daemon Error] Toggle execution failed: {}", e);
                    }
                });
            }
            IpcRequest::TogglePin { entity_id } => {
                let pinned = {
                    let mut s = state.lock().unwrap();
                    if s.pinned_entities.contains(&entity_id) {
                        s.pinned_entities.retain(|x| x != &entity_id);
                    } else {
                        s.pinned_entities.push(entity_id);
                    }
                    s.pinned_entities.clone()
                };
                {
                    let mut cfg_lock = conn_cfg.lock().unwrap();
                    let mut settings = cfg_lock.get_settings();
                    settings.pinned_entities = Some(pinned);
                    cfg_lock.settings = Some(settings);
                    let _ = cfg_lock.save();
                }
                update_notify.notify_waiters();
            }
            IpcRequest::Refresh => {
                let client = Arc::clone(&client);
                let state_clone = Arc::clone(&state);
                let update_notify = Arc::clone(&update_notify);
                tokio::spawn(async move {
                    {
                        let mut s = state_clone.lock().unwrap();
                        s.connection_status = "Refreshing...".to_string();
                    }
                    update_notify.notify_waiters();
                    
                    match client.fetch_entities().await {
                        Ok(states) => {
                            let mut new_ents = Vec::new();
                            for s in states {
                                let etype = s.entity_id.split('.').next().unwrap_or("other").to_string();
                                let friendly_name = s.attributes.friendly_name.clone().unwrap_or_else(|| s.entity_id.clone());
                                new_ents.push(crate::models::Entity {
                                    id: s.entity_id,
                                    name: friendly_name,
                                    state: s.state,
                                    entity_type: etype,
                                });
                            }
                            {
                                let mut s = state_clone.lock().unwrap();
                                s.entities = new_ents;
                                s.connection_status = "Connected".to_string();
                            }
                        }
                        Err(e) => {
                            eprintln!("[Daemon Error] Refresh failed: {}", e);
                            let mut s = state_clone.lock().unwrap();
                            s.connection_status = "Error!".to_string();
                        }
                    }
                    update_notify.notify_waiters();
                });
            }
            IpcRequest::Search { query } => {
                {
                    let mut s = state.lock().unwrap();
                    s.search_query = query;
                }
                update_notify.notify_waiters();
            }
            IpcRequest::Filter { filter } => {
                {
                    let mut s = state.lock().unwrap();
                    s.active_filter = filter;
                }
                update_notify.notify_waiters();
            }
            IpcRequest::SystemAction { action } => {
                tokio::spawn(async move {
                    if action == "reboot" {
                        crate::plugins::official::system_controls::system_reboot();
                    } else if action == "shutdown" {
                        crate::plugins::official::system_controls::system_shutdown();
                    }
                });
            }
            IpcRequest::MediaAction { action } => {
                let s = state.lock().unwrap();
                let selected = s.selected_media_player.clone();
                drop(s);
                if !selected.is_empty() {
                    super::media::run_media_action(&selected, &action);
                }
            }
            IpcRequest::MediaActionForPlayer { player, action } => {
                if !player.is_empty() {
                    super::media::run_media_action(&player, &action);
                }
            }
            IpcRequest::MediaPlayerSelected { player } => {
                {
                    let mut s = state.lock().unwrap();
                    s.selected_media_player = player;
                }
                update_notify.notify_waiters();
            }
            IpcRequest::MediaVolumeSet { volume } => {
                let s = state.lock().unwrap();
                let selected = s.selected_media_player.clone();
                drop(s);
                if !selected.is_empty() {
                    super::media::set_media_volume(&selected, volume);
                }
            }
            IpcRequest::MediaPlayerVolumeSet { player, volume } => {
                if !player.is_empty() {
                    super::media::set_media_volume(&player, volume);
                }
            }
            IpcRequest::SaveSettings { config_val } => {
                let mut new_cfg: crate::config::AppConfig = serde_json::from_value(config_val)?;
                {
                    let cfg_lock = conn_cfg.lock().unwrap();
                    if new_cfg.device_name.is_empty() {
                        new_cfg.device_name = cfg_lock.device_name.clone();
                    }
                    if new_cfg.last_device_name.is_none() {
                        new_cfg.last_device_name = cfg_lock.last_device_name.clone();
                    }
                    let old_settings = cfg_lock.get_settings();
                    let mut new_settings = new_cfg.get_settings();
                    if new_settings.tray_entities.is_none() {
                        new_settings.tray_entities = old_settings.tray_entities;
                    }
                    if new_settings.pinned_entities.is_none() {
                        new_settings.pinned_entities = old_settings.pinned_entities;
                    }
                    new_cfg.settings = Some(new_settings);
                }
                {
                    let mut cfg_lock = conn_cfg.lock().unwrap();
                    *cfg_lock = new_cfg.clone();
                }
                if let Err(e) = new_cfg.save() {
                    eprintln!("[Daemon Settings Error] Failed to write settings to config.jsonc: {}", e);
                    continue;
                }
                
                reconnect_notify.notify_waiters();
                
                let cfg_clone = new_cfg.clone();
                let client_clone = Arc::clone(&client);
                let state_clone = Arc::clone(&state);
                let running_plugins_clone = Arc::clone(&running_plugins);
                let rt_handle_clone = rt_handle.clone();
                
                super::start_plugins_daemon(&running_plugins_clone, cfg_clone, client_clone, state_clone, Arc::clone(&update_notify), rt_handle_clone);
                
                let tray_entities_update = new_cfg.get_settings().tray_entities.unwrap_or_default();
                let tray_update_handle = tray_handle.clone();
                tokio::spawn(async move {
                    let _ = tray_update_handle.update(move |tray| {
                        tray.tray_entities = Some(tray_entities_update);
                    }).await;
                });
                
                {
                    let mut s = state.lock().unwrap();
                    s.settings_status = "Configuration saved successfully!".to_string();
                }
                update_notify.notify_waiters();
                
                let state_toast = Arc::clone(&state);
                let update_notify_toast = Arc::clone(&update_notify);
                tokio::spawn(async move {
                    tokio::time::sleep(tokio::time::Duration::from_secs(3)).await;
                    {
                        let mut s = state_toast.lock().unwrap();
                        s.settings_status = "".to_string();
                    }
                    update_notify_toast.notify_waiters();
                });
            }
            IpcRequest::AddTrayEntity { entity_id } => {
                let tray = {
                    let mut s = state.lock().unwrap();
                    s.tray_entities.push(entity_id);
                    s.tray_entities.clone()
                };
                {
                    let mut cfg_lock = conn_cfg.lock().unwrap();
                    let mut settings = cfg_lock.get_settings();
                    settings.tray_entities = Some(tray.clone());
                    cfg_lock.settings = Some(settings);
                    let _ = cfg_lock.save();
                }
                let tray_update_handle = tray_handle.clone();
                let tray_clone = tray.clone();
                tokio::spawn(async move {
                    let _ = tray_update_handle.update(move |t| {
                        t.tray_entities = Some(tray_clone);
                    }).await;
                });
                update_notify.notify_waiters();
            }
            IpcRequest::RemoveTrayEntity { index } => {
                let tray = {
                    let mut s = state.lock().unwrap();
                    if index < s.tray_entities.len() {
                        s.tray_entities.remove(index);
                    }
                    s.tray_entities.clone()
                };
                {
                    let mut cfg_lock = conn_cfg.lock().unwrap();
                    let mut settings = cfg_lock.get_settings();
                    settings.tray_entities = Some(tray.clone());
                    cfg_lock.settings = Some(settings);
                    let _ = cfg_lock.save();
                }
                let tray_update_handle = tray_handle.clone();
                let tray_clone = tray.clone();
                tokio::spawn(async move {
                    let _ = tray_update_handle.update(move |t| {
                        t.tray_entities = Some(tray_clone);
                    }).await;
                });
                update_notify.notify_waiters();
            }
            IpcRequest::MoveTrayEntityUp { index } => {
                let tray = {
                    let mut s = state.lock().unwrap();
                    if index > 0 && index < s.tray_entities.len() {
                        s.tray_entities.swap(index, index - 1);
                    }
                    s.tray_entities.clone()
                };
                {
                    let mut cfg_lock = conn_cfg.lock().unwrap();
                    let mut settings = cfg_lock.get_settings();
                    settings.tray_entities = Some(tray.clone());
                    cfg_lock.settings = Some(settings);
                    let _ = cfg_lock.save();
                }
                let tray_update_handle = tray_handle.clone();
                let tray_clone = tray.clone();
                tokio::spawn(async move {
                    let _ = tray_update_handle.update(move |t| {
                        t.tray_entities = Some(tray_clone);
                    }).await;
                });
                update_notify.notify_waiters();
            }
            IpcRequest::MoveTrayEntityDown { index } => {
                let tray = {
                    let mut s = state.lock().unwrap();
                    if index < s.tray_entities.len() - 1 {
                        s.tray_entities.swap(index, index + 1);
                    }
                    s.tray_entities.clone()
                };
                {
                    let mut cfg_lock = conn_cfg.lock().unwrap();
                    let mut settings = cfg_lock.get_settings();
                    settings.tray_entities = Some(tray.clone());
                    cfg_lock.settings = Some(settings);
                    let _ = cfg_lock.save();
                }
                let tray_update_handle = tray_handle.clone();
                let tray_clone = tray.clone();
                tokio::spawn(async move {
                    let _ = tray_update_handle.update(move |t| {
                        t.tray_entities = Some(tray_clone);
                    }).await;
                });
                update_notify.notify_waiters();
            }
            IpcRequest::MovePinnedEntityUp { index } => {
                let pinned = {
                    let mut s = state.lock().unwrap();
                    if index > 0 && index < s.pinned_entities.len() {
                        s.pinned_entities.swap(index, index - 1);
                    }
                    s.pinned_entities.clone()
                };
                {
                    let mut cfg_lock = conn_cfg.lock().unwrap();
                    let mut settings = cfg_lock.get_settings();
                    settings.pinned_entities = Some(pinned);
                    cfg_lock.settings = Some(settings);
                    let _ = cfg_lock.save();
                }
                update_notify.notify_waiters();
            }
            IpcRequest::MovePinnedEntityDown { index } => {
                let pinned = {
                    let mut s = state.lock().unwrap();
                    if index < s.pinned_entities.len() - 1 {
                        s.pinned_entities.swap(index, index + 1);
                    }
                    s.pinned_entities.clone()
                };
                {
                    let mut cfg_lock = conn_cfg.lock().unwrap();
                    let mut settings = cfg_lock.get_settings();
                    settings.pinned_entities = Some(pinned);
                    cfg_lock.settings = Some(settings);
                    let _ = cfg_lock.save();
                }
                update_notify.notify_waiters();
            }
            IpcRequest::TraySearch { query } => {
                let q = query.to_lowercase();
                let suggestions = {
                    if q.is_empty() {
                        Vec::new()
                    } else {
                        let s = state.lock().unwrap();
                        s.entities.iter()
                            .filter(|e| e.id.to_lowercase().contains(&q))
                            .take(6)
                            .map(|e| e.id.clone())
                            .collect()
                    }
                };
                {
                    let mut s = state.lock().unwrap();
                    s.autocomplete_suggestions = suggestions;
                }
                update_notify.notify_waiters();
            }
            IpcRequest::SendNotification { title, message } => {
                tokio::spawn(async move {
                    let _ = std::process::Command::new("notify-send")
                        .arg(&title)
                        .arg(&message)
                        .status();
                });
            }
            IpcRequest::ClimateSelect { entity_id } => {
                {
                    let mut s = state.lock().unwrap();
                    s.selected_climate_entity = entity_id.clone();
                }
                let client = Arc::clone(&client);
                let state_clone = Arc::clone(&state);
                let update_notify_clone = Arc::clone(&update_notify);
                tokio::spawn(async move {
                    let url = client.get_url();
                    let token = client.get_token();
                    let endpoint = format!("{}/api/states/{}", url, entity_id);
                    let mut headers = reqwest::header::HeaderMap::new();
                    let auth_val = format!("Bearer {}", token);
                    headers.insert(reqwest::header::AUTHORIZATION, reqwest::header::HeaderValue::from_str(&auth_val).unwrap());
                    let resp = reqwest::Client::new().get(&endpoint).headers(headers).send().await;
                    if let Ok(r) = resp {
                        if let Ok(val) = r.json::<serde_json::Value>().await {
                            let attrs = val.get("attributes").cloned().unwrap_or_default();
                            let mut s = state_clone.lock().unwrap();
                            s.climate_hvac_mode = val.get("state").and_then(|v| v.as_str()).unwrap_or("off").to_string();
                            s.climate_temperature = attrs.get("temperature").and_then(|v| v.as_f64()).unwrap_or(20.0) as f32;
                            s.climate_current_temperature = attrs.get("current_temperature").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                            s.climate_target_temperature = attrs.get("temperature").and_then(|v| v.as_f64()).unwrap_or(20.0) as f32;
                            s.climate_fan_mode = attrs.get("fan_mode").and_then(|v| v.as_str()).unwrap_or("auto").to_string();
                            s.climate_preset_mode = attrs.get("preset_mode").and_then(|v| v.as_str()).unwrap_or("none").to_string();
                            s.climate_swing_mode = attrs.get("swing_mode").and_then(|v| v.as_str()).unwrap_or("off").to_string();
                            s.climate_hvac_modes = attrs.get("hvac_modes").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect()).unwrap_or_default();
                            s.climate_fan_modes = attrs.get("fan_modes").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect()).unwrap_or_default();
                            s.climate_preset_modes = attrs.get("preset_modes").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect()).unwrap_or_default();
                            s.climate_swing_modes = attrs.get("swing_modes").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect()).unwrap_or_default();
                            s.climate_min_temp = attrs.get("min_temp").and_then(|v| v.as_f64()).unwrap_or(15.0) as f32;
                            s.climate_max_temp = attrs.get("max_temp").and_then(|v| v.as_f64()).unwrap_or(30.0) as f32;
                            s.climate_temp_step = attrs.get("target_temp_step").and_then(|v| v.as_f64()).unwrap_or(0.5) as f32;
                        }
                    }
                    update_notify_clone.notify_waiters();
                });
            }
            IpcRequest::ClimateSetHvacMode { entity_id, mode } => {
                let client = Arc::clone(&client);
                let state_clone = Arc::clone(&state);
                let update_notify_clone = Arc::clone(&update_notify);
                tokio::spawn(async move {
                    let url = client.get_url();
                    let token = client.get_token();
                    let endpoint = format!("{}/api/services/climate/set_hvac_mode", url);
                    let mut headers = reqwest::header::HeaderMap::new();
                    let auth_val = format!("Bearer {}", token);
                    headers.insert(reqwest::header::AUTHORIZATION, reqwest::header::HeaderValue::from_str(&auth_val).unwrap());
                    headers.insert(reqwest::header::CONTENT_TYPE, reqwest::header::HeaderValue::from_static("application/json"));
                    let payload = serde_json::json!({ "entity_id": entity_id, "hvac_mode": mode });
                    let _ = reqwest::Client::new().post(&endpoint).headers(headers).json(&payload).send().await;
                    {
                        let mut s = state_clone.lock().unwrap();
                        s.climate_hvac_mode = mode;
                    }
                    update_notify_clone.notify_waiters();
                });
            }
            IpcRequest::ClimateSetTemperature { entity_id, temperature } => {
                let client = Arc::clone(&client);
                let state_clone = Arc::clone(&state);
                let update_notify_clone = Arc::clone(&update_notify);
                tokio::spawn(async move {
                    let url = client.get_url();
                    let token = client.get_token();
                    let endpoint = format!("{}/api/services/climate/set_temperature", url);
                    let mut headers = reqwest::header::HeaderMap::new();
                    let auth_val = format!("Bearer {}", token);
                    headers.insert(reqwest::header::AUTHORIZATION, reqwest::header::HeaderValue::from_str(&auth_val).unwrap());
                    headers.insert(reqwest::header::CONTENT_TYPE, reqwest::header::HeaderValue::from_static("application/json"));
                    let payload = serde_json::json!({ "entity_id": entity_id, "temperature": temperature });
                    let _ = reqwest::Client::new().post(&endpoint).headers(headers).json(&payload).send().await;
                    {
                        let mut s = state_clone.lock().unwrap();
                        s.climate_temperature = temperature;
                        s.climate_target_temperature = temperature;
                    }
                    update_notify_clone.notify_waiters();
                });
            }
            IpcRequest::ClimateSetFanMode { entity_id, mode } => {
                let client = Arc::clone(&client);
                let state_clone = Arc::clone(&state);
                let update_notify_clone = Arc::clone(&update_notify);
                tokio::spawn(async move {
                    let url = client.get_url();
                    let token = client.get_token();
                    let endpoint = format!("{}/api/services/climate/set_fan_mode", url);
                    let mut headers = reqwest::header::HeaderMap::new();
                    let auth_val = format!("Bearer {}", token);
                    headers.insert(reqwest::header::AUTHORIZATION, reqwest::header::HeaderValue::from_str(&auth_val).unwrap());
                    headers.insert(reqwest::header::CONTENT_TYPE, reqwest::header::HeaderValue::from_static("application/json"));
                    let payload = serde_json::json!({ "entity_id": entity_id, "fan_mode": mode });
                    let _ = reqwest::Client::new().post(&endpoint).headers(headers).json(&payload).send().await;
                    {
                        let mut s = state_clone.lock().unwrap();
                        s.climate_fan_mode = mode;
                    }
                    update_notify_clone.notify_waiters();
                });
            }
            IpcRequest::ClimateSetPresetMode { entity_id, mode } => {
                let client = Arc::clone(&client);
                let state_clone = Arc::clone(&state);
                let update_notify_clone = Arc::clone(&update_notify);
                tokio::spawn(async move {
                    let url = client.get_url();
                    let token = client.get_token();
                    let endpoint = format!("{}/api/services/climate/set_preset_mode", url);
                    let mut headers = reqwest::header::HeaderMap::new();
                    let auth_val = format!("Bearer {}", token);
                    headers.insert(reqwest::header::AUTHORIZATION, reqwest::header::HeaderValue::from_str(&auth_val).unwrap());
                    headers.insert(reqwest::header::CONTENT_TYPE, reqwest::header::HeaderValue::from_static("application/json"));
                    let payload = serde_json::json!({ "entity_id": entity_id, "preset_mode": mode });
                    let _ = reqwest::Client::new().post(&endpoint).headers(headers).json(&payload).send().await;
                    {
                        let mut s = state_clone.lock().unwrap();
                        s.climate_preset_mode = mode;
                    }
                    update_notify_clone.notify_waiters();
                });
            }
            IpcRequest::ClimateSetSwingMode { entity_id, mode } => {
                let client = Arc::clone(&client);
                let state_clone = Arc::clone(&state);
                let update_notify_clone = Arc::clone(&update_notify);
                tokio::spawn(async move {
                    let url = client.get_url();
                    let token = client.get_token();
                    let endpoint = format!("{}/api/services/climate/set_swing_mode", url);
                    let mut headers = reqwest::header::HeaderMap::new();
                    let auth_val = format!("Bearer {}", token);
                    headers.insert(reqwest::header::AUTHORIZATION, reqwest::header::HeaderValue::from_str(&auth_val).unwrap());
                    headers.insert(reqwest::header::CONTENT_TYPE, reqwest::header::HeaderValue::from_static("application/json"));
                    let payload = serde_json::json!({ "entity_id": entity_id, "swing_mode": mode });
                    let _ = reqwest::Client::new().post(&endpoint).headers(headers).json(&payload).send().await;
                    {
                        let mut s = state_clone.lock().unwrap();
                        s.climate_swing_mode = mode;
                    }
                    update_notify_clone.notify_waiters();
                });
            }
            IpcRequest::ClimateTurnOn { entity_id } => {
                let client = Arc::clone(&client);
                let update_notify_clone = Arc::clone(&update_notify);
                let state_clone = Arc::clone(&state);
                tokio::spawn(async move {
                    let url = client.get_url();
                    let token = client.get_token();
                    let endpoint = format!("{}/api/services/climate/turn_on", url);
                    let mut headers = reqwest::header::HeaderMap::new();
                    let auth_val = format!("Bearer {}", token);
                    headers.insert(reqwest::header::AUTHORIZATION, reqwest::header::HeaderValue::from_str(&auth_val).unwrap());
                    headers.insert(reqwest::header::CONTENT_TYPE, reqwest::header::HeaderValue::from_static("application/json"));
                    let payload = serde_json::json!({ "entity_id": entity_id });
                    let _ = reqwest::Client::new().post(&endpoint).headers(headers).json(&payload).send().await;
                    {
                        let mut s = state_clone.lock().unwrap();
                        if let Some(ent) = s.entities.iter_mut().find(|e| e.id == entity_id) {
                            ent.state = "on".to_string();
                        }
                    }
                    update_notify_clone.notify_waiters();
                });
            }
            IpcRequest::ClimateTurnOff { entity_id } => {
                let client = Arc::clone(&client);
                let state_clone = Arc::clone(&state);
                let update_notify_clone = Arc::clone(&update_notify);
                tokio::spawn(async move {
                    let url = client.get_url();
                    let token = client.get_token();
                    let endpoint = format!("{}/api/services/climate/turn_off", url);
                    let mut headers = reqwest::header::HeaderMap::new();
                    let auth_val = format!("Bearer {}", token);
                    headers.insert(reqwest::header::AUTHORIZATION, reqwest::header::HeaderValue::from_str(&auth_val).unwrap());
                    headers.insert(reqwest::header::CONTENT_TYPE, reqwest::header::HeaderValue::from_static("application/json"));
                    let payload = serde_json::json!({ "entity_id": entity_id });
                    let _ = reqwest::Client::new().post(&endpoint).headers(headers).json(&payload).send().await;
                    {
                        let mut s = state_clone.lock().unwrap();
                        if let Some(ent) = s.entities.iter_mut().find(|e| e.id == entity_id) {
                            ent.state = "off".to_string();
                        }
                    }
                    update_notify_clone.notify_waiters();
                });
            }
            IpcRequest::ClimateToggle { entity_id } => {
                let client = Arc::clone(&client);
                let state_clone = Arc::clone(&state);
                let update_notify_clone = Arc::clone(&update_notify);
                tokio::spawn(async move {
                    let url = client.get_url();
                    let token = client.get_token();
                    let endpoint = format!("{}/api/services/climate/toggle", url);
                    let mut headers = reqwest::header::HeaderMap::new();
                    let auth_val = format!("Bearer {}", token);
                    headers.insert(reqwest::header::AUTHORIZATION, reqwest::header::HeaderValue::from_str(&auth_val).unwrap());
                    headers.insert(reqwest::header::CONTENT_TYPE, reqwest::header::HeaderValue::from_static("application/json"));
                    let payload = serde_json::json!({ "entity_id": entity_id });
                    let _ = reqwest::Client::new().post(&endpoint).headers(headers).json(&payload).send().await;
                    {
                        let mut s = state_clone.lock().unwrap();
                        if let Some(ent) = s.entities.iter_mut().find(|e| e.id == entity_id) {
                            ent.state = if ent.state == "on" { "off".to_string() } else { "on".to_string() };
                        }
                    }
                    update_notify_clone.notify_waiters();
                });
            }
        }
    }
    Ok(())
}

