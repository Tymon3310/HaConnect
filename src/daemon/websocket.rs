use crate::client::HaClient;
use crate::models::{AppState, Entity, HaIncomingMessage, HaStateResponse};
use crate::tray::HaTray;
use futures_util::{SinkExt, StreamExt};
use serde_json::json;
use std::sync::{Arc, Mutex};
use tokio_tungstenite::{connect_async, tungstenite::protocol::Message};

pub async fn run_websocket_daemon(
    client: Arc<HaClient>,
    state: Arc<Mutex<AppState>>,
    _tray_handle: ksni::Handle<HaTray>,
    update_notify: Arc<tokio::sync::Notify>,
) {
    loop {
        let ws_url = client.get_ws_url();
        let mut should_trigger_connecting = false;
        {
            let mut s = state.lock().unwrap();
            if s.connection_status == "Offline" || s.connection_status == "Error!" {
                s.connection_status = "Connecting...".to_string();
                should_trigger_connecting = true;
            }
        }
        
        if should_trigger_connecting {
            update_notify.notify_waiters();
        }

        match connect_async(&ws_url).await {
            Ok((ws_stream, _)) => {
                println!("[Daemon WebSocket] TCP connection established. Performing handshake...");
                let (mut write, mut read) = ws_stream.split();
                
                if let Some(Ok(Message::Text(msg))) = read.next().await {
                    match serde_json::from_str::<HaIncomingMessage>(&msg) {
                        Ok(HaIncomingMessage::AuthRequired { .. }) => {
                            let auth_payload = json!({
                                "type": "auth",
                                "access_token": client.token
                            });
                            if let Err(e) = write.send(Message::Text(auth_payload.to_string().into())).await {
                                eprintln!("[Daemon WebSocket] Failed to send auth token: {}", e);
                                tokio::time::sleep(tokio::time::Duration::from_secs(5)).await;
                                continue;
                            }
                        }
                        other => {
                            eprintln!("[Daemon WebSocket] Unexpected greeting message: {:?}", other);
                            tokio::time::sleep(tokio::time::Duration::from_secs(5)).await;
                            continue;
                        }
                    }
                }

                if let Some(Ok(Message::Text(msg))) = read.next().await {
                    match serde_json::from_str::<HaIncomingMessage>(&msg) {
                        Ok(HaIncomingMessage::AuthOk { ha_version }) => {
                            println!("[Daemon WebSocket] Authenticated successfully with HA v{}", ha_version);
                        }
                        other => {
                            eprintln!("[Daemon WebSocket] Authentication failed: {:?}", other);
                            tokio::time::sleep(tokio::time::Duration::from_secs(5)).await;
                            continue;
                        }
                    }
                }

                {
                    let mut s = state.lock().unwrap();
                    s.connection_status = "Connected".to_string();
                }
                update_notify.notify_waiters();

                let get_states_msg = json!({
                    "id": 1,
                    "type": "get_states"
                });
                if let Err(e) = write.send(Message::Text(get_states_msg.to_string().into())).await {
                    eprintln!("[Daemon WebSocket] Failed to request states: {}", e);
                    continue;
                }

                let subscribe_msg = json!({
                    "id": 2,
                    "type": "subscribe_events",
                    "event_type": "state_changed"
                });
                if let Err(e) = write.send(Message::Text(subscribe_msg.to_string().into())).await {
                    eprintln!("[Daemon WebSocket] Failed to subscribe to events: {}", e);
                    continue;
                }

                while let Some(res) = read.next().await {
                    match res {
                        Ok(Message::Text(text)) => {
                            match serde_json::from_str::<HaIncomingMessage>(&text) {
                                Ok(HaIncomingMessage::ResultMsg { id, success, result, error }) => {
                                    if id == 1 && success {
                                        if let Some(val) = result {
                                            if let Ok(raw_states) = serde_json::from_value::<Vec<HaStateResponse>>(val) {
                                                let mut new_entities = Vec::new();
                                                for s in raw_states {
                                                    let entity_type = s.entity_id.split('.').next().unwrap_or("other").to_string();
                                                    let friendly_name = s.attributes.friendly_name.clone().unwrap_or_else(|| s.entity_id.clone());
                                                    new_entities.push(Entity {
                                                        id: s.entity_id,
                                                        name: friendly_name,
                                                        state: s.state,
                                                        entity_type,
                                                    });
                                                }
                                                {
                                                    let mut s = state.lock().unwrap();
                                                    s.entities = new_entities;
                                                }
                                                update_notify.notify_waiters();
                                            }
                                        }
                                    } else if !success {
                                        eprintln!("[Daemon WebSocket] HA error for msg {}: {:?}", id, error);
                                    }
                                }
                                Ok(HaIncomingMessage::EventMsg { event, .. }) => {
                                    if event.event_type == "state_changed" {
                                        if let Some(new_state) = event.data.new_state {
                                            let entity_id = event.data.entity_id;
                                            {
                                                let mut s = state.lock().unwrap();
                                                if let Some(ent) = s.entities.iter_mut().find(|e| e.id == entity_id) {
                                                    ent.state = new_state.state;
                                                    if let Some(fname) = new_state.attributes.friendly_name {
                                                        ent.name = fname;
                                                    }
                                                } else {
                                                    let entity_type = entity_id.split('.').next().unwrap_or("other").to_string();
                                                    let friendly_name = new_state.attributes.friendly_name.clone().unwrap_or_else(|| entity_id.clone());
                                                    s.entities.push(Entity {
                                                        id: entity_id,
                                                        name: friendly_name,
                                                        state: new_state.state,
                                                        entity_type,
                                                    });
                                                }
                                            }
                                            update_notify.notify_waiters();
                                        }
                                    }
                                }
                                _ => {}
                            }
                        }
                        Ok(_) => {}
                        Err(e) => {
                            eprintln!("[Daemon WebSocket] Loop error: {}", e);
                            break;
                        }
                    }
                }
            }
            Err(e) => {
                eprintln!("[Daemon WebSocket] Connection failed: {}. Retrying in 5s...", e);
                {
                    let mut s = state.lock().unwrap();
                    s.connection_status = "Offline".to_string();
                }
                update_notify.notify_waiters();
                tokio::time::sleep(tokio::time::Duration::from_secs(5)).await;
            }
        }
    }
}
