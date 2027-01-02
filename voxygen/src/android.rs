//! Android helpers: rolling startup log, crash report file and the share
//! intent. Android only.
#![allow(unsafe_code)]

use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::PathBuf,
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicU32, Ordering},
    },
    time::{Instant, SystemTime, UNIX_EPOCH},
};

/// Serialises writes to `startup.log` (main thread, heartbeat thread and the
/// watchdog all append to the same file).
static LOG_LOCK: Mutex<()> = Mutex::new(());
static START_TIME: OnceLock<Instant> = OnceLock::new();

/// The start-up step that is running now. The heartbeat thread reads it every
/// second and the loading screen reads it every frame.
struct CurrentStep {
    name: String,
    started: Instant,
    last_watchdog: Instant,
}
static CURRENT_STEP: OnceLock<Mutex<Option<CurrentStep>>> = OnceLock::new();
static HEARTBEAT_STARTED: OnceLock<()> = OnceLock::new();
static LOADING_PROGRESS: AtomicU32 = AtomicU32::new(0);

fn step_slot() -> &'static Mutex<Option<CurrentStep>> { CURRENT_STEP.get_or_init(|| Mutex::new(None)) }

/// Seconds since the first start-up log line of this run.
pub fn startup_elapsed() -> f32 {
    START_TIME.get_or_init(Instant::now).elapsed().as_secs_f32()
}

fn append_line(msg: &str) {
    let path = startup_log_path();
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let _guard = LOG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(f, "[{secs}] {msg}");
        let _ = f.sync_data();
    }
}

/// Keep `startup.log` small: when it grows past 220 lines, keep the last 200.
pub fn trim_startup_log(max_lines: usize) {
    let path = startup_log_path();
    let _guard = LOG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let Ok(text) = fs::read_to_string(&path) else {
        return;
    };
    let lines: Vec<&str> = text.lines().collect();
    if lines.len() <= max_lines + 20 {
        return;
    }
    let keep = lines.len().saturating_sub(max_lines);
    let mut out = lines[keep..].join("\n");
    out.push('\n');
    let _ = fs::write(&path, out);
}

/// Start the once-a-second heartbeat and watchdog thread.
fn ensure_heartbeat() {
    let _ = START_TIME.get_or_init(Instant::now);
    if HEARTBEAT_STARTED.set(()).is_err() {
        return;
    }
    let spawned = std::thread::Builder::new()
        .name("startup-heartbeat".into())
        .spawn(|| {
            loop {
                std::thread::sleep(std::time::Duration::from_secs(1));
                heartbeat_tick();
            }
        });
    if spawned.is_err() {
        // Allow a later call to try again.
        let _ = HEARTBEAT_STARTED; // keep the OnceLock simple: a failed spawn just disables it
    }
}

fn heartbeat_tick() {
    let mut watchdog_line = None;
    let mut hb_line = None;
    {
        let mut slot = step_slot().lock().unwrap_or_else(|e| e.into_inner());
        if let Some(step) = slot.as_mut() {
            let elapsed = step.started.elapsed();
            hb_line = Some(format!(
                "heartbeat: {} elapsed {} s",
                step.name,
                elapsed.as_secs()
            ));
            // Hard watchdog: any step over 30 seconds is logged, and logged
            // again every 30 seconds while it is still running. The loading
            // screen reads the same state and shows "still working".
            if elapsed.as_secs() >= 30 && step.last_watchdog.elapsed().as_secs() >= 30 {
                step.last_watchdog = Instant::now();
                watchdog_line = Some(format!(
                    "WATCHDOG: step '{}' has run {} s and is still working",
                    step.name,
                    elapsed.as_secs()
                ));
            }
        }
    }
    if let Some(line) = hb_line {
        append_line(&line);
    }
    if let Some(line) = watchdog_line {
        append_line(&line);
        eprintln!("[amalgam] {line}");
    }
    trim_startup_log(200);
}

/// Name, elapsed seconds and "over 30 s" flag of the running start-up step.
pub fn current_step_info() -> (String, u64, bool) {
    let slot = step_slot().lock().unwrap_or_else(|e| e.into_inner());
    match slot.as_ref() {
        Some(step) => {
            let secs = step.started.elapsed().as_secs();
            (step.name.clone(), secs, secs >= 30)
        }
        None => (String::new(), 0, false),
    }
}

