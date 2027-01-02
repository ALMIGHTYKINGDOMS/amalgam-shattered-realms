//! Android entry point for Amalgam: The Shattered Realms.
//!
//! `android_main` is called by `android-activity` on the Android UI thread.
//! It prepares the app-private folders, extracts the asset archive from the APK
//! on first run, then starts the shared Voxygen application loop.

use flate2::read::DeflateDecoder;
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Seek, SeekFrom, Write},
    path::{Component, Path, PathBuf},
    time::Instant,
};
use winit::platform::android::activity::AndroidApp;

const EXTRACT_MARKER: &str = ".assets_extracted";

fn boot_log(files_dir: &Path, message: &str) {
    eprintln!("[amalgam] {message}");
    let log_path = files_dir.join("amalgam-boot.log");
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&log_path) {
        let _ = writeln!(file, "{message}");
        let _ = file.sync_data();
    }
    // Same rolling startup log voxygen writes to, so the last line before a
    // crash shows how far startup got.
    let startup = files_dir.join("userdata").join("amalgam").join("startup.log");
    if let Some(dir) = startup.parent() {
        let _ = fs::create_dir_all(dir);
    }
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&startup) {
        let _ = writeln!(file, "[glue] {message}");
        let _ = file.sync_data();
    }
}

fn prop(key: &str) -> String {
    std::process::Command::new("getprop")
        .arg(key)
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "unknown".to_owned())
}

fn ram_mb() -> u64 {
    fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|text| {
            text.lines().find_map(|line| {
                line.strip_prefix("MemTotal:")?
                    .split_whitespace()
                    .next()?
                    .parse::<u64>()
                    .ok()
            })
        })
        .map(|kb| kb / 1024)
        .unwrap_or(0)
}

/// Rotate the old startup log and record the device at the top of the new one.
/// Also returns the previous startup log text when the last run did not exit
/// cleanly (the run marker was left behind).
fn prepare_logs(files_dir: &Path) -> Option<String> {
    let dir = files_dir.join("userdata").join("amalgam");
    let _ = fs::create_dir_all(&dir);
    let startup = dir.join("startup.log");
    let prev = dir.join("startup-last.log");
    let marker = dir.join("run.marker");
    let suspended = dir.join("suspended.ok");
    // Clean exit removes the marker; a normal background/OS kill leaves the
    // suspended marker. Only an unclean stop counts as a crash.
    let crashed = marker.exists() && !suspended.exists();
    let _ = fs::remove_file(&suspended);
    let old_log = fs::read_to_string(&startup).unwrap_or_default();
    if crashed && !old_log.is_empty() {
        let _ = fs::write(&prev, &old_log);
        // Keep any panic text from the crashed run with the old log, then
        // clear it so the next crash file only holds new text.
        let panic_file = dir.join("crash-panic.txt");
        let panic_text = fs::read_to_string(&panic_file).unwrap_or_default();
        let mut pending = String::new();
        pending.push_str("Previous run did not exit cleanly.
Last startup log:
");
        pending.push_str(&old_log);
        if !panic_text.trim().is_empty() {
            pending.push_str("
Panic text:
");
            pending.push_str(&panic_text);
        }
        let _ = fs::write(dir.join("crash-pending.txt"), &pending);
        let _ = fs::remove_file(&panic_file);
    } else {
        let _ = fs::remove_file(dir.join("crash-pending.txt"));
        let _ = fs::remove_file(dir.join("crash-panic.txt"));
    }
    let _ = fs::write(&startup, "");
    let _ = fs::write(&marker, "running");
    boot_log(
        files_dir,
        &format!(
            "device: model={} / {} android={} sdk={} abi={} ram_mb={} cores={} gpu_vulkan={} gpu_egl={} board={}",
            prop("ro.product.manufacturer"),
            prop("ro.product.model"),
            prop("ro.build.version.release"),
            prop("ro.build.version.sdk"),
            prop("ro.product.cpu.abi"),
            ram_mb(),
            std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1),
            prop("ro.hardware.vulkan"),
            prop("ro.hardware.egl"),
            prop("ro.board.platform"),
        ),
    );
    if crashed {
        Some(fs::read_to_string(dir.join("crash-pending.txt")).unwrap_or_default())
    } else {
        None
    }
}

fn read_u16(data: &[u8], offset: usize) -> Option<u16> {
    let bytes: [u8; 2] = data.get(offset..offset + 2)?.try_into().ok()?;
    Some(u16::from_le_bytes(bytes))
}

fn read_u32(data: &[u8], offset: usize) -> Option<u32> {
    let bytes: [u8; 4] = data.get(offset..offset + 4)?.try_into().ok()?;
    Some(u32::from_le_bytes(bytes))
}

/// Find the End Of Central Directory record at the end of a zip file.
fn find_eocd<R: Read + Seek>(reader: &mut R) -> io::Result<(u64, usize)> {
    let file_len = reader.seek(SeekFrom::End(0))?;
    if file_len < 22 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "asset archive is too small",
        ));
    }
    let search_len = file_len.min(22 + 65535);
    let start = file_len - search_len;
    reader.seek(SeekFrom::Start(start))?;
    let mut tail = vec![0u8; search_len as usize];
    reader.read_exact(&mut tail)?;
    // End of central directory signature 0x06054b50, scan backwards.
    if let Some(pos) = tail
        .windows(4)
        .rposition(|window| window == [0x50, 0x4b, 0x05, 0x06])
    {
        let central_offset = read_u32(&tail, pos + 16)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "bad EOCD offset"))?
            as u64;
        let entry_count = read_u16(&tail, pos + 10)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "bad EOCD count"))?
            as usize;
        Ok((central_offset, entry_count))
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "asset archive has no EOCD record",
        ))
    }
}

