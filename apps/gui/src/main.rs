#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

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
    startup::init_logging();

    if wants_cli() {
        eprintln!("the terminal front-end is its own binary: run `living_voices_cli`");
        std::process::exit(2);
    }

    if let Err(err) = run().await {
        eprintln!("{err}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), UiError> {
    let boot = startup::boot().await?;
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