/// Mark a start-up step as running. Logs `STEP begin: <name>` before it starts
/// and starts the heartbeat/watchdog for it.
pub fn step_begin(name: &str) -> Instant {
    let now = Instant::now();
    ensure_heartbeat();
    append_line(&format!("STEP begin: {name}"));
    eprintln!("[amalgam] STEP begin: {name}");
    *step_slot().lock().unwrap_or_else(|e| e.into_inner()) = Some(CurrentStep {
        name: name.to_owned(),
        started: now,
        last_watchdog: now,
    });
    now
}

/// Log how long a start-up step took: `STEP done: <name> in N ms`.
pub fn step_end(name: &str, started: Instant) {
    let ms = started.elapsed().as_millis();
    append_line(&format!("STEP done: {name} in {ms} ms"));
    eprintln!("[amalgam] STEP done: {name} in {ms} ms");
    let mut slot = step_slot().lock().unwrap_or_else(|e| e.into_inner());
    if slot.as_ref().is_some_and(|s| s.name == name) {
        *slot = None;
    }
}

/// Progress shown on the loading screen (0..=100).
pub fn loading_progress(percent: u8) {
    LOADING_PROGRESS.store(percent.min(100) as u32, Ordering::Relaxed);
}

pub fn loading_progress_get() -> u8 { LOADING_PROGRESS.load(Ordering::Relaxed) as u8 }

/// Folder for logs and crash files: app-private `<userdata>/amalgam`.
pub fn log_dir() -> PathBuf { common_base::userdata_dir().join("amalgam") }

pub fn startup_log_path() -> PathBuf { log_dir().join("startup.log") }

pub fn panic_file_path() -> PathBuf { log_dir().join("crash-panic.txt") }

pub fn crash_pending_path() -> PathBuf { log_dir().join("crash-pending.txt") }

/// Append one line to the startup log and flush it to disk at once, so the
/// last line survives a crash or a system kill.
pub fn startup_log(msg: &str) {
    ensure_heartbeat();
    append_line(msg);
    eprintln!("[amalgam] {msg}");
}

/// Write the panic text straight to a file and flush it. Independent of the
/// logger, so it works during a panic before the abort.
pub fn write_panic_file(text: &str) {
    let path = panic_file_path();
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(f, "{text}");
        let _ = f.sync_data();
    }
    startup_log(&format!(
        "PANIC: {}",
        text.lines().next().unwrap_or("panic")
    ));
}

/// Open the Android share sheet with `text` (crash log) so the player can send
/// it by any app on the phone.
pub fn share_text(text: &str) {
    let _ = with_activity(|env, activity| {
        let text: String = text.chars().take(60_000).collect();
        let action: jni::objects::JObject = env.new_string("android.intent.action.SEND").ok()?.into();
        let intent = env
            .new_object(
                "android/content/Intent",
                "(Ljava/lang/String;)V",
                &[jni::objects::JValue::Object(&action)],
            )
            .ok()?;
        let key: jni::objects::JObject = env.new_string("android.intent.extra.TEXT").ok()?.into();
        let val: jni::objects::JObject = env.new_string(&text).ok()?.into();
        env.call_method(
            &intent,
            "putExtra",
            "(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;",
            &[
                jni::objects::JValue::Object(&key),
                jni::objects::JValue::Object(&val),
            ],
        )
        .ok()?;
        let mime: jni::objects::JObject = env.new_string("text/plain").ok()?.into();
        env.call_method(
            &intent,
            "setType",
            "(Ljava/lang/String;)Landroid/content/Intent;",
            &[jni::objects::JValue::Object(&mime)],
        )
        .ok()?;
        let title: jni::objects::JObject = env.new_string("Share crash log").ok()?.into();
        let chooser = env
            .call_static_method(
                "android/content/Intent",
                "createChooser",
                "(Landroid/content/Intent;Ljava/lang/CharSequence;)Landroid/content/Intent;",
                &[
                    jni::objects::JValue::Object(&intent),
                    jni::objects::JValue::Object(&title),
                ],
            )
            .ok()?
            .l()
            .ok()?;
        env.call_method(
            &activity,
            "startActivity",
            "(Landroid/content/Intent;)V",
            &[jni::objects::JValue::Object(&chooser)],
        )
        .ok()?;
        Some(())
    });
}

/// Show the Android system keyboard for the hidden text field (s13).
/// `kind`: 0 = name field, 1 = chat box, 2 = search box.
pub fn show_keyboard(text: &str, kind: i32) -> bool {
    use jni::objects::JValue;
    with_activity(|env, activity| {
        let text: jni::objects::JObject = env.new_string(text).ok()?.into();
        env.call_method(
            &activity,
            "showKeyboard",
            "(Ljava/lang/String;I)V",
            &[JValue::Object(&text), JValue::Int(kind)],
        )
        .ok()?;
        Some(())
    })
    .is_some()
}

