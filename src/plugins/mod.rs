
pub mod official;
pub mod custom;

use crate::client::HaClient;
use crate::error::AppError;
use crate::models::AppState;
use std::sync::{Arc, Mutex};
use std::future::Future;
use std::pin::Pin;

pub struct PluginContext {
    pub config: crate::config::AppConfig,
    pub client: Arc<HaClient>,
    pub state: Arc<Mutex<AppState>>,
    pub window_weak: slint::Weak<crate::gui::AppWindow>,
    pub rt_handle: tokio::runtime::Handle,
    pub update_notify: Option<Arc<tokio::sync::Notify>>,
}

impl Clone for PluginContext {
    fn clone(&self) -> Self {
        Self {
            config: self.config.clone(),
            client: Arc::clone(&self.client),
            state: Arc::clone(&self.state),
            window_weak: self.window_weak.clone(),
            rt_handle: self.rt_handle.clone(),
            update_notify: self.update_notify.clone(),
        }
    }
}

/// Plugin configuration and option definition
#[derive(Clone, Debug)]
pub struct PluginOption {
    pub key: String,
    pub label: String,
    pub description: String,
    pub option_type: PluginOptionType,
}

#[derive(Clone, Debug)]
pub enum PluginOptionType {
    Boolean,
    String,
}

/// Plugin metadata and configuration
#[derive(Clone, Debug)]
pub struct PluginConfig {
    pub id: String,                          // unique plugin identifier (snake_case)
    pub name: String,                        // friendly display name
    pub description: String,                 // brief description
    pub options: Vec<PluginOption>,         // configurable options
}

pub trait Plugin: Send + Sync {
    /// Friendly name of the plugin
    fn name(&self) -> &str;
    
    /// Get plugin configuration/metadata
    fn config(&self) -> PluginConfig;

    /// Runs once when the companion app initializes
    fn on_init<'a>(&'a self, ctx: &'a PluginContext) -> Pin<Box<dyn Future<Output = Result<(), AppError>> + Send + 'a>>;

    /// Periodically called to publish state metrics or run automation ticks
    fn on_tick<'a>(&'a self, ctx: &'a PluginContext) -> Pin<Box<dyn Future<Output = Result<(), AppError>> + Send + 'a>>;
}

/// Returns a registry of ALL available plugins with their metadata
pub fn get_plugin_registry() -> Vec<Box<dyn Plugin>> {
    vec![
        Box::new(official::system_usage::SystemUsagePlugin::new("".to_string())),
        Box::new(official::media_player::MediaPlayerPlugin::new()),
        Box::new(official::system_controls::SystemControlsPlugin::new()),
        // Custom plugins can be added here when loaded
    ]
}

/// Returns a list of all enabled plugins based on configuration
pub fn get_enabled_plugins(cfg: &crate::config::AppConfig) -> Vec<Box<dyn Plugin>> {
    let mut plugins: Vec<Box<dyn Plugin>> = Vec::new();
    let plugin_settings = cfg.get_plugin_settings();
    
    // System Usage plugin
    let system_usage = official::system_usage::SystemUsagePlugin::new(cfg.device_name.clone());
    if plugin_settings.get("system_usage").and_then(|s| s.get("enabled")).and_then(|v| v.as_bool()).unwrap_or(true) {
        plugins.push(Box::new(system_usage));
    }
    
    // Media Player plugin
    let media_player = official::media_player::MediaPlayerPlugin::new();
    if plugin_settings.get("media_player").and_then(|s| s.get("enabled")).and_then(|v| v.as_bool()).unwrap_or(true) {
        plugins.push(Box::new(media_player));
    }
    
    // System Controls plugin
    let system_controls = official::system_controls::SystemControlsPlugin::new();
    if plugin_settings.get("system_controls").and_then(|s| s.get("enabled")).and_then(|v| v.as_bool()).unwrap_or(true) {
        plugins.push(Box::new(system_controls));
    }

    // Load custom plugins
    custom::load_custom_plugins(cfg, &mut plugins);

    plugins
}
