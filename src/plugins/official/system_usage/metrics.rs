use std::fs;
use std::process::Command;
use sysinfo::{Disks, System};

pub fn setting_bool(settings: &serde_json::Value, key: &str, fallback: bool) -> bool {
    settings.get(key).and_then(|v| v.as_bool()).unwrap_or(fallback)
}

pub fn get_cpu_usage() -> f32 {
    let mut sys = System::new();
    sys.refresh_cpu_usage();
    std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
    sys.refresh_cpu_usage();
    sys.global_cpu_usage()
}

pub fn get_cpu_power() -> f32 {
    let rapl = "/sys/class/powercap/intel-rapl/intel-rapl:0/energy_uj";
    if let Ok(e1_str) = fs::read_to_string(rapl) {
        if let Ok(e1) = e1_str.trim().parse::<u64>() {
            let t1 = std::time::Instant::now();
            std::thread::sleep(std::time::Duration::from_millis(100));
            if let Ok(e2_str) = fs::read_to_string(rapl) {
                if let Ok(e2) = e2_str.trim().parse::<u64>() {
                    let dt = t1.elapsed().as_secs_f32();
                    if dt > 0.0 && e2 >= e1 {
                        return (e2 - e1) as f32 / (dt * 1_000_000.0);
                    }
                }
            }
        }
    }

    if let Ok(entries) = fs::read_dir("/sys/class/hwmon") {
        for entry in entries.flatten() {
            if let Ok(val) = fs::read_to_string(entry.path().join("power1_input")) {
                if let Ok(uw) = val.trim().parse::<f32>() {
                    return uw / 1_000_000.0;
                }
            }
        }
    }

    0.0
}

pub fn get_ram_usage() -> f32 {
    let mut sys = System::new();
    sys.refresh_memory();
    let total = sys.total_memory();
    let used = sys.used_memory();
    if total == 0 {
        return 0.0;
    }
    (used as f32 / total as f32) * 100.0
}

pub fn get_disk_usage() -> f32 {
    let disks = Disks::new_with_refreshed_list();
    for disk in disks.list() {
        if disk.mount_point() == std::path::Path::new("/") {
            let total = disk.total_space();
            let avail = disk.available_space();
            if total > 0 {
                return ((total - avail) as f32 / total as f32) * 100.0;
            }
        }
    }
    0.0
}

pub fn get_uptime() -> String {
    let secs = System::uptime();
    let days = secs / 86400;
    let hours = (secs % 86400) / 3600;
    let mins = (secs % 3600) / 60;
    if days > 0 {
        format!("{}d {}h {}m", days, hours, mins)
    } else if hours > 0 {
        format!("{}h {}m", hours, mins)
    } else {
        format!("{}m", mins)
    }
}

pub fn get_gpu_metrics() -> (f32, f32, f32) {
    if let Ok(out) = Command::new("nvidia-smi")
        .args(["--query-gpu=utilization.gpu,memory.used,memory.total,power.draw", "--format=csv,noheader,nounits"])
        .output()
    {
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout);
            let p: Vec<&str> = s.split(',').collect();
            if p.len() >= 4 {
                let util = p[0].trim().parse::<f32>().unwrap_or(0.0);
                let used = p[1].trim().parse::<f32>().unwrap_or(0.0);
                let total = p[2].trim().parse::<f32>().unwrap_or(1.0);
                let power = p[3].trim().parse::<f32>().unwrap_or(0.0);
                return (util, (used / total) * 100.0, power);
            }
        }
    }

    for idx in 0..5u8 {
        let base = format!("/sys/class/drm/card{}/device", idx);
        let util_path = format!("{}/gpu_busy_percent", base);

        if let Ok(util_str) = fs::read_to_string(&util_path) {
            let util = match util_str.trim().parse::<f32>() {
                Ok(v) => v,
                Err(_) => continue,
            };

            let vram_pct = (|| -> Option<f32> {
                let used: f32 = fs::read_to_string(format!("{}/mem_info_vram_used", base)).ok()?.trim().parse().ok()?;
                let total: f32 = fs::read_to_string(format!("{}/mem_info_vram_total", base)).ok()?.trim().parse().ok()?;
                if total > 0.0 { Some((used / total) * 100.0) } else { None }
            })().unwrap_or(0.0);

            let power = (|| -> Option<f32> {
                let hwmon_dir = format!("{}/hwmon", base);
                for entry in fs::read_dir(&hwmon_dir).ok()?.flatten() {
                    for fname in &["power1_average", "power1_input"] {
                        if let Ok(s) = fs::read_to_string(entry.path().join(fname)) {
                            if let Ok(uw) = s.trim().parse::<f32>() {
                                return Some(uw / 1_000_000.0);
                            }
                        }
                    }
                }
                None
            })().unwrap_or(0.0);

            return (util, vram_pct, power);
        }
    }

    (0.0, 0.0, 0.0)
}

pub fn read_hwmon_temp(name_fragments: &[&str]) -> f32 {
    let entries = match fs::read_dir("/sys/class/hwmon") {
        Ok(entries) => entries,
        Err(_) => return 0.0,
    };

    for entry in entries.flatten() {
        let name = fs::read_to_string(entry.path().join("name"))
            .unwrap_or_default()
            .to_lowercase();
        if !name_fragments.is_empty() && !name_fragments.iter().any(|fragment| name.contains(fragment)) {
            continue;
        }
        for index in 1..=8 {
            let path = entry.path().join(format!("temp{}_input", index));
            if let Ok(value) = fs::read_to_string(path) {
                if let Ok(milli_celsius) = value.trim().parse::<f32>() {
                    let celsius = milli_celsius / 1000.0;
                    if celsius > 0.0 && celsius < 130.0 {
                        return celsius;
                    }
                }
            }
        }
    }

    0.0
}

pub fn get_cpu_temp() -> f32 {
    read_hwmon_temp(&["k10temp", "coretemp", "cpu"])
}

pub fn get_gpu_temp() -> f32 {
    read_hwmon_temp(&["amdgpu", "nvidia", "gpu"])
}
