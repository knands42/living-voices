use env_logger::{Builder, Target};
use runtime_paths::RuntimePaths;
const LOCAL_CONFIG_FILE: &str = "config-local.toml";

mod director;
mod handle;
mod memory;
mod models;
pub mod release_files;
pub mod runtime_paths;
mod settings;
mod setup;

pub use director::{DirectorSettings, MessageThresholdRange};
pub use handle::{Config, ConfigHandle};
pub use memory::MemorySettings;
pub use models::{ImageModel, Models, SupportedModel, TextModel, TextRole};
pub use release_files::ReleaseFiles;
pub use settings::Settings;
pub use setup::SetupSettings;

#[cfg_attr(debug_assertions, allow(unused_variables))]
pub fn init_logging(paths: &RuntimePaths) {
    let mut builder = Builder::from_env(env_logger::Env::default().default_filter_or("info"));

    #[cfg(debug_assertions)]
    builder.target(Target::Stdout);

    #[cfg(not(debug_assertions))]
    {
        use std::fs::File;
        let path = paths.log_file();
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
fn load_settings(paths: &RuntimePaths) -> Settings {
    #[cfg(debug_assertions)]
    let settings = Settings::load_with_override(
        paths.config_file(),
        &paths.config_dir().join(LOCAL_CONFIG_FILE),
    );
    #[cfg(not(debug_assertions))]
    let settings = Settings::load(paths.config_file());

    settings
}
