pub mod ipc;
pub mod media;
pub mod state;
pub mod websocket;

use crate::client::HaClient;
use crate::models::AppState;
use crate::tray::HaTray;
use ksni::TrayMethods;
use std::sync::{Arc, Mutex};

pub async fn run_daemon(
    cfg: crate::config::AppConfig,
    client: Arc<HaClient>,
    state: Arc<Mutex<AppState>>,
    update_notify: Arc<tokio::sync::Notify>,
    rt_handle: tokio::runtime::Handle,
) -> Result<(), Box<dyn std::error::Error>> {
    
    let settings = cfg.get_settings();
    let tray = HaTray {
        state: Arc::clone(&state),
        client: Arc::clone(&client),
        window_weak: slint::Weak::default(),
        tray_entities: settings.tray_entities.clone(),
        rt_handle: rt_handle.clone(),
    };
    let tray_handle = tray.spawn().await.unwrap();

    
    let running_plugins = Arc::new(Mutex::new(Vec::new()));
    start_plugins_daemon(&running_plugins, cfg.clone(), Arc::clone(&client), Arc::clone(&state), Arc::clone(&update_notify), rt_handle.clone());

    
    let conn_cfg = Arc::new(Mutex::new(cfg.clone()));
    let reconnect_notify = Arc::new(tokio::sync::Notify::new());
    spawn_connection_loops(
        cfg.clone(),
        Arc::clone(&client),
        Arc::clone(&state),
        tray_handle.clone(),
        Arc::clone(&update_notify),
        Arc::clone(&conn_cfg),
        Arc::clone(&reconnect_notify),
        rt_handle.clone(),
    );

    
    let socket_path = "haconnect.sock";
    std::fs::remove_file(socket_path).ok();
    let listener = tokio::net::UnixListener::bind(socket_path)?;
    println!("[Daemon] IPC Server listening on unix socket: {}", socket_path);

    loop {
        tokio::select! {
            result = listener.accept() => {
                match result {
                    Ok((stream, _)) => {
                        let state = Arc::clone(&state);
                        let client = Arc::clone(&client);
                        let update_notify = Arc::clone(&update_notify);
                        let conn_cfg = Arc::clone(&conn_cfg);
                        let reconnect_notify = Arc::clone(&reconnect_notify);
                        let running_plugins = Arc::clone(&running_plugins);
                        let tray_handle = tray_handle.clone();
                        let rt_handle = rt_handle.clone();

                        tokio::spawn(async move {
                            if let Err(e) = ipc::handle_ipc_client(
                                stream,
                                state,
                                client,
                                update_notify,
                                conn_cfg,
                                reconnect_notify,
                                running_plugins,
                                tray_handle,
                                rt_handle,
                            ).await {
                                eprintln!("[Daemon] IPC client error: {}", e);
                            }
                        });
                    }
                    Err(e) => {
                        eprintln!("[Daemon] Failed to accept connection: {}", e);
                    }
                }
            }
            _ = tokio::signal::ctrl_c() => {
                println!("[Daemon] Received Ctrl+C, shutting down...");
                let client_shutdown = Arc::clone(&client);
                let state_shutdown = Arc::clone(&state);
                tokio::spawn(async move {
                    let player_names: Vec<String> = {
                        let s = state_shutdown.lock().unwrap();
                        s.media_players.iter().map(|p| p.player.clone()).collect()
                    };
                    for player in &player_names {
                        let player_clean = crate::plugins::official::media_player::clean_player_name(player);
                        let _ = client_shutdown.publish_mqtt(&format!("haconnect/media/{}/state", player_clean), "off", false).await;
                        let _ = client_shutdown.publish_mqtt(&format!("haconnect/media/{}/availability", player_clean), "offline", true).await;
                    }
                    let _ = client_shutdown.publish_mqtt("haconnect/availability", "offline", true).await;
                });
                std::fs::remove_file("haconnect.sock").ok();
                std::process::exit(0);
            }
        }
    }
}

