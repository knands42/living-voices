use crate::config::ReleaseFiles;
use crate::provision::llama::layout::LLAMA_SERVER_BIN;
use crate::provision::manifest::app_change::helper::{
    DEFAULT_ENGINES_BASE_URL, fetch, make_executable,
};
use crate::provision::manifest::{Component, EngineStore, UpdateError};

pub async fn exec_change(
    engine_store: &EngineStore,
    release_files: &ReleaseFiles,
) -> Result<(), UpdateError> {
    let file = &release_files.text_engine_release_file;
    let target = engine_store.target_dir(Component::Text).join(format!(
        "{LLAMA_SERVER_BIN}{}",
        std::env::consts::EXE_SUFFIX
    ));

    fetch(format!("{DEFAULT_ENGINES_BASE_URL}/{file}"), &target).await?;
    make_executable(&target)?;
    engine_store
        .activate(Component::Text, &Component::Text.target_id())
        .map_err(UpdateError::Override)
}
