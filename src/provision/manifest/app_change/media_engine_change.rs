use std::fs;

use crate::config::ReleaseFiles;
use crate::provision::manifest::app_change::helper::{DEFAULT_ENGINES_BASE_URL, fetch};
use crate::provision::manifest::{Component, EngineStore, UpdateError};

pub async fn exec_change(
    engine_store: &EngineStore,
    release_files: &ReleaseFiles,
) -> Result<(), UpdateError> {
    let file = &release_files.media_engine_release_file;
    let target = engine_store.target_dir(Component::Media);
    let bundle = engine_store.engines_dir().join("media").join(file);

    fetch(format!("{DEFAULT_ENGINES_BASE_URL}/{file}"), &bundle).await?;
    if target.is_dir() {
        fs::remove_dir_all(&target).map_err(|err| UpdateError::Override(err.to_string()))?;
    }
    crate::provision::extract::tar_zst(&bundle, &target).map_err(UpdateError::Override)?;
    let _ = fs::remove_file(&bundle);
    engine_store
        .activate(Component::Media, &Component::Media.target_id())
        .map_err(UpdateError::Override)
}