fn safe_relative_path(name: &str) -> Option<PathBuf> {
    let path = Path::new(name);
    let mut clean = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => clean.push(part),
            Component::CurDir => {},
            _ => return None,
        }
    }
    if clean.as_os_str().is_empty() {
        None
    } else {
        Some(clean)
    }
}

/// Extract every file of the asset zip into `dest_dir`.
fn extract_zip<R: Read + Seek>(reader: &mut R, dest_dir: &Path, files_dir: &Path) -> io::Result<()> {
    let (central_offset, entry_count) = find_eocd(reader)?;
    let mut last_progress = Instant::now();

    // Read the whole central directory (small compared to the assets).
    reader.seek(SeekFrom::Start(central_offset))?;
    let mut central_header = [0u8; 46];
    let mut extracted_files = 0usize;
    for _ in 0..entry_count {
        reader.read_exact(&mut central_header)?;
        if &central_header[0..4] != b"PK\x01\x02" {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "bad zip central directory entry",
            ));
        }
        let method = read_u16(&central_header, 10).unwrap_or(0xffff);
        let compressed_size = read_u32(&central_header, 20).unwrap_or(0) as u64;
        let uncompressed_size = read_u32(&central_header, 24).unwrap_or(0) as u64;
        let name_len = read_u16(&central_header, 28).unwrap_or(0) as usize;
        let extra_len = read_u16(&central_header, 30).unwrap_or(0) as usize;
        let comment_len = read_u16(&central_header, 32).unwrap_or(0) as usize;
        let local_offset = read_u32(&central_header, 42).unwrap_or(0) as u64;

        let mut name_bytes = vec![0u8; name_len];
        reader.read_exact(&mut name_bytes)?;
        let mut skip = vec![0u8; extra_len + comment_len];
        reader.read_exact(&mut skip)?;
        let name = String::from_utf8_lossy(&name_bytes).replace('\\', "/");

        // Progress heartbeat during the first-run extraction, so the startup
        // log shows the app is working and not hung.
        if extracted_files % 100 == 0 || last_progress.elapsed().as_secs() >= 1 {
            last_progress = Instant::now();
            boot_log(
                files_dir,
                &format!(
                    "extracting assets: {}/{} files ({}%)",
                    extracted_files,
                    entry_count,
                    (extracted_files * 100).checked_div(entry_count).unwrap_or(0)
                ),
            );
        }

        let Some(relative) = safe_relative_path(&name) else {
            continue;
        };
        let out_path = dest_dir.join(&relative);
        if name.ends_with('/') {
            fs::create_dir_all(&out_path)?;
            continue;
        }
        if let Some(parent) = out_path.parent() {
            fs::create_dir_all(parent)?;
        }

        // Read the local file header to find where the data starts.
        let current_pos = reader.stream_position()?;
        reader.seek(SeekFrom::Start(local_offset))?;
        let mut local_header = [0u8; 30];
        reader.read_exact(&mut local_header)?;
        if &local_header[0..4] != b"PK\x03\x04" {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "bad zip local header",
            ));
        }
        let local_name_len = read_u16(&local_header, 26).unwrap_or(0) as u64;
        let local_extra_len = read_u16(&local_header, 28).unwrap_or(0) as u64;
        reader.seek(SeekFrom::Start(
            local_offset + 30 + local_name_len + local_extra_len,
        ))?;

        let mut output = File::create(&out_path)?;
        match method {
            0 => {
                // Stored (no compression).
                let mut remaining = compressed_size;
                let mut buffer = [0u8; 64 * 1024];
                while remaining > 0 {
                    let to_read = remaining.min(buffer.len() as u64) as usize;
                    reader.read_exact(&mut buffer[..to_read])?;
                    output.write_all(&buffer[..to_read])?;
                    remaining -= to_read as u64;
                }
            },
            8 => {
                // Deflate.
                let mut decoder = DeflateDecoder::new(reader.by_ref().take(compressed_size));
                io::copy(&mut decoder, &mut output)?;
            },
            other => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("unsupported zip method {other} for {name}"),
                ));
            },
        }
        let _ = uncompressed_size;
        extracted_files += 1;

        // Return to the next central directory entry.
        reader.seek(SeekFrom::Start(current_pos))?;
    }
    eprintln!("[amalgam] extracted {extracted_files} asset files");
    Ok(())
}

