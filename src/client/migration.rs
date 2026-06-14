use rumqttc::{AsyncClient, QoS};

pub async fn run_mqtt_migration(client: &AsyncClient, old_name: &str) {
    let old_clean = old_name.replace(|c: char| !c.is_alphanumeric(), "_").to_lowercase();
    println!("[Migration] Cleaning up old MQTT discovery topics for device: {} ({})", old_name, old_clean);
    
    let mut old_topics = vec![
        format!("homeassistant/sensor/haconnect_{}_cpu/config", old_clean),
        format!("homeassistant/sensor/haconnect_{}_ram/config", old_clean),
        format!("homeassistant/sensor/haconnect_{}_disk/config", old_clean),
        format!("homeassistant/sensor/haconnect_{}_uptime/config", old_clean),
        format!("homeassistant/sensor/haconnect_{}_cpu_power/config", old_clean),
        format!("homeassistant/sensor/haconnect_{}_cpu_temp/config", old_clean),
        format!("homeassistant/sensor/haconnect_{}_gpu/config", old_clean),
        format!("homeassistant/sensor/haconnect_{}_gpu_vram/config", old_clean),
        format!("homeassistant/sensor/haconnect_{}_gpu_power/config", old_clean),
        format!("homeassistant/sensor/haconnect_{}_gpu_temp/config", old_clean),
        format!("homeassistant/button/haconnect_{}_reboot/config", old_clean),
        format!("homeassistant/button/haconnect_{}_shutdown/config", old_clean),
        format!("homeassistant/button/haconnect_{}_notify/config", old_clean),
    ];
    
    
    let common_players = vec!["spotify", "firefox", "chrome", "vlc", "mpv", "audacious", "rhythmbox", "clementine", "kdeconnect"];
    for player in common_players {
        old_topics.push(format!("homeassistant/media_player/haconnect_{}_media_{}/config", old_clean, player));
        old_topics.push(format!("homeassistant/sensor/haconnect_{}_media_{}_state/config", old_clean, player));
        old_topics.push(format!("homeassistant/sensor/haconnect_{}_media_{}_title/config", old_clean, player));
        old_topics.push(format!("homeassistant/sensor/haconnect_{}_media_{}_artist/config", old_clean, player));
        old_topics.push(format!("homeassistant/button/haconnect_{}_media_{}_play_pause/config", old_clean, player));
        old_topics.push(format!("homeassistant/button/haconnect_{}_media_{}_next/config", old_clean, player));
        old_topics.push(format!("homeassistant/button/haconnect_{}_media_{}_previous/config", old_clean, player));
    }

    
    if let Ok(o) = tokio::process::Command::new("playerctl").arg("-l").output().await {
        let stdout = String::from_utf8_lossy(&o.stdout);
        for line in stdout.lines() {
            let player = line.trim().to_string();
            if !player.is_empty() {
                let player_clean = player.replace(|c: char| !c.is_alphanumeric(), "_").to_lowercase();
                old_topics.push(format!("homeassistant/media_player/haconnect_{}_media_{}/config", old_clean, player_clean));
                old_topics.push(format!("homeassistant/sensor/haconnect_{}_media_{}_state/config", old_clean, player_clean));
                old_topics.push(format!("homeassistant/sensor/haconnect_{}_media_{}_title/config", old_clean, player_clean));
                old_topics.push(format!("homeassistant/sensor/haconnect_{}_media_{}_artist/config", old_clean, player_clean));
                old_topics.push(format!("homeassistant/button/haconnect_{}_media_{}_play_pause/config", old_clean, player_clean));
                old_topics.push(format!("homeassistant/button/haconnect_{}_media_{}_next/config", old_clean, player_clean));
                old_topics.push(format!("homeassistant/button/haconnect_{}_media_{}_previous/config", old_clean, player_clean));
            }
        }
    }

    for topic in old_topics {
        
        let _ = client.publish(&topic, QoS::AtLeastOnce, true, vec![]).await;
    }
}
