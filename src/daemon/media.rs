pub fn run_media_action(player: &str, action: &str) {
    if action.starts_with("seek:") {
        if let Ok(pos) = action.strip_prefix("seek:").unwrap_or("").parse::<f32>() {
            let _ = std::process::Command::new("playerctl")
                .arg("-p")
                .arg(player)
                .arg("position")
                .arg(format!("{:.2}", pos.max(0.0)))
                .status();
        }
    } else if action.starts_with("open:") {
        let media_id = action.strip_prefix("open:").unwrap_or("").trim();
        if !media_id.is_empty() {
            let _ = std::process::Command::new("playerctl")
                .arg("-p")
                .arg(player)
                .arg("open")
                .arg(media_id)
                .status();
        }
    } else {
        let act_arg = if action == "play-pause" { "play-pause" } else { action };
        let _ = std::process::Command::new("playerctl")
            .arg("-p")
            .arg(player)
            .arg(act_arg)
            .status();
    }
}

pub fn set_media_volume(player: &str, volume: f32) {
    let vol_str = format!("{:.2}", volume.clamp(0.0, 1.0));
    let _ = std::process::Command::new("playerctl")
        .arg("-p")
        .arg(player)
        .arg("volume")
        .arg(vol_str)
        .status();
}
