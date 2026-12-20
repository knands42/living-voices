use std::time::Duration;

use super::update_manager::{UpdateAvailable, UpdateCoordinator, UpdateError};
use crate::provision::manifest::BuildInfo;
use crate::provision::manifest::engine_store::Component;
use crate::provision::manifest::release_manifest::ReleaseManifest;

const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);

impl UpdateCoordinator {
    pub async fn check_for_update(&self) -> Result<Option<UpdateAvailable>, UpdateError> {
        let manifest = self.fetch_remote_manifest().await?;
        Ok(self.compare(&manifest))
    }

    async fn fetch_remote_manifest(&self) -> Result<ReleaseManifest, UpdateError> {
        let client = reqwest::Client::builder()
            .timeout(REQUEST_TIMEOUT)
            .build()
            .map_err(|err| UpdateError::Fetch(err.to_string()))?;

        let response = client
            .get(&self.manifest_url)
            .send()
            .await
            .map_err(|err| UpdateError::Fetch(err.to_string()))?;

        if !response.status().is_success() {
            return Err(UpdateError::Status(response.status().to_string()));
        }

        response
            .json::<ReleaseManifest>()
            .await
            .map_err(|err| UpdateError::Manifest(err.to_string()))
    }

    fn compare(&self, remote: &ReleaseManifest) -> Option<UpdateAvailable> {
        let build = BuildInfo::current();
        let store = self.paths.engine_store();

        let app_changed = remote.app.version != build.app_version;
        let schema_changed = remote.app.schema_version != build.schema_version;
        let text_engine_changed = remote.engines.text.id != store.active_id(Component::Text);
        let media_engine_changed = remote.engines.media.id != store.active_id(Component::Media);

        let update = UpdateAvailable {
            manifest: remote.clone(),
            app_changed,
            schema_changed,
            text_engine_changed,
            media_engine_changed,
        };

        update.has_changes().then_some(update)
    }
}
