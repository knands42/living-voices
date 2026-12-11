use std::path::PathBuf;

pub mod comfy;
pub(crate) mod entrypoint;
mod extract;
pub mod fetch;
pub mod llama;
mod system_check;
mod util;

pub use comfy::ComfyEvent;
pub use entrypoint::{
    RunningEngines, default_media_progress_logger, default_text_progress_logger, start_engines,
    start_provisioning,
};
pub use system_check::{Gpu, MediaRecommendation};
pub use util::human_bytes;

/// The read-only engine payload: `usr/lib/living-voices` inside the AppImage,
/// reached through the `AppRun` export, or the working tree when unpacked.
pub fn engines_dir() -> PathBuf {
    match std::env::var_os("LIVING_VOICES_ENGINES") {
        Some(dir) => PathBuf::from(dir),
        None => crate::config::base_dir().to_path_buf(),
    }
}

/// A file the release ships (the server, the ComfyUI bundle): the copy installed
/// under the writable root wins, the bundled one is the fallback.
pub fn bundled(relative: &str) -> PathBuf {
    let installed = crate::config::base_dir().join(relative);
    if installed.exists() {
        installed
    } else {
        engines_dir().join(relative)
    }
}
