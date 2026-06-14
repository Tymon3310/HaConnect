pub async fn get_player_metadata(player: &str) -> (String, String, String, String, String, f32, f32, f32) {
    
    
    let status_out = tokio::process::Command::new("playerctl")
        .args(["-p", player, "status"])
        .output()
        .await;
    let status = if let Ok(o) = status_out {
        String::from_utf8_lossy(&o.stdout).trim().to_string()
    } else {
        "Stopped".to_string()
    };

    
    let title_out = tokio::process::Command::new("playerctl")
        .args(["-p", player, "metadata", "xesam:title"])
        .output()
        .await;
    let title = if let Ok(o) = title_out {
        let t = String::from_utf8_lossy(&o.stdout).trim().to_string();
        if t.is_empty() { "Unknown Title".to_string() } else { t }
    } else {
        "Unknown Title".to_string()
    };

    
    let artist_out = tokio::process::Command::new("playerctl")
        .args(["-p", player, "metadata", "xesam:artist"])
        .output()
        .await;
    let artist = if let Ok(o) = artist_out {
        String::from_utf8_lossy(&o.stdout).trim().to_string()
    } else {
        "".to_string()
    };

    let album_out = tokio::process::Command::new("playerctl")
        .args(["-p", player, "metadata", "xesam:album"])
        .output()
        .await;
    let album = if let Ok(o) = album_out {
        String::from_utf8_lossy(&o.stdout).trim().to_string()
    } else {
        "".to_string()
    };

    
    let art_out = tokio::process::Command::new("playerctl")
        .args(["-p", player, "metadata", "mpris:artUrl"])
        .output()
        .await;
    let art_url = if let Ok(o) = art_out {
        String::from_utf8_lossy(&o.stdout).trim().to_string()
    } else {
        "".to_string()
    };

    
    let volume_out = tokio::process::Command::new("playerctl")
        .args(["-p", player, "volume"])
        .output()
        .await;
    let volume = if let Ok(o) = volume_out {
        let v_str = String::from_utf8_lossy(&o.stdout).trim().to_string();
        v_str.parse().unwrap_or(1.0)
    } else {
        1.0
    };

    let position_out = tokio::process::Command::new("playerctl")
        .args(["-p", player, "position"])
        .output()
        .await;
    let position = if let Ok(o) = position_out {
        let p_str = String::from_utf8_lossy(&o.stdout).trim().to_string();
        p_str.parse::<f32>().unwrap_or(0.0)
    } else {
        0.0
    };

    
    let duration_out = tokio::process::Command::new("playerctl")
        .args(["-p", player, "metadata", "mpris:length"])
        .output()
        .await;
    let duration = if let Ok(o) = duration_out {
        let d_str = String::from_utf8_lossy(&o.stdout).trim().to_string();
        if let Ok(dur) = d_str.parse::<f32>() {
            dur / 1_000_000.0 
        } else {
            0.0
        }
    } else {
        0.0
    };

    (status, title, artist, album, art_url, volume, position, duration)
}
