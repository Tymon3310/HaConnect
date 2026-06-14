
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Entity {
    pub id: String,
    pub name: String,
    pub state: String,
    pub entity_type: String,
}

#[derive(Clone, Debug)]
pub struct AppState {
    pub connection_status: String,
    pub entities: Vec<Entity>,
    pub search_query: String,
    pub active_filter: String,
    pub pinned_entities: Vec<String>,
    pub tray_entities: Vec<String>,
    pub selected_media_player: String,
    
    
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

    
    pub media_status: String,
    pub media_title: String,
    pub media_artist: String,
    pub media_album: String,
    pub media_volume: f32,
    pub media_position: f32,
    pub media_duration: f32,
    pub media_active_players: Vec<String>,
    pub media_players: Vec<MediaPlayerState>,

    
    pub autocomplete_suggestions: Vec<String>,
    pub settings_status: String,

    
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

impl Default for AppState {
    fn default() -> Self {
        Self {
            connection_status: "Offline".to_string(),
            entities: Vec::new(),
            search_query: String::new(),
            active_filter: "all".to_string(),
            pinned_entities: Vec::new(),
            tray_entities: Vec::new(),
            selected_media_player: String::new(),
            system_cpu: 0.0,
            system_cpu_power: 0.0,
            system_gpu: 0.0,
            system_gpu_vram: 0.0,
            system_gpu_power: 0.0,
            system_cpu_temp: 0.0,
            system_gpu_temp: 0.0,
            system_ram: 0.0,
            system_disk: 0.0,
            system_uptime: "Unknown".to_string(),
            media_status: "Stopped".to_string(),
            media_title: "Nothing playing".to_string(),
            media_artist: "Unknown Artist".to_string(),
            media_album: String::new(),
            media_volume: 1.0,
            media_position: 0.0,
            media_duration: 0.0,
            media_active_players: Vec::new(),
            media_players: Vec::new(),
            autocomplete_suggestions: Vec::new(),
            settings_status: String::new(),
            selected_climate_entity: String::new(),
            climate_hvac_mode: "off".to_string(),
            climate_temperature: 0.0,
            climate_current_temperature: 0.0,
            climate_target_temperature: 0.0,
            climate_fan_mode: "auto".to_string(),
            climate_preset_mode: "none".to_string(),
            climate_swing_mode: "off".to_string(),
            climate_hvac_modes: Vec::new(),
            climate_fan_modes: Vec::new(),
            climate_preset_modes: Vec::new(),
            climate_swing_modes: Vec::new(),
            climate_min_temp: 15.0,
            climate_max_temp: 30.0,
            climate_temp_step: 0.5,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct MediaPlayerState {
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

#[derive(Deserialize, Clone, Debug)]
pub struct HaStateResponse {
    pub entity_id: String,
    pub state: String,
    pub attributes: HaAttributes,
}

#[derive(Deserialize, Clone, Debug)]
pub struct HaAttributes {
    pub friendly_name: Option<String>,
}


#[derive(Deserialize, Debug)]
#[serde(tag = "type")]
pub enum HaIncomingMessage {
    #[serde(rename = "auth_required")]
    AuthRequired { ha_version: String },
    #[serde(rename = "auth_ok")]
    AuthOk { ha_version: String },
    #[serde(rename = "auth_invalid")]
    AuthInvalid { message: String },
    #[serde(rename = "result")]
    ResultMsg {
        id: u64,
        success: bool,
        result: Option<serde_json::Value>,
        error: Option<serde_json::Value>,
    },
    #[serde(rename = "event")]
    EventMsg {
        id: u64,
        event: HaEvent,
    },
}

#[derive(Deserialize, Debug)]
pub struct HaEvent {
    pub event_type: String,
    pub data: HaEventData,
}

#[derive(Deserialize, Debug)]
pub struct HaEventData {
    pub entity_id: String,
    pub new_state: Option<HaStateResponse>,
}
