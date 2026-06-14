
use haconnect::{AppConfig, HaClient};
use std::env;
use std::sync::Arc;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = env::args().collect();

    
    let cfg = match AppConfig::load() {
        Ok(config) => config,
        Err(e) => {
            eprintln!("[Fatal Error] {}", e);
            std::process::exit(1);
        }
    };

    
    let client = Arc::new(HaClient::new(
        cfg.ha_url.as_deref().unwrap_or(""),
        cfg.ha_token.as_deref().unwrap_or(""),
    ));

    
    let rt_handle = tokio::runtime::Handle::current();
    let plugin_ctx = haconnect::plugins::PluginContext {
        config: cfg.clone(),
        client: Arc::clone(&client),
        state: Arc::new(std::sync::Mutex::new(haconnect::models::AppState {
            pinned_entities: cfg.get_settings().pinned_entities.clone().unwrap_or_default(),
            tray_entities: cfg.get_settings().tray_entities.clone().unwrap_or_default(),
            ..haconnect::models::AppState::default()
        })),
        window_weak: slint::Weak::default(),
        rt_handle: rt_handle.clone(),
        update_notify: None,
    };

    let plugins = haconnect::plugins::get_enabled_plugins(&cfg);

    if args.len() < 2 {
        print_usage();
        return Ok(());
    }

    let mode = &args[1];

    match mode.as_str() {
        "update" => {
            println!("[Main] Dispatching ticks via registered plugins...");
            for plugin in &plugins {
                if let Err(e) = plugin.on_init(&plugin_ctx).await {
                    eprintln!("[Plugin Error] Init failed for '{}': {}", plugin.name(), e);
                }
                if let Err(e) = plugin.on_tick(&plugin_ctx).await {
                    eprintln!("[Plugin Error] Tick execution failed for '{}': {}", plugin.name(), e);
                }
            }
        }
        "gui" => {
            haconnect::gui::run_gui(cfg.clone(), client).await;
        }
        "daemon" => {
            let update_notify = Arc::new(tokio::sync::Notify::new());
            let daemon_state = Arc::new(std::sync::Mutex::new(haconnect::models::AppState {
                pinned_entities: cfg.get_settings().pinned_entities.clone().unwrap_or_default(),
                tray_entities: cfg.get_settings().tray_entities.clone().unwrap_or_default(),
                ..haconnect::models::AppState::default()
            }));
            println!("[Main] Launching HaConnect daemon...");
            if let Err(e) = haconnect::daemon::run_daemon(cfg.clone(), client, daemon_state, update_notify, rt_handle).await {
                eprintln!("[Daemon Error] Daemon exited with error: {}", e);
                std::process::exit(1);
            }
        }
        _ => {
            haconnect::cli::run_cli(&args, &client).await;
        }
    }

    Ok(())
}

fn print_usage() {
    println!("HaConnect - Home Assistant Companion App for Linux");
    println!("\nUsage:");
    println!("  haconnect daemon                   Run the headless background service");
    println!("  haconnect gui                      Launch visual GUI and system tray companion");
    println!("  haconnect status                   Print target URL and host system metrics");
    println!("  haconnect list                     Display active entities from Home Assistant");
    println!("  haconnect toggle <entity_id>       Toggle device state (e.g. light.desk_light)");
    println!("  haconnect update                   Push metrics via active plugins");
}
