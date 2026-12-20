use crate::config::release_files::media_engine_release_file;
use crate::config::runtime_paths::RuntimePaths;
use std::path::PathBuf;

pub const COMFY_VERSION: &str = "v0.44.1";
pub const COMFY_REPO: &str = "https://github.com/comfyanonymous/ComfyUI";
pub const COMFY_COMMIT: &str = "49b61c3cd044fb65acd97a960467a00414694146";
pub const COMFY_HOST: &str = "127.0.0.1";
pub const COMFY_PORT: u16 = 8188;

pub fn media_engine_id() -> String {
    format!("comfyui-{COMFY_VERSION}-{}", std::env::consts::OS)
}

#[cfg(windows)]
pub const COMFY_LOCK_FILE: &str = "comfy-requirements-windows.lock";
#[cfg(not(windows))]
pub const COMFY_LOCK_FILE: &str = "comfy-requirements-linux.lock";

/// `{root}/comfyui`: the extracted engine tree, holding `main.py`, the
/// bundled `python/` interpreter, the `venv/` built on first run, and the lock.
pub fn comfy_dir(paths: &RuntimePaths) -> PathBuf {
    paths.media_engine_dir()
}

/// The release artifact shipped next to the binary, extracted into [`comfy_dir`].
pub fn comfy_bundle_name() -> String {
    media_engine_release_file(std::env::consts::OS)
}

pub fn comfy_bundle(paths: &RuntimePaths) -> PathBuf {
    paths.bundled(&format!("provision/{}", comfy_bundle_name()))
}

pub fn comfy_main(paths: &RuntimePaths) -> PathBuf {
    comfy_dir(paths).join("main.py")
}

/// The interpreter the bundle ships, every venv is built from this one.
pub fn comfy_python(paths: &RuntimePaths) -> PathBuf {
    #[cfg(windows)]
    return comfy_dir(paths).join("python").join("python.exe");

    #[cfg(not(windows))]
    comfy_dir(paths).join("python").join("bin").join("python3")
}

/// The venv python the engine actually runs under, absent until first install.
pub fn comfy_venv_python(paths: &RuntimePaths) -> PathBuf {
    #[cfg(windows)]
    return comfy_dir(paths)
        .join("venv")
        .join("Scripts")
        .join("python.exe");

    #[cfg(not(windows))]
    comfy_dir(paths).join("venv").join("bin").join("python")
}

/// The hashed lock travels inside the bundle, so installs read it post-extract.
pub fn comfy_lock(paths: &RuntimePaths) -> PathBuf {
    comfy_dir(paths).join(COMFY_LOCK_FILE)
}

/// `comfyui/models`: where every image model asset lands, under the subdir the
/// loader nodes read (`unet`, `clip`, `vae`, `text_encoders`).
pub fn comfy_models_dir(paths: &RuntimePaths) -> PathBuf {
    paths.comfy_models_dir()
}

pub fn comfy_custom_nodes_dir(paths: &RuntimePaths) -> PathBuf {
    paths.comfy_custom_nodes_dir()
}
