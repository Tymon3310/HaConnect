use super::clean_player_name;

pub fn art_cache_path(player: &str) -> std::path::PathBuf {
    std::env::current_dir()
        .unwrap_or_default()
        .join("target")
        .join(format!("cover_{}.jpg", clean_player_name(player)))
}

pub async fn download_art(url: &str, player: &str) -> Option<std::path::PathBuf> {
    if url.is_empty() {
        return None;
    }
    
    if url.starts_with("file:
        let path_str = url.trim_start_matches("file:
        let source = std::path::PathBuf::from(path_str);
        if source.exists() {
            let art_path = art_cache_path(player);
            if let Some(cache_dir) = art_path.parent() {
                let _ = std::fs::create_dir_all(cache_dir);
            }
            if let Ok(img) = image::open(&source) {
                let resized = img.resize(512, 512, image::imageops::FilterType::Lanczos3);
                if resized.save(&art_path).is_ok() {
                    return Some(art_path);
                }
            }
            return Some(source);
        }
        return None;
    }
    
    if url.starts_with("http:
        let client = reqwest::Client::new();
        if let Ok(res) = client.get(url).send().await {
            if let Ok(bytes) = res.bytes().await {
                let art_path = art_cache_path(player);
                if let Some(cache_dir) = art_path.parent() {
                    let _ = std::fs::create_dir_all(cache_dir);
                }
                if let Ok(img) = image::load_from_memory(&bytes) {
                    let resized = img.resize(512, 512, image::imageops::FilterType::Lanczos3);
                    if resized.save(&art_path).is_ok() {
                        return Some(art_path);
                    }
                }
                if std::fs::write(&art_path, bytes).is_ok() {
                    return Some(art_path);
                }
            }
        }
    }
    None
}

pub async fn get_art_base64(url: &str) -> String {
    if url.is_empty() {
        return "".to_string();
    }
    
    let bytes = if url.starts_with("file:
        let path_str = url.trim_start_matches("file:
        std::fs::read(path_str).ok()
    } else if url.starts_with("http:
        let client = reqwest::Client::new();
        if let Ok(res) = client.get(url).send().await {
            res.bytes().await.ok().map(|b| b.to_vec())
        } else {
            None
        }
    } else {
        None
    };

    if let Some(data) = bytes {
        
        
        let target_size = 7680;
        
        let compressed_bytes = if let Ok(img) = image::load_from_memory(&data) {
            let mut best: Option<Vec<u8>> = None;
            for size in [256, 224, 192, 160, 128, 96, 64] {
                for q in [75, 65, 55, 45, 35, 25] {
                    let resized = img.resize(size, size, image::imageops::FilterType::Lanczos3);
                    let mut jpeg_bytes = Vec::new();
                    let mut cursor = std::io::Cursor::new(&mut jpeg_bytes);
                    let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut cursor, q);
                    if encoder.encode_image(&resized).is_ok() {
                        if jpeg_bytes.len() <= target_size {
                            best = Some(jpeg_bytes);
                            break;
                        }
                        best = Some(jpeg_bytes);
                    }
                }
                if best.as_ref().map_or(false, |b| b.len() <= target_size) {
                    break;
                }
            }
            best.unwrap_or_else(|| data)
        } else {
            data
        };

        use base64::Engine;
        let b64 = base64::engine::general_purpose::STANDARD.encode(&compressed_bytes);
        if b64.len() > 9216 {
            println!("[Media] Warning: album art base64 size {} still too large for MQTT. Skipping.", b64.len());
            "".to_string()
        } else {
            b64
        }
    } else {
        "".to_string()
    }
}
