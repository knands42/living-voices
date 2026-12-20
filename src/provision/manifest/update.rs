use std::time::Duration;

use super::build_info::BuildInfo;
use super::engine_store::Component;
use super::release_manifest::ReleaseManifest;
use crate::config::ConfigHandle;
use crate::config::runtime_paths::RuntimePaths;
use crate::provision::manifest::app_change;
use thiserror::Error;

pub const DEFAULT_MANIFEST_URL: &str =
    "https://github.com/knands42/living-voices/releases/latest/download/release-manifest.json";
pub const UPDATE_URL_ENV: &str = "LIVING_VOICES_UPDATE_URL";
pub const CHECK_INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);

const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Error, Debug)]
pub enum UpdateError {
    #[error("could not fetch the release manifest: {0}")]
    Fetch(String),
    #[error("could not read the release manifest: {0}")]
    Manifest(String),
    #[error("the release manifest returned {0}")]
    Status(String),
    #[error("could not override the release file: {0}")]
    Override(String),
    #[error("could not back up the database: {0}")]
    Backup(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    App,
    Schema,
    TextEngine,
    MediaEngine,
}

impl Change {
    pub fn label(self) -> &'static str {
        match self {
            Change::App => "app",
            Change::Schema => "schema",
            Change::TextEngine => "text engine",
            Change::MediaEngine => "media engine",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateAvailable {
    pub manifest: ReleaseManifest,
    pub app_changed: bool,
    pub schema_changed: bool,
    pub text_engine_changed: bool,
    pub media_engine_changed: bool,
}

impl UpdateAvailable {
    pub fn has_changes(&self) -> bool {
        self.app_changed
            || self.schema_changed
            || self.text_engine_changed
            || self.media_engine_changed
    }

    pub fn changes(&self) -> Vec<Change> {
        let mut changes = Vec::new();
        if self.app_changed {
            changes.push(Change::App);
        }
        if self.schema_changed {
            changes.push(Change::Schema);
        }
        if self.text_engine_changed {
            changes.push(Change::TextEngine);
        }
        if self.media_engine_changed {
            changes.push(Change::MediaEngine);
        }
        changes
    }

    pub fn needs_backup(&self) -> bool {
        self.schema_changed
    }
}

pub enum UpdateOutcome {
    EnginesUpdated,
    RestartRequired,
}

#[derive(Clone, Debug)]
pub struct UpdateCoordinator {
    paths: RuntimePaths,
    manifest_url: String,
}

impl UpdateCoordinator {
    pub fn new(paths: RuntimePaths) -> Self {
        let manifest_url =
            std::env::var(UPDATE_URL_ENV).unwrap_or_else(|_| DEFAULT_MANIFEST_URL.to_string());
        Self {
            paths,
            manifest_url,
        }
    }

    pub fn with_manifest_url(paths: RuntimePaths, manifest_url: impl Into<String>) -> Self {
        Self {
            paths,
            manifest_url: manifest_url.into(),
        }
    }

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

    async fn fetch_update(
        &self,
        config: &ConfigHandle,
        update: &UpdateAvailable,
    ) -> Result<UpdateOutcome, UpdateError> {
        let runtime_paths = config.runtime_paths();
        let release_files = config.release_files();
        let engine_store = runtime_paths.engine_store();

        let mut outcome = UpdateOutcome::EnginesUpdated;

        for change in update.changes() {
            match change {
                Change::MediaEngine => {
                    app_change::media_engine_change::exec_change(&engine_store, &release_files)
                        .await?
                }
                Change::TextEngine => {
                    app_change::text_engine_change::exec_change(&engine_store, &release_files)
                        .await?
                }
                Change::App => {
                    app_change::app_change::exec_change(&update.manifest).await?;
                    outcome = UpdateOutcome::RestartRequired;
                }
                Change::Schema => {
                    app_change::schema_change::exec_change(
                        &runtime_paths,
                        update.manifest.app.schema_version,
                    )?;
                    outcome = UpdateOutcome::RestartRequired;
                }
            }
        }

        Ok(outcome)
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

    fn manifest_url(&self) -> &str {
        &self.manifest_url
    }
}
