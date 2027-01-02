//! Android helpers: rolling startup log, crash report file and the share
//! intent. Android only.
#![allow(unsafe_code)]

use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

/// Folder for logs and crash files: app-private `<userdata>/amalgam`.
pub fn log_dir() -> PathBuf { common_base::userdata_dir().join("amalgam") }

pub fn startup_log_path() -> PathBuf { log_dir().join("startup.log") }

pub fn panic_file_path() -> PathBuf { log_dir().join("crash-panic.txt") }

pub fn crash_pending_path() -> PathBuf { log_dir().join("crash-pending.txt") }

/// Append one line to the startup log and flush it to disk at once, so the
/// last line survives a crash or a system kill.
pub fn startup_log(msg: &str) {
    let path = startup_log_path();
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(f, "[{secs}] {msg}");
        let _ = f.sync_data();
    }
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
