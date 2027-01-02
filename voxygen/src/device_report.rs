//! Phone device report: model, Android version, RAM, CPU cores, GPU and the
//! chosen quality level. It is written to the log file and to
//! `<userdata>/amalgam/device-report.txt`, and shown on the Android About tab.

use crate::quality::QualityLevel;
use std::path::Path;

#[derive(Clone, Debug, Default)]
pub struct DeviceReport {
    pub model: String,
    pub android: String,
    pub sdk: u32,
    pub ram_mb: u64,
    pub cores: u32,
    pub gpu: String,
}

fn getprop(key: &str) -> Option<String> {
    let output = std::process::Command::new("getprop").arg(key).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let value = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    if value.is_empty() { None } else { Some(value) }
}

fn mem_total_mb() -> u64 {
    if let Ok(text) = std::fs::read_to_string("/proc/meminfo") {
        for line in text.lines() {
            if let Some(rest) = line.strip_prefix("MemTotal:") {
                let kb: u64 = rest
                    .split_whitespace()
                    .next()
                    .and_then(|n| n.parse().ok())
                    .unwrap_or(0);
                return kb / 1024;
            }
        }
    }
    0
}

impl DeviceReport {
    /// Collect what the device tells us. On Android this uses `getprop`,
    /// `/proc/meminfo`, the CPU count and the GPU driver properties.
    pub fn detect() -> Self {
        let cores = std::thread::available_parallelism()
            .map(|n| n.get() as u32)
            .unwrap_or(1);
        let ram_mb = mem_total_mb();
        #[cfg(target_os = "android")]
        let report = {
            let model = match (getprop("ro.product.manufacturer"), getprop("ro.product.model")) {
                (Some(maker), Some(model)) => format!("{maker} {model}"),
                (None, Some(model)) => model,
                (_, None) => "Unknown Android device".to_owned(),
            };
            let android = getprop("ro.build.version.release").unwrap_or_else(|| "Unknown".into());
            let sdk = getprop("ro.build.version.sdk")
                .and_then(|s| s.parse().ok())
                .unwrap_or(0);
            // GPU renderer name: the Adreno kernel driver reports the model
            // (for example "Adreno 619"), then fall back to the driver props.
            let gpu_model = std::fs::read_to_string("/sys/class/kgsl/kgsl-3d0/gpu_model")
                .ok()
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty());
            let gpu_parts: Vec<String> = gpu_model
                .into_iter()
                .chain(
                    [
                        getprop("ro.hardware.vulkan"),
                        getprop("ro.hardware.egl"),
                        getprop("ro.board.platform"),
                    ]
                    .into_iter()
                    .flatten(),
                )
                .collect();
            let gpu = if gpu_parts.is_empty() {
                "Unknown".to_owned()
            } else {
                gpu_parts.join(" / ")
            };
            Self {
                model,
                android,
                sdk,
                ram_mb,
                cores,
                gpu,
            }
        };
        #[cfg(not(target_os = "android"))]
        let report = {
            let model = std::env::var("AMALGAM_FAKE_MODEL").unwrap_or_else(|_| "Desktop".into());
            let android = std::env::var("AMALGAM_FAKE_ANDROID").unwrap_or_else(|_| "-".into());
            let sdk = std::env::var("AMALGAM_FAKE_SDK")
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(0);
            let ram_mb = std::env::var("AMALGAM_FAKE_RAM_MB")
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(ram_mb);
            let gpu = std::env::var("AMALGAM_FAKE_GPU").unwrap_or_else(|_| "Desktop GPU".into());
            Self {
                model,
                android,
                sdk,
                ram_mb,
                cores,
                gpu,
            }
        };
        report
    }

    /// Quality level this profile should get.
    pub fn recommended_quality(&self) -> QualityLevel {
        crate::quality::pick_quality(self.ram_mb as u32, self.cores, &self.gpu)
    }

    /// Human-readable lines for the About tab, the log and the report file.
    pub fn lines(&self, chosen: Option<QualityLevel>) -> Vec<String> {
        let ram = if self.ram_mb == 0 {
            "unknown".to_owned()
        } else {
            format!("{} MB", self.ram_mb)
        };
        let mut lines = vec![
            format!("Device: {}", self.model),
            if self.sdk > 0 {
                format!("Android: {} (API {})", self.android, self.sdk)
            } else {
                format!("Android: {}", self.android)
            },
            format!("RAM: {ram}"),
            format!("CPU cores: {}", self.cores),
            format!("GPU: {}", self.gpu),
        ];
        if let Some(q) = chosen {
            lines.push(format!("Quality: {}", q.label()));
        }
        lines
    }

    pub fn write_to(&self, path: &Path, chosen: Option<QualityLevel>) {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let mut text = self.lines(chosen).join("\n");
        text.push('\n');
        let _ = std::fs::write(path, text);
    }
}
