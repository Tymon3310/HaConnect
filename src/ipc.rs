
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(tag = "type")]
pub enum IpcRequest {
    GetState,
    Toggle { entity_id: String },
    TogglePin { entity_id: String },
    Refresh,
    Search { query: String },
    Filter { filter: String },
    SystemAction { action: String },
    MediaAction { action: String },
    MediaActionForPlayer { player: String, action: String },
    MediaPlayerSelected { player: String },
    MediaVolumeSet { volume: f32 },
    MediaPlayerVolumeSet { player: String, volume: f32 },
    SaveSettings { config_val: serde_json::Value },
    AddTrayEntity { entity_id: String },
    RemoveTrayEntity { index: usize },
    MoveTrayEntityUp { index: usize },
    MoveTrayEntityDown { index: usize },
    MovePinnedEntityUp { index: usize },
    MovePinnedEntityDown { index: usize },
    TraySearch { query: String },
    SendNotification { title: String, message: String },
    ClimateSetHvacMode { entity_id: String, mode: String },
    ClimateSetTemperature { entity_id: String, temperature: f32 },
    ClimateSetFanMode { entity_id: String, mode: String },
    ClimateSetPresetMode { entity_id: String, mode: String },
    ClimateSetSwingMode { entity_id: String, mode: String },
    ClimateTurnOn { entity_id: String },
    ClimateTurnOff { entity_id: String },
    ClimateToggle { entity_id: String },
    ClimateSelect { entity_id: String },
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct IpcStateUpdate {
    pub connection_status: String,
    pub active_filter: String,
    pub search_query: String,
    pub entities: Vec<EntityDataIpc>,
    pub total_entities_count: usize,
    pub tray_entities: Vec<TrayEntityDataIpc>,
    pub settings_tray_entities: Vec<TrayEntityDataIpc>,
    
    pub media_status: String,
    pub media_title: String,
    pub media_artist: String,
    pub media_album: String,
    pub media_volume: f32,
    pub media_position: f32,
    pub media_duration: f32,
    pub media_cover_art_path: String,
    pub media_active_players: Vec<String>,
    pub media_players: Vec<MediaPlayerDataIpc>,
    pub media_selected_player: String,
    
    pub settings_status: String,
    
    pub system_cpu: f32,
    pub system_cpu_power: f32,
    pub system_gpu: f32,
    pub system_gpu_vram: f32,
    pub system_gpu_power: f32,
    pub system_cpu_temp: f32,
    pub system_gpu_temp: f32,
    pub system_ram: f32,
    pub system_disk: f32,
    pub system_uptime: String,

    pub settings_expose_cpu: bool,
    pub settings_expose_ram: bool,
    pub settings_expose_disk: bool,
    pub settings_expose_uptime: bool,
    pub settings_expose_media: bool,
    pub settings_connection_mode: String,
    pub settings_target_endpoint: String,
    pub available_plugins: Vec<PluginInfoIpc>,

    pub edit_connection_mode: String,
    pub edit_ha_url: String,
    pub edit_ha_token: String,
    pub edit_mqtt_broker: String,
    pub edit_mqtt_username: String,
    pub edit_mqtt_password: String,
    pub edit_expose_cpu: bool,
    pub edit_expose_ram: bool,
    pub edit_expose_disk: bool,
    pub edit_expose_uptime: bool,
    pub edit_expose_media: bool,

    pub autocomplete_suggestions: Vec<String>,

    pub selected_climate_entity: String,
    pub climate_hvac_mode: String,
    pub climate_temperature: f32,
    pub climate_current_temperature: f32,
    pub climate_target_temperature: f32,
    pub climate_fan_mode: String,
    pub climate_preset_mode: String,
    pub climate_swing_mode: String,
    pub climate_hvac_modes: Vec<String>,
    pub climate_fan_modes: Vec<String>,
    pub climate_preset_modes: Vec<String>,
    pub climate_swing_modes: Vec<String>,
    pub climate_min_temp: f32,
    pub climate_max_temp: f32,
    pub climate_temp_step: f32,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct EntityDataIpc {
    pub id: String,
    pub name: String,
    pub state: String,
    pub entity_type: String,
    pub pinned: bool,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct TrayEntityDataIpc {
    pub id: String,
    pub name: String,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct MediaPlayerDataIpc {
    pub player: String,
    pub status: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub volume: f32,
    pub position: f32,
    pub duration: f32,
    pub cover_art_path: String,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct PluginOptionIpc {
    pub key: String,
    pub label: String,
    pub description: String,
    pub option_type: String, 
    pub value_bool: bool,
    pub value_string: String,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct PluginInfoIpc {
    pub id: String,
    pub name: String,
    pub description: String,
    pub enabled: bool,
    pub options: Vec<PluginOptionIpc>,
}
