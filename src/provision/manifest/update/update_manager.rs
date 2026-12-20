use std::time::Duration;

use thiserror::Error;

use crate::config::runtime_paths::RuntimePaths;
use crate::provision::manifest::release_manifest::ReleaseManifest;

pub const DEFAULT_MANIFEST_URL: &str =
    "https://github.com/knands42/living-voices/releases/latest/download/release-manifest.json";
pub const UPDATE_URL_ENV: &str = "LIVING_VOICES_UPDATE_URL";
pub const CHECK_INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);

#[derive(Error, Debug)]
pub enum UpdateError {
    #[error("could not fetch the release manifest: {0}")]
    Fetch(String),
    #[error("could not read the release manifest: {0}")]
    Manifest(String),
    #[error("the release manifest returned {0}")]
    Status(String),
    #[error("could not verify the release file: {0}")]
    Verify(String),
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
    RestartRequired,
}

#[derive(Clone, Debug)]
pub struct UpdateCoordinator {
    pub(super) paths: RuntimePaths,
    pub(super) manifest_url: String,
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
}
