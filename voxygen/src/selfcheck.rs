//! Headless startup self-check (`amalgam --selfcheck`).
//!
//! Runs the startup checks that do not need a window and writes a report file
//! to `<logs>/selfcheck-report.txt`. Exit code is 0 when all checks pass.

const CONTENT_COUNT_DOC: &str = include_str!("../../docs/amalgam/CONTENT_COUNT.md");

use cpal::traits::HostTrait;
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Run the self-check and write the report. Returns the process exit code.
pub fn run(logs_dir: &Path, config_dir: &Path) -> i32 {
    let mut out = String::new();
    let mut failed = 0usize;
    let mut passed = 0usize;

    out.push_str(&format!("{} self-check report\n", common::brand::PRODUCT_NAME));
    out.push_str(&format!("time (unix): {}\n", now_unix()));
    out.push_str(&format!(
        "version: {} (engine {})\n",
        *common::util::DISPLAY_VERSION,
        common::brand::ENGINE_VERSION
    ));
    out.push_str(&format!(
        "commit: {:x} ({})\n",
        *common::util::GIT_HASH,
        *common::util::GIT_TIMESTAMP
    ));
    out.push_str(&format!(
        "os: {} {}\n",
        std::env::consts::OS,
        std::env::consts::ARCH
    ));
    out.push_str(&format!("logs dir: {}\n", logs_dir.display()));
    out.push_str(&format!("config dir: {}\n\n", config_dir.display()));

    let mut pass = |out: &mut String, label: &str, detail: String| {
        passed += 1;
        out.push_str(&format!("[PASS] {label}: {detail}\n"));
    };
    let mut fail = |out: &mut String, label: &str, detail: String| {
        failed += 1;
        out.push_str(&format!("[FAIL] {label}: {detail}\n"));
    };

    // Logs folder is writable.
    match fs::create_dir_all(logs_dir)
        .and_then(|_| fs::write(logs_dir.join(".selfcheck-write-test"), b"ok"))
        .and_then(|_| fs::remove_file(logs_dir.join(".selfcheck-write-test")))
    {
        Ok(()) => pass(&mut out, "logs dir", "writable".to_string()),
        Err(e) => fail(&mut out, "logs dir", format!("not writable: {e}")),
    }

    // Config folder is present or can be created.
    match fs::create_dir_all(config_dir) {
        Ok(()) => pass(&mut out, "config dir", "ready".to_string()),
        Err(e) => fail(&mut out, "config dir", format!("cannot create: {e}")),
    }

    // Settings load with the client code.
    match std::panic::catch_unwind(|| crate::settings::Settings::load(config_dir)) {
        Ok(settings) => pass(
            &mut out,
            "settings",
            format!(
                "loaded, language {}, audio {:?}",
                settings.language.selected_language, settings.audio.output
            ),
        ),
        Err(_) => fail(&mut out, "settings", "settings load panicked".to_string()),
    }

    // Asset directory the running client uses (next to the exe in a package).
    let assets_dir: PathBuf = common::assets::ASSETS_PATH.clone();
    if assets_dir.join("voxygen/i18n").is_dir()
        && assets_dir.join("common").is_dir()
        && assets_dir.join("world").is_dir()
    {
        pass(&mut out, "assets", format!("dir {}", assets_dir.display()));
    } else {
        fail(
            &mut out,
            "assets",
            format!("dir {} is missing key folders", assets_dir.display()),
        );
    }

    // Shader and layout guard: no bind group 4 or higher (max_bind_groups = 4
    // GPUs fail at shader module creation).
    {
        fn scan_shaders(dir: &Path, re: &regex::Regex, count: &mut usize, bad: &mut Vec<String>) {
            let Ok(entries) = fs::read_dir(dir) else {
                return;
            };
            for entry in entries.filter_map(Result::ok) {
                let path = entry.path();
                if path.is_dir() {
                    scan_shaders(&path, re, count, bad);
                } else if path.extension().is_some_and(|e| e == "glsl") {
                    *count += 1;
                    let text = fs::read_to_string(&path).unwrap_or_default();
                    for (i, line) in text.lines().enumerate() {
                        for cap in re.captures_iter(line) {
                            let n: u32 = cap[1].parse().unwrap_or(0);
                            if n >= 4 {
                                bad.push(format!(
                                    "{}:{}: set = {n}",
                                    path.display(),
                                    i + 1
                                ));
                            }
                        }
                    }
                }
            }
        }
        let shader_dir = assets_dir.join("voxygen/shaders");
        let re = regex::Regex::new(r"set\s*=\s*(\d+)").expect("shader set regex");
        let mut count = 0usize;
        let mut bad = Vec::new();
        scan_shaders(&shader_dir, &re, &mut count, &mut bad);
        if count == 0 {
            fail(
                &mut out,
                "shader bind groups",
                format!("no shaders found in {}", shader_dir.display()),
            );
        } else if bad.is_empty() {
            pass(
                &mut out,
                "shader bind groups",
                format!("{count} shader files, all sets <= 3"),
            );
        } else {
            fail(
                &mut out,
                "shader bind groups",
                format!("bind group 4 or higher: {}", bad.join("; ")),
            );
        }
    }

    // Every locale bundle loads exactly as the client loads it.
    let mut i18n_ok = true;
    let mut i18n_detail = String::new();
    let list = std::panic::catch_unwind(|| i18n::list_localizations());
    match list {
        Ok(list) if !list.is_empty() => {
            let mut loaded = 0usize;
            let mut bad = Vec::new();
            for meta in &list {
                let code = meta.language_identifier.clone();
                let code_load = code.clone();
                let res =
                    std::panic::catch_unwind(move || i18n::LocalizationHandle::load(&code_load));
                match res {
                    Ok(Ok(_)) => loaded += 1,
                    Ok(Err(e)) => bad.push(format!("{code}: {e:?}")),
                    Err(_) => bad.push(format!("{code}: load panicked")),
                }
            }
            if bad.is_empty() {
                i18n_detail = format!("{loaded} locale bundles loaded");
            } else {
                i18n_ok = false;
                i18n_detail = format!("{} failed: {}", bad.len(), bad.join("; "));
            }
        },
        Ok(_) => {
            i18n_ok = false;
            i18n_detail = "no locales found".to_string();
        },
        Err(_) => {
            i18n_ok = false;
            i18n_detail = "locale list panicked".to_string();
        },
    }
    if i18n_ok {
        pass(&mut out, "i18n", i18n_detail);
    } else {
        fail(&mut out, "i18n", i18n_detail);
    }

    // Graphics adapters (no window, no surface). Report max bind groups.
    let adapters = std::panic::catch_unwind(|| {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::from_env_or_default());
        instance
            .enumerate_adapters(wgpu::Backends::all())
            .into_iter()
            .map(|a| {
                let info = a.get_info();
                let max_bind_groups = a.limits().max_bind_groups;
                (
                    format!(
                        "{} ({:?}, {:?}) max_bind_groups={}",
                        info.name, info.backend, info.device_type, max_bind_groups
                    ),
                    max_bind_groups,
                )
            })
            .collect::<Vec<_>>()
    });
    match adapters {
        Ok(list) if !list.is_empty() => {
            let lowest = list.iter().map(|(_, n)| *n).min().unwrap_or(0);
            crate::startup_log::set_gpu(list[0].0.clone());
            let detail = list
                .iter()
                .map(|(s, _)| s.clone())
                .collect::<Vec<_>>()
                .join("; ");
            if lowest >= 4 {
                pass(&mut out, "gpu adapter", detail);
            } else {
                fail(
                    &mut out,
                    "gpu adapter",
                    format!("max_bind_groups {lowest} is below 4: {detail}"),
                );
            }
        },
        Ok(_) => fail(&mut out, "gpu adapter", "no adapters found".to_string()),
        Err(_) => fail(&mut out, "gpu adapter", "adapter list panicked".to_string()),
    }

    // Audio output device (no stream is opened).
    match std::panic::catch_unwind(|| {
        cpal::default_host()
            .default_output_device()
            .map(|_| "default output device present".to_string())
    }) {
        Ok(Some(name)) => pass(&mut out, "audio", name),
        Ok(None) => out.push_str("[INFO] audio: no default output device (audio off is allowed)\n"),
        Err(_) => out.push_str("[INFO] audio: device query panicked (audio off is allowed)\n"),
    }

    // World assets needed for world load.
    if assets_dir.join("world/map/veloren_0_18_0_0.bin").is_file() {
        pass(
            &mut out,
            "world assets",
            "default world map present".to_string(),
        );
    } else {
        fail(
            &mut out,
            "world assets",
            "default world map not found".to_string(),
        );
    }
    let content_overworld = CONTENT_COUNT_DOC
        .lines()
        .find_map(|line| line.strip_prefix("**Overworld subtotal: "))
        .and_then(|line| line.strip_suffix("**"))
        .unwrap_or("unknown");
    let content_total = CONTENT_COUNT_DOC
        .lines()
        .find_map(|line| line.strip_prefix("**Whole game total: "))
        .and_then(|line| line.strip_suffix("**"))
        .unwrap_or("unknown");
    out.push_str(&format!(
        "[INFO] content: overworld subtotal {content_overworld}, whole game total {content_total} (docs/amalgam/CONTENT_COUNT.md)\n"
    ));
    out.push_str("[INFO] window: skipped, selfcheck never opens a window\n");
    out.push_str("[INFO] world load: full world load needs a game session\n");

    let result = if failed == 0 { "PASS" } else { "FAIL" };
    out.push_str(&format!(
        "\nRESULT: {result} ({} passed, {failed} failed)\n",
        passed
    ));

    let report_path = logs_dir.join("selfcheck-report.txt");
    let write_res = fs::create_dir_all(logs_dir)
        .and_then(|_| {
            let mut f = fs::File::create(&report_path)?;
            f.write_all(out.as_bytes())?;
            f.flush()
        });
    println!("{out}");
    match write_res {
        Ok(()) => println!("Self-check report written to: {}", report_path.display()),
        Err(e) => println!("Could not write self-check report: {e}"),
    }

    if failed == 0 { 0 } else { 1 }
}
