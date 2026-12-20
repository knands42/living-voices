use std::fs;
use std::path::Path;

use super::super::release_manifest::ReleaseManifest;
use super::download::Downloads;
use super::restart::stage_app;
use super::update_manager::{UpdateCoordinator, UpdateError};
use crate::provision::llama::layout::LLAMA_SERVER_BIN;
use crate::provision::manifest::engine_store::Component;

impl UpdateCoordinator {
    pub(super) fn extract_media(
        &self,
        archive: &Path,
        destination: &Path,
    ) -> Result<(), UpdateError> {
        crate::provision::extract::tar_zst(archive, destination).map_err(UpdateError::Override)
    }

    pub(super) fn install_engines(
        &self,
        manifest: &ReleaseManifest,
        downloads: &Downloads,
        media_dir: &Path,
    ) -> Result<(), UpdateError> {
        self.install_media_engine(&manifest.engines.media.id, media_dir)?;
        self.install_text_engine(&manifest.engines.text.id, &downloads.text)?;
        Ok(())
    }

    fn install_media_engine(&self, engine_id: &str, media_dir: &Path) -> Result<(), UpdateError> {
        let store = self.paths.engine_store();
        let target = store.component_dir_for(Component::Media, engine_id);

        if target.exists() {
            fs::remove_dir_all(&target).map_err(|err| UpdateError::Override(err.to_string()))?;
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|err| UpdateError::Override(err.to_string()))?;
        }
        fs::rename(media_dir, &target).map_err(|err| UpdateError::Override(err.to_string()))
    }

    fn install_text_engine(&self, engine_id: &str, source: &Path) -> Result<(), UpdateError> {
        let store = self.paths.engine_store();
        let target_dir = store.component_dir_for(Component::Text, engine_id);
        let target = target_dir.join(format!(
            "{LLAMA_SERVER_BIN}{}",
            std::env::consts::EXE_SUFFIX
        ));

        replace_file(source, &target)?;
        make_executable(&target)
    }

    pub(super) fn stage_app(&self, downloads: &Downloads) -> Result<(), UpdateError> {
        stage_app(&downloads.app)
    }

    pub(super) fn record_engine_ids(&self, manifest: &ReleaseManifest) -> Result<(), UpdateError> {
        let store = self.paths.engine_store();
        let old_text = store.active_id(Component::Text);
        let old_media = store.active_id(Component::Media);

        store
            .activate(Component::Text, &manifest.engines.text.id)
            .map_err(UpdateError::Override)?;
        store
            .activate(Component::Media, &manifest.engines.media.id)
            .map_err(UpdateError::Override)?;

        if old_text != manifest.engines.text.id {
            let _ = fs::remove_dir_all(store.component_dir_for(Component::Text, &old_text));
        }
        if old_media != manifest.engines.media.id {
            let _ = fs::remove_dir_all(store.component_dir_for(Component::Media, &old_media));
        }
        Ok(())
    }
}

fn replace_file(source: &Path, target: &Path) -> Result<(), UpdateError> {
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|err| UpdateError::Override(err.to_string()))?;
    }

    let old = target.with_extension("old");
    if old.exists() {
        let _ = fs::remove_file(&old);
    }
    if target.exists() {
        fs::rename(target, &old).map_err(|err| UpdateError::Override(err.to_string()))?;
    }

    if fs::rename(source, target).is_err() {
        if fs::copy(source, target).is_err() {
            if old.exists() {
                let _ = fs::rename(&old, target);
            }
            return Err(UpdateError::Override(format!(
                "could not replace {}",
                target.display()
            )));
        }
        let _ = fs::remove_file(source);
    }

    let _ = fs::remove_file(&old);
    Ok(())
}

#[cfg(unix)]
fn make_executable(path: &Path) -> Result<(), UpdateError> {
    use std::os::unix::fs::PermissionsExt;

    let mut permissions = fs::metadata(path)
        .map_err(|err| UpdateError::Override(err.to_string()))?
        .permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(path, permissions).map_err(|err| UpdateError::Override(err.to_string()))
}

#[cfg(not(unix))]
fn make_executable(_path: &Path) -> Result<(), UpdateError> {
    Ok(())
}
