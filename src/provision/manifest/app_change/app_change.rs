use std::path::PathBuf;

use crate::provision::manifest::app_change::helper::{
    DEFAULT_APP_BASE_URL, fetch, make_executable,
};
use crate::provision::manifest::{ReleaseManifest, UpdateError};

pub async fn exec_change(manifest: &ReleaseManifest) -> Result<(), UpdateError> {
    let appimage = std::env::var_os("APPIMAGE").map(PathBuf::from);
    let key = appimage
        .as_deref()
        .and_then(|path| path.file_name())
        .and_then(|name| name.to_str())
        .and_then(|name| name.strip_prefix("LivingVoices-"))
        .and_then(|name| name.strip_suffix(".AppImage"))
        .map(str::to_string)
        .or_else(|| {
            let prefix = format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH);
            manifest
                .app
                .assets
                .keys()
                .find(|key| key.starts_with(&prefix))
                .cloned()
        })
        .ok_or_else(|| UpdateError::Override("no app artifact for this platform".to_string()))?;

    let asset = manifest
        .app
        .assets
        .get(&key)
        .ok_or_else(|| UpdateError::Override(format!("no app artifact for {key}")))?;
    let target = appimage
        .unwrap_or(std::env::current_exe().map_err(|err| UpdateError::Override(err.to_string()))?);

    fetch(format!("{DEFAULT_APP_BASE_URL}/{}", asset.file), &target).await?;
    make_executable(&target)
}
