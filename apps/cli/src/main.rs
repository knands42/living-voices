use living_voices::backend::application::port::image_port::ImageError;
use living_voices::cli;
use living_voices::provision::{
    default_media_progress_logger, default_text_progress_logger, start_provisioning,
};
use living_voices::startup::{self, StartupError};

#[derive(thiserror::Error, Debug)]
enum CliError {
    #[error(transparent)]
    Startup(#[from] StartupError),
    #[error("failed to start engines: {0}")]
    Engines(String),
    #[error("failed to compose the app context: {0}")]
    Compose(#[from] ImageError),
    #[error("could not run the terminal frontend: {0}")]
    Cli(#[from] std::io::Error),
}

#[tokio::main]
async fn main() {
    startup::init_logging();

    if let Err(err) = run().await {
        eprintln!("{err}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), CliError> {
    let boot = startup::boot().await?;
    let startup::Booted { app, config, .. } = boot;

    // the terminal has no setup page, so it brings the engines up before drawing
    let mut settings = config.settings();
    settings.models.image.enabled &= !config.needs_setup();

    start_provisioning(
        &settings,
        default_text_progress_logger(),
        default_media_progress_logger(),
    )
    .await
    .map_err(CliError::Engines)?;
    app.engines()
        .ensure(&config, &[])
        .await
        .map_err(|err| CliError::Engines(err.to_string()))?;

    let ctx = app.context_for(config)?;
    tokio::task::block_in_place(|| cli::run(&ctx)).map_err(CliError::Cli)
}
