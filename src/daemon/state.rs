use crate::models::AppState;
use crate::ipc::{EntityDataIpc, TrayEntityDataIpc, MediaPlayerDataIpc, IpcStateUpdate, PluginInfoIpc, PluginOptionIpc};
use std::sync::{Arc, Mutex};

pub fn build_state_update_json(
    state: &Arc<Mutex<AppState>>,
    conn_cfg: &Arc<Mutex<crate::config::AppConfig>>,
) -> Result<String, serde_json::Error> {
    let s = state.lock().unwrap();
    let cfg = conn_cfg.lock().unwrap();
    
    let search_lower = s.search_query.to_lowercase();
    let mut filtered_entities: Vec<EntityDataIpc> = s.entities.iter()
        .filter(|e| {
            let is_pinned = s.pinned_entities.contains(&e.id);
            if s.active_filter == "pinned" {
                if !is_pinned {
                    return false;
                }
            } else {
                if e.entity_type != "light" && e.entity_type != "switch" && e.entity_type != "sensor" && e.entity_type != "climate" {
                    return false;
                }
                if s.active_filter != "all" && e.entity_type != s.active_filter {
                    return false;
                }
            }
            if !search_lower.is_empty() {
                let name_match = e.name.to_lowercase().contains(&search_lower);
                let id_match = e.id.to_lowercase().contains(&search_lower);
                if !name_match && !id_match {
                    return false;
                }
            }
            true
        })
        .map(|e| {
            let pinned = s.pinned_entities.contains(&e.id);
            EntityDataIpc {
                id: e.id.clone(),
                name: e.name.clone(),
                state: e.state.clone(),
                entity_type: e.entity_type.clone(),
                pinned,
            }
        })
        .collect();

    filtered_entities.sort_by(|a, b| {
        if a.pinned && b.pinned {
            let pos_a = s.pinned_entities.iter().position(|x| x == &a.id).unwrap_or(usize::MAX);
            let pos_b = s.pinned_entities.iter().position(|x| x == &b.id).unwrap_or(usize::MAX);
            pos_a.cmp(&pos_b)
        } else if a.pinned != b.pinned {
            b.pinned.cmp(&a.pinned)
        } else {
            a.name.cmp(&b.name)
        }
    });

    let total_entities_count = filtered_entities.len();
    if filtered_entities.len() > 60 {
        filtered_entities.truncate(60);
    }

    let tray_entities_data: Vec<TrayEntityDataIpc> = s.tray_entities.iter()
        .map(|id| {
            let name = s.entities.iter()
                .find(|e| &e.id == id)
                .map(|e| e.name.clone())
                .unwrap_or_else(|| id.clone());
            TrayEntityDataIpc {
                id: id.clone(),
                name,
            }
        })
        .collect();

    let settings = cfg.get_settings();

    let plugin_settings = cfg.get_plugin_settings();
    let mut available_plugins = Vec::new();
    let registry_plugins = crate::plugins::get_plugin_registry();
    for plugin in registry_plugins {
        let plugin_config = plugin.config();
        let enabled = plugin_settings
            .get(&plugin_config.id)
            .and_then(|s| s.get("enabled"))
            .and_then(|v| v.as_bool())
            .unwrap_or(true);
        
        let options = plugin_config
            .options
            .iter()
            .map(|opt| PluginOptionIpc {
                value_bool: plugin_settings
                    .get(&plugin_config.id)
                    .and_then(|s| s.get(&opt.key))
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false),
                value_string: plugin_settings
                    .get(&plugin_config.id)
                    .and_then(|s| s.get(&opt.key))
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                key: opt.key.clone(),
                label: opt.label.clone(),
                description: opt.description.clone(),
                option_type: match opt.option_type {
                    crate::plugins::PluginOptionType::Boolean => "Boolean".to_string(),
                    crate::plugins::PluginOptionType::String => "String".to_string(),
                },
            })
            .collect();
        
        available_plugins.push(PluginInfoIpc {
            id: plugin_config.id,
            name: plugin_config.name,
            description: plugin_config.description,
            enabled,
            options,
        });
    }

    let media_cover_art_path = s.media_players
        .iter()
        .find(|player| player.player == s.selected_media_player)
        .map(|player| player.cover_art_path.clone())
        .unwrap_or_default();
    let media_players: Vec<MediaPlayerDataIpc> = s.media_players.iter()
        .map(|player| {
            MediaPlayerDataIpc {
                player: player.player.clone(),
                status: player.status.clone(),
                title: player.title.clone(),
                artist: player.artist.clone(),
                album: player.album.clone(),
                volume: player.volume,
                position: player.position,
                duration: player.duration,
                cover_art_path: player.cover_art_path.clone(),
            }
        })
        .collect();

    let update = IpcStateUpdate {
        connection_status: s.connection_status.clone(),
        active_filter: s.active_filter.clone(),
        search_query: s.search_query.clone(),
        entities: filtered_entities,
        total_entities_count,
        tray_entities: tray_entities_data.clone(),
        settings_tray_entities: tray_entities_data,
        
        media_status: s.media_status.clone(),
        media_title: s.media_title.clone(),
        media_artist: s.media_artist.clone(),
        media_album: s.media_album.clone(),
        media_volume: s.media_volume,
        media_position: s.media_position,
        media_duration: s.media_duration,
        media_cover_art_path,
        media_active_players: s.media_active_players.clone(),
        media_players,
        media_selected_player: s.selected_media_player.clone(),
        
        settings_status: s.settings_status.clone(),
        
        system_cpu: s.system_cpu,
        system_cpu_power: s.system_cpu_power,
        system_gpu: s.system_gpu,
        system_gpu_vram: s.system_gpu_vram,
        system_gpu_power: s.system_gpu_power,
        system_cpu_temp: s.system_cpu_temp,
        system_gpu_temp: s.system_gpu_temp,
        system_ram: s.system_ram,
        system_disk: s.system_disk,
        system_uptime: s.system_uptime.clone(),

        settings_expose_cpu: settings.expose_cpu,
        settings_expose_ram: settings.expose_ram,
        settings_expose_disk: settings.expose_disk,
        settings_expose_uptime: settings.expose_uptime,
        settings_expose_media: settings.expose_media,
        settings_connection_mode: cfg.connection_mode.clone(),
        settings_target_endpoint: if cfg.connection_mode == "mqtt" {
            cfg.mqtt_broker.clone().unwrap_or_default()
        } else if cfg.connection_mode == "hybrid" {
            format!("API: {} | MQTT: {}", cfg.ha_url.clone().unwrap_or_default(), cfg.mqtt_broker.clone().unwrap_or_default())
        } else {
            cfg.ha_url.clone().unwrap_or_default()
        },
        available_plugins,

        edit_connection_mode: cfg.connection_mode.clone(),
        edit_ha_url: cfg.ha_url.clone().unwrap_or_default(),
        edit_ha_token: cfg.ha_token.clone().unwrap_or_default(),
        edit_mqtt_broker: cfg.mqtt_broker.clone().unwrap_or_default(),
        edit_mqtt_username: cfg.mqtt_username.clone().unwrap_or_default(),
        edit_mqtt_password: cfg.mqtt_password.clone().unwrap_or_default(),
        edit_expose_cpu: settings.expose_cpu,
        edit_expose_ram: settings.expose_ram,
        edit_expose_disk: settings.expose_disk,
        edit_expose_uptime: settings.expose_uptime,
        edit_expose_media: settings.expose_media,

        autocomplete_suggestions: s.autocomplete_suggestions.clone(),

        selected_climate_entity: s.selected_climate_entity.clone(),
        climate_hvac_mode: s.climate_hvac_mode.clone(),
        climate_temperature: s.climate_temperature,
        climate_current_temperature: s.climate_current_temperature,
        climate_target_temperature: s.climate_target_temperature,
        climate_fan_mode: s.climate_fan_mode.clone(),
        climate_preset_mode: s.climate_preset_mode.clone(),
        climate_swing_mode: s.climate_swing_mode.clone(),
        climate_hvac_modes: s.climate_hvac_modes.clone(),
        climate_fan_modes: s.climate_fan_modes.clone(),
        climate_preset_modes: s.climate_preset_modes.clone(),
        climate_swing_modes: s.climate_swing_modes.clone(),
        climate_min_temp: s.climate_min_temp,
        climate_max_temp: s.climate_max_temp,
        climate_temp_step: s.climate_temp_step,
    };

    serde_json::to_string(&update)
}
