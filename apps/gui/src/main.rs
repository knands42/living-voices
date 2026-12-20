#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use living_voices::config::runtime_paths::RuntimePaths;
use living_voices::startup::{self, StartupError};

#[derive(thiserror::Error, Debug)]
enum UiError {
    #[error(transparent)]
    Startup(#[from] StartupError),
    #[error("could not run the desktop frontend: {0}")]
    Ui(#[from] iced::Error),
}

#[tokio::main]
async fn main() {
    let paths = RuntimePaths::resolve();
    startup::init_logging(&paths);

    if wants_cli() {
        eprintln!("the terminal front-end is its own binary: run `living_voices_cli`");
        std::process::exit(2);
    }

    if let Err(err) = run(paths.clone()).await {
        log::error!("{err}");
        report(&err, &paths);
        std::process::exit(1);
    }
}

async fn run(paths: RuntimePaths) -> Result<(), UiError> {
    let boot = startup::boot(paths).await?;
    let open_setup = startup::setup_requested() || boot.config.needs_setup();

    log::info!("Starting Living Voices (ui)");
    boot.app
        .run(boot.config, boot.gpu, open_setup)
        .map_err(UiError::Ui)
}

fn wants_cli() -> bool {
    std::env::args()
        .skip(1)
        .any(|arg| matches!(arg.as_str(), "--cli" | "-c" | "cli"))
}

/// A GUI-subsystem process has no console, so a failure before the window opens
/// is invisible unless it is put in front of the user.
fn report(err: &UiError, paths: &RuntimePaths) {
    let log = paths.log_file();
    let message = format!("{err}\n\nDetails: {}", log.display());

    #[cfg(windows)]
    {
        use std::ffi::c_void;

        #[link(name = "user32")]
        unsafe extern "system" {
            fn MessageBoxW(
                hwnd: *mut c_void,
                text: *const u16,
                caption: *const u16,
                flags: u32,
            ) -> i32;
        }

        const MB_ICONERROR: u32 = 0x10;

        let text: Vec<u16> = message.encode_utf16().chain(std::iter::once(0)).collect();
        let caption: Vec<u16> = "Living Voices"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();

        unsafe {
            MessageBoxW(
                std::ptr::null_mut(),
                text.as_ptr(),
                caption.as_ptr(),
                MB_ICONERROR,
            );
        }
    }

    #[cfg(not(windows))]
    eprintln!("{message}");
}
