use std::fs;
use std::path::PathBuf;

use super::update_manager::{UpdateAvailable, UpdateCoordinator, UpdateError, UpdateOutcome};
use crate::backend::application::engines::EnginesHandle;

impl UpdateCoordinator {
    pub async fn fetch_update(
        &self,
        engines: &EnginesHandle,
        update: &UpdateAvailable,
    ) -> Result<UpdateOutcome, UpdateError> {
        let manifest = &update.manifest;

        if update.schema_changed {
            self.backup_database(manifest.app.schema_version).await?;
        }

        let staging = self.prepare_staging(&manifest.app.version)?;
        let assets = self.select_assets(manifest)?;
        let downloads = self.download_assets(&staging, &assets).await?;
        let media_dir = staging.join("media");
        self.extract_media(&downloads.media, &media_dir)?;

        engines.stop().await;
        self.install_engines(manifest, &downloads, &media_dir)?;
        self.stage_app(&downloads)?;
        self.record_engine_ids(manifest)?;

        let _ = fs::remove_dir_all(&staging);
        Ok(UpdateOutcome::RestartRequired)
    }

    fn prepare_staging(&self, version: &str) -> Result<PathBuf, UpdateError> {
        let release = version.replace(['/', '\\'], "-");
        let staging = self.paths.updates_dir().join(release);

        if staging.exists() {
            fs::remove_dir_all(&staging).map_err(|err| UpdateError::Override(err.to_string()))?;
        }
        fs::create_dir_all(&staging).map_err(|err| UpdateError::Override(err.to_string()))?;
        Ok(staging)
    }
}
