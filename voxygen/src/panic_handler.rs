use std::{panic, panic::PanicHookInfo, path::PathBuf};
use tracing::error;

pub fn set_panic_hook(log_filename: String, logs_dir: PathBuf) {
    // Set up panic handler to relay swish panic messages to the user
    let default_hook = panic::take_hook();
    panic::set_hook(Box::new(move |panic_info| {
        let panic_info_payload = panic_info.payload();
        let payload_string = panic_info_payload.downcast_ref::<String>();
        let reason = match payload_string {
            Some(s) => s,
            None => {
                let payload_str = panic_info_payload.downcast_ref::<&str>();
                match payload_str {
                    Some(st) => st,
                    None => "Payload is not a string",
                }
            },
        };
        let potential_cause = potential_cause(panic_info);

        let mut dialog_message = format!(
            "A critical error has occurred and {} has been forced to terminate in an unusual \
             manner. Details about the error can be found below.\n\nPanic reason: {}\n\n",
            common::brand::PRODUCT_NAME,
            reason
        );

        if let Some(potential_cause) = potential_cause {
            // The error is a known error, so don't show the full bug report instructions
            // and instead show a potential fix.
            dialog_message.push_str(format!("Potential causes: {}\n\n", potential_cause).as_str())
        } else {
            dialog_message.push_str(
                format!(
                    "> What should I do?\n\
                    \n\
                    We need your help to fix this! Report this problem through the issue \
                    tracker or support channel where you obtained this build, and include \
                    the log file referenced below.\n\
                    \n\
                    If the same crash reproduces in unmodified upstream {} builds, \
                    upstream's issue tracker is:\n\
                    \n\
                    https://gitlab.com/veloren/veloren/-/issues/new\n\
                    \n\
                    > What should I include?\n\
                    \n\
                    The error information below will be useful in finding and fixing \
                    the problem. Please include as much information about your setup \
                    and the events that led up to the panic as possible.
                    \n\
                    The client has logged information about the problem (including this \
                    message) to the file {}. Please include the contents of this \
                    file in your bug report.
                    \n\n",
                    common::brand::UPSTREAM_NAME,
                    logs_dir.join(&log_filename).display()
                )
                .as_str(),
            );
        }

        dialog_message.push_str(
            format!(
                "> Error information\n\nThe information below is intended for developers and \
                 testers.\n\nPanicHookInfo: {} \nGame version: {} {}",
                panic_info,
                common::brand::PRODUCT_NAME,
                *common::util::DISPLAY_VERSION,
            )
            .as_str(),
        );

        let backtrace = backtrace::Backtrace::new();
        // Full crash details: environment, startup steps and the end of the
        // main log, so the report shows what ran right before the crash.
        let mut details = format!("PanicHookInfo: {}\nBacktrace:\n{:?}", panic_info, backtrace);
        details.push_str(&format!(
            "\n\n--- environment ---\nproduct: {}\nversion: {}\nengine: {}\ncommit: {:x}\ncommit timestamp: {}\nos: {} {}\narch: {}\ngpu: {}\nlogs dir: {}\nmain log: {}\n",
            common::brand::PRODUCT_NAME,
            *common::util::DISPLAY_VERSION,
            common::brand::engine_version_line(),
            *common::util::GIT_HASH,
            *common::util::GIT_TIMESTAMP,
            std::env::consts::OS,
            std::env::consts::FAMILY,
            std::env::consts::ARCH,
            crate::startup_log::gpu(),
            logs_dir.display(),
            logs_dir.join(&log_filename).display(),
        ));
        details.push_str("\n--- last startup steps ---\n");
        details.push_str(&crate::startup_log::tail(60));
        if !details.ends_with('\n') {
            details.push('\n');
        }
        details.push_str("\n--- last main log lines ---\n");
        details.push_str(&crate::startup_log::tail_from(
            &logs_dir.join(&log_filename),
            60,
        ));
        // Write a crash log file so the player can send it and the error
        // screen can name it. A failed write never stops the dialog.
        let report = common::engine::crash::CrashReport::new(
            common::brand::PRODUCT_NAME,
            format!("{}", *common::util::DISPLAY_VERSION),
            reason.to_string(),
        )
        .with_location(
            panic_info
                .location()
                .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
                .unwrap_or_default(),
        )
        .with_details(details);
        let (crash_screen, crash_log) = common::engine::crash::record_crash(&logs_dir, &report);
        if let Some(path) = &crash_log {
            dialog_message.push_str(&format!("\n\nCrash log file: {}", path.display()));
        }

        error!(
            "AMALGAM ENGINE HAS PANICKED\n\n{}\n\n{}",
            dialog_message, crash_screen
        );

        #[cfg(feature = "native-dialog")]
        {
            use native_dialog::{DialogBuilder, MessageLevel};

            let mbox = move || {
                DialogBuilder::message()
                    .set_level(MessageLevel::Error)
                    .set_title(format!(
                        "{} has crashed!",
                        common::brand::PRODUCT_SHORT_NAME
                    ))
                    //somehow `<` and `>` are invalid characters and cause the msg to get replaced
                    // by some generic text thus i replace them
                    .set_text(dialog_message.replace('<', "[").replace('>', "]"))
                    .alert()
                    .show()
                    .unwrap()
            };

            // On windows we need to spawn a thread as the msg doesn't work otherwise
            #[cfg(target_os = "windows")]
            {
                let builder = std::thread::Builder::new().name("shutdown".into());
                builder
                    .spawn(move || {
                        mbox();
                    })
                    .unwrap()
                    .join()
                    .unwrap();
            }

            #[cfg(not(target_os = "windows"))]
            mbox();
        }

        default_hook(panic_info);
    }));
}

enum PotentialPanicCause {
    GraphicsCardIncompatibleWithRenderingBackend,
}

fn potential_cause(panic_info: &PanicHookInfo) -> Option<String> {
    let location = panic_info
        .location()
        .map_or("".to_string(), |x| x.file().to_string())
        .to_lowercase();

    // Use some basic heuristics to determine the likely cause of the panic. This is
    // deliberately overly simplistic as the vast majority of graphics errors
    // for example are caused by an incompatible GPU rather than a bug.
    let potential_cause = if location.contains("gfx") || location.contains("wgpu") {
        Some(PotentialPanicCause::GraphicsCardIncompatibleWithRenderingBackend)
    } else {
        None
    };

    potential_cause.map(potential_cause_to_string)
}

fn potential_cause_to_string(potential_cause: PotentialPanicCause) -> String {
    match potential_cause {
        PotentialPanicCause::GraphicsCardIncompatibleWithRenderingBackend => {
            "This error occurs when your graphics card is not compatible with the selected \
             graphics mode. This can be changed in the Airshipper settings window, however it may \
             be the case that your graphics card is not supported by any graphics mode."
                .to_string()
        },
    }
}
