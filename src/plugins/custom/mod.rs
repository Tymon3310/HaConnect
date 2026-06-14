pub mod hello;

use crate::plugins::Plugin;
use crate::config::AppConfig;

pub fn load_custom_plugins(_cfg: &AppConfig, plugins: &mut Vec<Box<dyn Plugin>>) {
    // plugins.push(Box::new(hello::HelloPlugin));
}