/// Extract the asset archive from the APK into `assets_dir` when needed.
fn ensure_assets(app: &AndroidApp, files_dir: &Path, assets_dir: &Path) -> Result<(), String> {
    let mut asset = {
        let manager = app.asset_manager();
        manager
            .open(c"assets.zip")
            .ok_or_else(|| "assets.zip is missing from the APK".to_string())?
    };
    let archive_len = asset.length();
    let marker_path = assets_dir.join(EXTRACT_MARKER);
    let archive_key = format!("{archive_len}");
    let already_extracted = fs::read_to_string(&marker_path)
        .map(|existing| existing.trim() == archive_key)
        .unwrap_or(false)
        && assets_dir.join("common").is_dir()
        && assets_dir.join("voxygen").is_dir();

    if already_extracted {
        boot_log(files_dir, "assets already extracted, skipping");
        return Ok(());
    }

    boot_log(
        files_dir,
        &format!("extracting assets archive ({archive_len} bytes) from APK, first run may take a while"),
    );
    if assets_dir.exists() {
        fs::remove_dir_all(assets_dir).map_err(|err| format!("cannot clear old assets: {err}"))?;
    }
    fs::create_dir_all(assets_dir).map_err(|err| format!("cannot create assets dir: {err}"))?;
    extract_zip(&mut asset, assets_dir, files_dir)
        .map_err(|err| format!("asset extraction failed: {err}"))?;
    fs::write(&marker_path, archive_key).map_err(|err| format!("cannot write marker: {err}"))?;
    boot_log(files_dir, "assets extraction finished");
    Ok(())
}

