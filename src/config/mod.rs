use env_logger::{Builder, Target};
use std::path::Path;
#[cfg(not(debug_assertions))]
use std::path::PathBuf;

mod director;
mod handle;
mod memory;
mod models;
mod settings;
mod setup;

pub use director::{DirectorSettings, MessageThresholdRange};
pub use handle::{Config, ConfigHandle};
pub use memory::MemorySettings;
pub use models::{ImageModel, Models, SupportedModel, TextModel, TextRole};
pub use settings::Settings;
pub use setup::SetupSettings;

#[cfg(not(debug_assertions))]
const CONFIG_FILE: &str = "config.toml";
#[cfg(debug_assertions)]
const CONFIG_FILE: &str = "config-local.toml";
const LOCAL_CONFIG_FILE: &str = "config-local.toml";
const DB_FILE: &str = "living_voices.db";

pub fn init_logging() {
    let mut builder = Builder::from_env(env_logger::Env::default().default_filter_or("info"));

    #[cfg(debug_assertions)]
    builder.target(Target::Stdout);

    #[cfg(not(debug_assertions))]
    {
        use std::fs::File;
        let path = base_dir().join("living-voices.log");
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(file) = File::create(path) {
            builder.target(Target::Pipe(Box::new(file)));
        }
    }

    builder.init();
}

#[cfg_attr(not(debug_assertions), allow(unused_variables))]
fn load_settings(config_dir: &Path, config_file: &Path) -> Settings {
    #[cfg(debug_assertions)]
    let settings = Settings::load_with_override(config_file, &config_dir.join(LOCAL_CONFIG_FILE));
    #[cfg(not(debug_assertions))]
    let settings = Settings::load(config_file);

    settings
}

#[cfg(debug_assertions)]
pub fn base_dir() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

#[cfg(not(debug_assertions))]
pub fn base_dir() -> PathBuf {
    if let Ok(home) = std::env::var("LIVING_VOICES_HOME") {
        return PathBuf::from(home);
    }

    // `home_dir` reads USERPROFILE on Windows and HOME everywhere else; HOME is a
    // shell variable there, so a shipped exe launched from Explorer has none
    let home = std::env::home_dir().expect("could not find the user home directory");
    home.join(".living-voices")
}