/// Hide the Android system keyboard without sending edits. Returns true when
/// the Activity call was made.
pub fn hide_keyboard() -> bool {
    with_activity(|env, activity| {
        env.call_method(&activity, "hideKeyboard", "()V", &[]).ok()?;
        Some(())
    })
    .is_some()
}

/// Ask the Activity for a short pad rumble: it uses the pad vibrator when the
/// pad has one, else the phone vibrator. Returns true when a pulse started.
pub fn pad_rumble(ms: i64, amplitude: i32) -> bool {
    use jni::objects::JValue;
    with_activity(|env, activity| {
        env.call_method(
            &activity,
            "padRumble",
            "(JI)Z",
            &[JValue::Long(ms), JValue::Int(amplitude)],
        )
        .ok()?
        .z()
        .ok()
    })
    .unwrap_or(false)
}

fn with_activity<R>(f: impl FnOnce(&mut jni::JNIEnv, jni::objects::JObject) -> Option<R>) -> Option<R> {
    use jni::sys::{jobject, JavaVM as RawJavaVM};
    let ctx = ndk_context::android_context();
    let vm = unsafe { jni::JavaVM::from_raw(ctx.vm() as *mut RawJavaVM) }.ok()?;
    let mut env = vm.attach_current_thread().ok()?;
    let activity = unsafe { jni::objects::JObject::from_raw(ctx.context() as jobject) };
    let out = f(&mut env, activity);
    if env.exception_check().unwrap_or(false) {
        let _ = env.exception_clear();
    }
    out
}

fn int_field(env: &mut jni::JNIEnv, obj: &jni::objects::JObject, name: &str) -> Option<i32> {
    env.get_field(obj, name, "I").ok()?.i().ok()
}

fn call_l<'a>(
    env: &mut jni::JNIEnv<'a>,
    obj: &jni::objects::JObject,
    name: &str,
    sig: &str,
) -> Option<jni::objects::JObject<'a>> {
    env.call_method(obj, name, sig, &[]).ok()?.l().ok()
}

/// Safe-area insets in physical pixels from the activity window (notch,
/// punch hole, rounded corners, gesture bar). Zero when unavailable.
pub fn system_insets() -> crate::hud_layout::Insets {
    use crate::hud_layout::Insets;
    use jni::objects::JValue;
    let result = with_activity(|env, activity| {
        let window = call_l(env, &activity, "getWindow", "()Landroid/view/Window;")?;
        let decor = call_l(env, &window, "getDecorView", "()Landroid/view/View;")?;
        let insets = call_l(env, &decor, "getRootWindowInsets", "()Landroid/view/WindowInsets;")?;
        if insets.is_null() {
            return None;
        }
        // Android 11 (API 30): WindowInsets.getInsets(systemBars | displayCutout).
        // systemBars = 0x7, displayCutout = 0x80.
        if let Ok(v) = env.call_method(
            &insets,
            "getInsets",
            "(I)Landroid/graphics/Insets;",
            &[JValue::Int(0x7 | 0x80)],
        ) && let Ok(ins) = v.l()
            && !ins.is_null()
        {
            let l = int_field(env, &ins, "left").unwrap_or(0);
            let t = int_field(env, &ins, "top").unwrap_or(0);
            let r = int_field(env, &ins, "right").unwrap_or(0);
            let b = int_field(env, &ins, "bottom").unwrap_or(0);
            return Some(Insets::new(l as f32, t as f32, r as f32, b as f32));
        }
        if env.exception_check().unwrap_or(false) {
            let _ = env.exception_clear();
        }
        let l = env.call_method(&insets, "getSystemWindowInsetLeft", "()I", &[]).ok()?.i().ok()?;
        let t = env.call_method(&insets, "getSystemWindowInsetTop", "()I", &[]).ok()?.i().ok()?;
        let r = env.call_method(&insets, "getSystemWindowInsetRight", "()I", &[]).ok()?.i().ok()?;
        let b = env.call_method(&insets, "getSystemWindowInsetBottom", "()I", &[]).ok()?.i().ok()?;
        Some(Insets::new(l as f32, t as f32, r as f32, b as f32))
    });
    result.unwrap_or_default()
}
