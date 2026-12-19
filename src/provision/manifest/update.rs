use std::time::Duration;

use thiserror::Error;

use super::build_info::BuildInfo;
use super::engine_store::Component;
use super::release_manifest::ReleaseManifest;
use crate::workspace::RuntimePaths;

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

    pub fn manifest_url(&self) -> &str {
        &self.manifest_url
    }

    pub fn compare(&self, remote: &ReleaseManifest) -> Option<UpdateAvailable> {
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

    /// Applying updates lands here next; for now the check only reports them.
    pub async fn fetch_update(&self, _update: &UpdateAvailable) -> Result<(), UpdateError> {
        Ok(())
    }
}

#[cfg(test)]
mod test {
    use super::*;

    fn coordinator() -> (UpdateCoordinator, std::path::PathBuf) {
        let root =
            std::env::temp_dir().join(format!("living_voices_update_{}", uuid::Uuid::new_v4()));
        let paths = RuntimePaths::at(&root);
        (
            UpdateCoordinator::with_manifest_url(paths, "http://example.invalid/manifest.json"),
            root,
        )
    }

    #[test]
    fn current_manifest_reports_no_update() {
        let (coordinator, root) = coordinator();
        let remote = ReleaseManifest::current();

        assert_eq!(coordinator.compare(&remote), None);

        std::fs::remove_dir_all(root).ok();
    }

    #[test]
    fn differing_app_schema_and_engines_are_classified_separately() {
        let (coordinator, root) = coordinator();

        let mut app_only = ReleaseManifest::current();
        app_only.app.version = "0.2.0".to_string();
        let update = coordinator.compare(&app_only).expect("app update");
        assert_eq!(update.changes(), vec![Change::App]);
        assert!(!update.needs_backup());

        let mut schema = ReleaseManifest::current();
        schema.app.schema_version += 1;
        let update = coordinator.compare(&schema).expect("schema update");
        assert_eq!(update.changes(), vec![Change::Schema]);
        assert!(update.needs_backup());

        let mut engines = ReleaseManifest::current();
        engines.engines.text.id = "llama-next".to_string();
        engines.engines.media.id = "comfyui-next".to_string();
        let update = coordinator.compare(&engines).expect("engine update");
        assert_eq!(
            update.changes(),
            vec![Change::TextEngine, Change::MediaEngine]
        );
        assert!(!update.needs_backup());

        std::fs::remove_dir_all(root).ok();
    }

    #[test]
    fn active_engine_record_is_compared_not_the_build_target() {
        let (coordinator, root) = coordinator();
        coordinator
            .paths
            .engine_store()
            .activate(Component::Text, "llama-next")
            .expect("activate");

        let mut remote = ReleaseManifest::current();
        remote.engines.text.id = "llama-next".to_string();
        assert!(
            coordinator.compare(&remote).is_none(),
            "a newer installed engine matches the remote id"
        );

        remote.engines.text.id = "llama-newer".to_string();
        let update = coordinator.compare(&remote).expect("remote newer");
        assert!(update.text_engine_changed);

        std::fs::remove_dir_all(root).ok();
    }
}
