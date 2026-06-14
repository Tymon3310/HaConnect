
use crate::client::HaClient;
use crate::ipc::{IpcRequest, IpcStateUpdate};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt};

async fn try_daemon_command(action: &str, args: &[String]) -> Result<bool, Box<dyn std::error::Error>> {
    let socket_path = "haconnect.sock";
    let stream = match tokio::net::UnixStream::connect(socket_path).await {
        Ok(s) => s,
        Err(_) => return Ok(false),
    };

    let (read_half, mut write_half) = stream.into_split();
    let mut reader = tokio::io::BufReader::new(read_half);

    match action {
        "status" => {
            let mut line = String::new();
            reader.read_line(&mut line).await?;
            let update: IpcStateUpdate = serde_json::from_str(&line)?;
            println!("[CLI Status] Connected via Daemon");
            println!("[Daemon Status] Connection Mode: {}", update.settings_connection_mode);
            println!("[Daemon Status] HA Server/MQTT: {}", update.settings_target_endpoint);
            println!("[Daemon Status] HA Status: {}", update.connection_status);
            println!("[Daemon Status] Host CPU: {:.1}% | RAM: {:.1}% | Disk: {:.1}%", update.system_cpu, update.system_ram, update.system_disk);
            println!("[Daemon Status] Host Uptime: {}", update.system_uptime);
            if !update.media_title.is_empty() && update.media_title != "Nothing playing" {
                println!("[Daemon Status] Media Playing: {} - {}", update.media_title, update.media_artist);
            }
            Ok(true)
        }
        "list" => {
            let mut line = String::new();
            reader.read_line(&mut line).await?;
            let update: IpcStateUpdate = serde_json::from_str(&line)?;
            println!("[CLI List] Listing entities registered in Daemon:");
            println!("{:<40} | {:<10} | {}", "Entity ID", "State", "Friendly Name");
            println!("{:-<40}-+-{:-<10}-+-{:-<30}", "", "", "");
            for entity in update.entities {
                println!("{:<40} | {:<10} | {}", entity.id, entity.state, entity.name);
            }
            Ok(true)
        }
        "toggle" => {
            if args.len() < 3 {
                println!("[CLI Error] Please provide an entity ID (e.g., light.desk_light)");
                return Ok(true);
            }
            let entity_id = &args[2];
            let req = IpcRequest::Toggle { entity_id: entity_id.clone() };
            let mut req_str = serde_json::to_string(&req)?;
            req_str.push('\n');
            write_half.write_all(req_str.as_bytes()).await?;
            println!("[CLI Toggle] Command sent to daemon targeting: {}", entity_id);
            Ok(true)
        }
        _ => {
            Ok(false)
        }
    }
}

pub async fn run_cli(args: &[String], client: &HaClient) {
    if args.len() < 2 {
        println!("[CLI Error] No command provided.");
        println!("Available commands: status, list, toggle <entity_id>");
        return;
    }

    let action = &args[1];

    match try_daemon_command(action, args).await {
        Ok(true) => return,
        Ok(false) => {
            println!("[CLI] Daemon is offline. Falling back to direct Home Assistant HTTP/REST...");
        }
        Err(e) => {
            eprintln!("[CLI Warning] Daemon communication error: {}. Falling back to HTTP/REST...", e);
        }
    }

    match action.as_str() {
        "status" => {
            let cpu_load = format!("{:.1}", crate::plugins::official::system_usage::metrics::get_cpu_usage());
            println!("[CLI Status] Target Backend: {}", client.get_url());
            println!("[CLI Status] Host System CPU Load: {}%", cpu_load);
        }
        "list" => {
            println!("[CLI List] Fetching entities from Home Assistant...");
            match client.fetch_entities().await {
                Ok(entities) => {
                    println!("{:<40} | {:<10} | {}", "Entity ID", "State", "Friendly Name");
                    println!("{:-<40}-+-{:-<10}-+-{:-<30}", "", "", "");
                    for entity in entities {
                        let friendly_name = entity.attributes.friendly_name.unwrap_or_else(|| entity.entity_id.clone());
                        println!("{:<40} | {:<10} | {}", entity.entity_id, entity.state, friendly_name);
                    }
                }
                Err(e) => eprintln!("[CLI Error] Failed to fetch entities: {}", e),
            }
        }
        "toggle" => {
            if args.len() < 3 {
                println!("[CLI Error] Please provide an entity ID (e.g., light.desk_light)");
                return;
            }
            let entity = &args[2];
            println!("[CLI Toggle] Requesting toggle targeting: {}...", entity);
            match client.post_toggle(entity).await {
                Ok(_) => println!("[CLI Toggle] Command dispatched successfully."),
                Err(e) => eprintln!("[CLI Error] Execution failed: {}", e),
            }
        }
        _ => {
            println!("[CLI Error] Unknown CLI command: '{}'", action);
            println!("Available commands: status, list, toggle <entity_id>");
        }
    }
}