pub(crate) fn start_plugins_daemon(
    running_plugins: &Arc<Mutex<Vec<tokio::task::JoinHandle<()>>>>,
    cfg: crate::config::AppConfig,
    shared_client: Arc<HaClient>,
    state: Arc<Mutex<AppState>>,
    update_notify: Arc<tokio::sync::Notify>,
    rt_handle: tokio::runtime::Handle,
) {
    let mut plugins_lock = running_plugins.lock().unwrap();
    for handle in plugins_lock.drain(..) {
        handle.abort();
    }

    let plugins = crate::plugins::get_enabled_plugins(&cfg);

    for plugin in plugins {
        let plugin_ctx = crate::plugins::PluginContext {
            config: cfg.clone(),
            client: Arc::clone(&shared_client),
            state: Arc::clone(&state),
            window_weak: slint::Weak::default(),
            update_notify: Some(Arc::clone(&update_notify)),
            rt_handle: rt_handle.clone(),
        };

        let handle = rt_handle.spawn(async move {
            if let Err(e) = plugin.on_init(&plugin_ctx).await {
                eprintln!("[Plugin Init Error] Plugin '{}': {}", plugin.name(), e);
            }
            loop {
                if let Err(e) = plugin.on_tick(&plugin_ctx).await {
                    eprintln!("[Plugin Tick Error] Plugin '{}': {}", plugin.name(), e);
                }
                let delay = if plugin.name() == "MediaPlayer" {
                    tokio::time::Duration::from_millis(800)
                } else {
                    tokio::time::Duration::from_secs(5)
                };
                tokio::time::sleep(delay).await;
            }
        });
        plugins_lock.push(handle);
    }
}

pub(crate) fn spawn_connection_loops(
    _cfg: crate::config::AppConfig,
    client: Arc<HaClient>,
    state: Arc<Mutex<AppState>>,
    tray_handle: ksni::Handle<HaTray>,
    update_notify: Arc<tokio::sync::Notify>,
    conn_cfg: Arc<Mutex<crate::config::AppConfig>>,
    reconnect_notify: Arc<tokio::sync::Notify>,
    rt_handle: tokio::runtime::Handle,
) {
    let client_ws = Arc::clone(&client);
    let state_ws = Arc::clone(&state);
    let update_notify_ws = Arc::clone(&update_notify);
    let reconnect_notify_ws = Arc::clone(&reconnect_notify);
    let conn_cfg_ws = Arc::clone(&conn_cfg);
    let tray_handle_ws = tray_handle.clone();
    let _rt_handle_ws = rt_handle.clone();

    rt_handle.spawn(async move {
        loop {
            let (mode, cfg_clone) = {
                let c = conn_cfg_ws.lock().unwrap();
                (c.connection_mode.clone(), c.clone())
            };
            
            println!("[Daemon Connection Manager] Starting loop for mode: {}", mode);
            
            if mode == "mqtt" {
                tokio::select! {
                    _ = crate::client::run_mqtt_loop(cfg_clone, Arc::clone(&client_ws), Arc::clone(&state_ws), slint::Weak::default(), tray_handle_ws.clone(), Arc::clone(&update_notify_ws)) => {
                        println!("[Daemon Connection Manager] MQTT loop exited.");
                    }
                    _ = reconnect_notify_ws.notified() => {
                        println!("[Daemon Connection Manager] Reconnect notification received.");
                    }
                }
            } else if mode == "hybrid" {
                client_ws.update_credentials(
                    cfg_clone.ha_url.as_deref().unwrap_or(""),
                    cfg_clone.ha_token.as_deref().unwrap_or(""),
                );
                let mqtt_task = crate::client::run_mqtt_loop(cfg_clone.clone(), Arc::clone(&client_ws), Arc::clone(&state_ws), slint::Weak::default(), tray_handle_ws.clone(), Arc::clone(&update_notify_ws));
                let ws_task = websocket::run_websocket_daemon(Arc::clone(&client_ws), Arc::clone(&state_ws), tray_handle_ws.clone(), Arc::clone(&update_notify_ws));
                
                tokio::select! {
                    _ = mqtt_task => {
                        println!("[Daemon Connection Manager] Hybrid: MQTT loop exited.");
                    }
                    _ = ws_task => {
                        println!("[Daemon Connection Manager] Hybrid: WebSocket loop exited.");
                    }
                    _ = reconnect_notify_ws.notified() => {
                        println!("[Daemon Connection Manager] Reconnect notification received.");
                    }
                }
            } else {
                client_ws.update_credentials(
                    cfg_clone.ha_url.as_deref().unwrap_or(""),
                    cfg_clone.ha_token.as_deref().unwrap_or(""),
                );
                tokio::select! {
                    _ = websocket::run_websocket_daemon(Arc::clone(&client_ws), Arc::clone(&state_ws), tray_handle_ws.clone(), Arc::clone(&update_notify_ws)) => {
                        println!("[Daemon Connection Manager] WebSocket loop exited.");
                    }
                    _ = reconnect_notify_ws.notified() => {
                        println!("[Daemon Connection Manager] Reconnect notification received.");
                    }
                }
            }
            
            tokio::time::sleep(tokio::time::Duration::from_secs(1)).await;
        }
    });
}
