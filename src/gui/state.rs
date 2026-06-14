use crate::ipc::IpcStateUpdate;
use slint::{ModelRc, VecModel};
use std::collections::HashMap;
use std::sync::Arc;
use serde_json::{json, Map, Value};
use super::{AppWindow, EntityData, TrayEntityData};

pub fn update_slint_properties(
    w: &AppWindow,
    update: IpcStateUpdate,
    plugin_settings_state: &Arc<std::sync::Mutex<HashMap<String, Map<String, Value>>>>,
) {
    w.set_connection_status(update.connection_status.into());
    w.set_active_filter(update.active_filter.into());
    w.set_search_query(update.search_query.into());
    w.set_total_entities_count(update.total_entities_count as i32);

    let slint_ents: Vec<EntityData> = update.entities.into_iter()
        .map(|e| EntityData {
            id: e.id.into(),
            name: e.name.into(),
            state: e.state.into(),
            entity_type: e.entity_type.into(),
            pinned: e.pinned,
        })
        .collect();
    w.set_entities_list(ModelRc::from(std::rc::Rc::new(VecModel::from(slint_ents))));

    let slint_tray_ents: Vec<TrayEntityData> = update.tray_entities.into_iter()
        .map(|e| TrayEntityData {
            id: e.id.into(),
            name: e.name.into(),
        })
        .collect();
    let tray_model = ModelRc::from(std::rc::Rc::new(VecModel::from(slint_tray_ents)));
    w.set_settings_tray_entities(tray_model.clone());
    w.set_edit_tray_entities(tray_model);

    w.set_media_status(update.media_status.into());
    w.set_media_title(update.media_title.into());
    w.set_media_artist(update.media_artist.into());
    w.set_media_album(update.media_album.into());
    w.set_media_volume(update.media_volume);
    w.set_media_position(update.media_position);
    w.set_media_duration(update.media_duration);
    
    if !update.media_cover_art_path.is_empty() {
        w.set_media_cover_art(slint::Image::load_from_path(std::path::Path::new(&update.media_cover_art_path)).unwrap_or_default());
    } else {
        w.set_media_cover_art(slint::Image::default());
    }

    let slint_players: Vec<slint::SharedString> = update.media_active_players.into_iter()
        .map(|p| p.into())
        .collect();
    w.set_media_active_players(ModelRc::from(std::rc::Rc::new(VecModel::from(slint_players))));
    let media_players: Vec<crate::gui::MediaPlayerData> = update.media_players.into_iter()
        .map(|player| crate::gui::MediaPlayerData {
            player: player.player.into(),
            status: player.status.into(),
            title: player.title.into(),
            artist: player.artist.into(),
            album: player.album.into(),
            volume: player.volume,
            position: player.position,
            duration: player.duration,
            cover_art: if player.cover_art_path.is_empty() {
                slint::Image::default()
            } else {
                slint::Image::load_from_path(std::path::Path::new(&player.cover_art_path)).unwrap_or_default()
            },
        })
        .collect();
    w.set_media_players(ModelRc::from(std::rc::Rc::new(VecModel::from(media_players))));
    w.set_media_selected_player(update.media_selected_player.into());

    w.set_settings_status(update.settings_status.into());
    
    w.set_system_cpu(update.system_cpu);
    w.set_system_cpu_power(update.system_cpu_power);
    w.set_system_gpu(update.system_gpu);
    w.set_system_gpu_vram(update.system_gpu_vram);
    w.set_system_gpu_power(update.system_gpu_power);
    w.set_system_cpu_temp(update.system_cpu_temp);
    w.set_system_gpu_temp(update.system_gpu_temp);
    w.set_system_ram(update.system_ram);
    w.set_system_disk(update.system_disk);
    w.set_system_uptime(update.system_uptime.into());

    w.set_settings_expose_cpu(update.settings_expose_cpu);
    w.set_settings_expose_ram(update.settings_expose_ram);
    w.set_settings_expose_disk(update.settings_expose_disk);
    w.set_settings_expose_uptime(update.settings_expose_uptime);
    w.set_settings_expose_media(update.settings_expose_media);
    w.set_settings_connection_mode(update.settings_connection_mode.into());
    w.set_settings_target_endpoint(update.settings_target_endpoint.into());

    w.set_edit_connection_mode(update.edit_connection_mode.into());
    w.set_edit_ha_url(update.edit_ha_url.into());
    w.set_edit_ha_token(update.edit_ha_token.into());
    w.set_edit_mqtt_broker(update.edit_mqtt_broker.into());
    w.set_edit_mqtt_username(update.edit_mqtt_username.into());
    w.set_edit_mqtt_password(update.edit_mqtt_password.into());
    w.set_edit_expose_cpu(update.edit_expose_cpu);
    w.set_edit_expose_ram(update.edit_expose_ram);
    w.set_edit_expose_disk(update.edit_expose_disk);
    w.set_edit_expose_uptime(update.edit_expose_uptime);
    w.set_edit_expose_media(update.edit_expose_media);

    let mut plugin_settings = HashMap::new();
    let slint_plugins: Vec<crate::gui::PluginData> = update.available_plugins.into_iter()
        .map(|p| {
            let mut settings = Map::new();
            settings.insert("enabled".to_string(), json!(p.enabled));
            let options: Vec<crate::gui::PluginOptionData> = p.options.into_iter().map(|opt| {
                match opt.option_type.as_str() {
                    "Boolean" => {
                        settings.insert(opt.key.clone(), json!(opt.value_bool));
                    }
                    "String" => {
                        settings.insert(opt.key.clone(), json!(opt.value_string.clone()));
                    }
                    _ => {}
                }
                crate::gui::PluginOptionData {
                    key: opt.key.into(),
                    label: opt.label.into(),
                    description: opt.description.into(),
                    option_type: opt.option_type.into(),
                    value_bool: opt.value_bool,
                    value_string: opt.value_string.into(),
                }
            }).collect();
            plugin_settings.insert(p.id.clone(), settings);
            crate::gui::PluginData {
            id: {
                p.id.into()
            },
            name: p.name.into(),
            description: p.description.into(),
            enabled: p.enabled,
            options: ModelRc::from(std::rc::Rc::new(VecModel::from(options)))
        }})
        .collect();
    *plugin_settings_state.lock().unwrap() = plugin_settings;
    let plugin_model = ModelRc::from(std::rc::Rc::new(VecModel::from(slint_plugins.clone())));
    w.set_available_plugins(plugin_model.clone());
    w.set_edit_plugins(plugin_model);

    let slint_sug: Vec<slint::SharedString> = update.autocomplete_suggestions.into_iter()
        .map(|s| s.into())
        .collect();
    w.set_autocomplete_suggestions(ModelRc::from(std::rc::Rc::new(VecModel::from(slint_sug))));

    w.set_selected_climate_entity(update.selected_climate_entity.into());
    w.set_climate_hvac_mode(update.climate_hvac_mode.into());
    w.set_climate_temperature(update.climate_temperature);
    w.set_climate_current_temperature(update.climate_current_temperature);
    w.set_climate_target_temperature(update.climate_target_temperature);
    w.set_climate_fan_mode(update.climate_fan_mode.into());
    w.set_climate_preset_mode(update.climate_preset_mode.into());
    w.set_climate_swing_mode(update.climate_swing_mode.into());
    w.set_climate_min_temp(update.climate_min_temp);
    w.set_climate_max_temp(update.climate_max_temp);
    w.set_climate_temp_step(update.climate_temp_step);

    let slint_hvac_modes: Vec<slint::SharedString> = update.climate_hvac_modes.into_iter().map(|m| m.into()).collect();
    w.set_climate_hvac_modes(ModelRc::from(std::rc::Rc::new(VecModel::from(slint_hvac_modes))));
    let slint_fan_modes: Vec<slint::SharedString> = update.climate_fan_modes.into_iter().map(|m| m.into()).collect();
    w.set_climate_fan_modes(ModelRc::from(std::rc::Rc::new(VecModel::from(slint_fan_modes))));
    let slint_preset_modes: Vec<slint::SharedString> = update.climate_preset_modes.into_iter().map(|m| m.into()).collect();
    w.set_climate_preset_modes(ModelRc::from(std::rc::Rc::new(VecModel::from(slint_preset_modes))));
    let slint_swing_modes: Vec<slint::SharedString> = update.climate_swing_modes.into_iter().map(|m| m.into()).collect();
    w.set_climate_swing_modes(ModelRc::from(std::rc::Rc::new(VecModel::from(slint_swing_modes))));
}