#[unsafe(no_mangle)]
pub extern "Rust" fn android_main(app: AndroidApp) {
    let files_dir = app
        .internal_data_path()
        .unwrap_or_else(|| PathBuf::from("/data/user/0/com.amalgam.shatteredrealms/files"));
    let _ = fs::create_dir_all(&files_dir);
    boot_log(&files_dir, "android_main started");
    let _previous_crash = prepare_logs(&files_dir);

    let userdata_dir = files_dir.join("userdata");
    let _ = fs::create_dir_all(&userdata_dir);
    // Set app-private userdata before any Veloren code reads it.
    common_base::set_userdata_dir(userdata_dir);

    let assets_dir = files_dir.join("assets");
    let extract_start = Instant::now();
    let extract_result = ensure_assets(&app, &files_dir, &assets_dir);
    boot_log(
        &files_dir,
        &format!("asset setup step took {} ms", extract_start.elapsed().as_millis()),
    );
    match extract_result {
        Ok(()) => {
            // Tell the engine where the extracted assets live.
            common::assets::set_assets_path(assets_dir);
        },
        Err(error) => {
            boot_log(&files_dir, &format!("asset setup failed: {error}"));
            // Keep going; the game will log asset loading errors.
        },
    }

    boot_log(&files_dir, "starting voxygen Android entry");
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        veloren_voxygen::app::android_entry(app);
    }));
    if result.is_err() {
        boot_log(&files_dir, "voxygen Android entry panicked");
    }
}

/// JNI pad bridge (s12): the Activity's InputManager listener and joystick
/// event handlers call these. They only push raw events into a queue; the
/// window drains it once a frame on the app thread and maps the events in
/// `veloren_voxygen::android_pad`.
mod pad_jni {
    use jni::JNIEnv;
    use jni::objects::{JClass, JString};
    use jni::sys::{jboolean, jfloat, jint};

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_amalgam_shatteredrealms_AmalgamActivity_nativePadDeviceAdded(
        mut env: JNIEnv,
        _class: JClass,
        name: JString,
        has_vibrator: jboolean,
    ) {
        let name: String = env
            .get_string(&name)
            .map(|s| s.into())
            .unwrap_or_else(|_| "Gamepad".to_owned());
        veloren_voxygen::android_pad::on_device_added(&name, has_vibrator != 0);
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_amalgam_shatteredrealms_AmalgamActivity_nativePadDeviceRemoved(
        _env: JNIEnv,
        _class: JClass,
    ) {
        veloren_voxygen::android_pad::on_device_removed();
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_amalgam_shatteredrealms_AmalgamActivity_nativePadKey(
        _env: JNIEnv,
        _class: JClass,
        keycode: jint,
        pressed: jboolean,
    ) {
        veloren_voxygen::android_pad::on_key(keycode, pressed != 0);
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_amalgam_shatteredrealms_AmalgamActivity_nativePadAxis(
        _env: JNIEnv,
        _class: JClass,
        axis: jint,
        value: jfloat,
    ) {
        veloren_voxygen::android_pad::on_axis(axis, value);
    }
}

/// JNI phone keyboard bridge (s13): the hidden EditText in AmalgamActivity
/// sends the full field text here. The state machine in
/// `veloren_voxygen::android_keyboard` turns changes into key edits and the
/// window applies them to the focused name, chat or search field.
mod keyboard_jni {
    use jni::JNIEnv;
    use jni::objects::{JClass, JString};

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_amalgam_shatteredrealms_AmalgamActivity_nativeKeyboardText(
        mut env: JNIEnv,
        _class: JClass,
        text: JString,
    ) {
        let text: String = env
            .get_string(&text)
            .map(|s| s.into())
            .unwrap_or_default();
        veloren_voxygen::android_keyboard::on_phone_text(&text);
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_amalgam_shatteredrealms_AmalgamActivity_nativeKeyboardDone(
        mut env: JNIEnv,
        _class: JClass,
        text: JString,
    ) {
        let text: String = env
            .get_string(&text)
            .map(|s| s.into())
            .unwrap_or_default();
        veloren_voxygen::android_keyboard::on_phone_done(&text);
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_amalgam_shatteredrealms_AmalgamActivity_nativeKeyboardCancel(
        _env: JNIEnv,
        _class: JClass,
    ) {
        veloren_voxygen::android_keyboard::on_phone_cancel();
    }
}
