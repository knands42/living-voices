use std::fs;
use std::time::Duration;

use thiserror::Error;

use super::build_info::BuildInfo;
use super::engine_store::Component;
use super::release_manifest::{Asset, ReleaseManifest};
use super::update_files::{
    DEFAULT_APP_BASE_URL, DEFAULT_ENGINES_BASE_URL, app_target, backup_database, download_asset,
    make_executable, platform_key, replace_file, stage_app,
};
use crate::backend::application::engines::EnginesHandle;
use crate::config::runtime_paths::RuntimePaths;
use crate::provision::llama::layout::LLAMA_SERVER_BIN;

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

    pub async fn fetch_update(
        &self,
        engines: &EnginesHandle,
        update: &UpdateAvailable,
    ) -> Result<UpdateOutcome, UpdateError> {
        let paths = &self.paths;
        let manifest = &update.manifest;

        if update.schema_changed {
            backup_database(paths, manifest.app.schema_version).await?;
        }

        let key = platform_key();
        let app_asset = asset_for(&manifest.app.assets, &key, "app")?;
        let text_asset = asset_for(&manifest.engines.text.assets, &key, "text engine")?;
        let media_asset = asset_for(
            &manifest.engines.media.assets,
            std::env::consts::OS,
            "media engine",
        )?;

        let release = manifest.app.version.replace(['/', '\\'], "-");
        let staging = paths.updates_dir().join(&release);
        if staging.exists() {
            fs::remove_dir_all(&staging).map_err(|err| UpdateError::Override(err.to_string()))?;
        }
        fs::create_dir_all(&staging).map_err(|err| UpdateError::Override(err.to_string()))?;

        let app_file = staging.join(&app_asset.file);
        download_asset(
            format!("{DEFAULT_APP_BASE_URL}/{}", app_asset.file),
            &app_file,
            app_asset,
        )
        .await?;

        let text_file = staging.join(&text_asset.file);
        download_asset(
            format!("{DEFAULT_ENGINES_BASE_URL}/{}", text_asset.file),
            &text_file,
            text_asset,
        )
        .await?;

        let media_file = staging.join(&media_asset.file);
        download_asset(
            format!("{DEFAULT_ENGINES_BASE_URL}/{}", media_asset.file),
            &media_file,
            media_asset,
        )
        .await?;

        let media_dir = staging.join("media");
        crate::provision::extract::tar_zst(&media_file, &media_dir)
            .map_err(UpdateError::Override)?;

        let target = app_target()?;
        engines.stop().await;

        let store = paths.engine_store();
        let old_text = store.active_id(Component::Text);
        let old_media = store.active_id(Component::Media);

        let text_dir = store.component_dir_for(Component::Text, &manifest.engines.text.id);
        let media_target = store.component_dir_for(Component::Media, &manifest.engines.media.id);

        if media_target.exists() {
            fs::remove_dir_all(&media_target)
                .map_err(|err| UpdateError::Override(err.to_string()))?;
        }
        if let Some(parent) = media_target.parent() {
            fs::create_dir_all(parent).map_err(|err| UpdateError::Override(err.to_string()))?;
        }
        fs::rename(&media_dir, &media_target)
            .map_err(|err| UpdateError::Override(err.to_string()))?;

        let text_target = text_dir.join(format!(
            "{LLAMA_SERVER_BIN}{}",
            std::env::consts::EXE_SUFFIX
        ));
        replace_file(&text_file, &text_target)?;
        make_executable(&text_target)?;

        stage_app(&app_file, &target)?;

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

        let _ = fs::remove_dir_all(&staging);
        Ok(UpdateOutcome::RestartRequired)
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

    pub fn restart_app(&self) -> ! {
        super::update_files::restart_app(&self.paths)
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

fn asset_for<'a>(
    assets: &'a std::collections::BTreeMap<String, Asset>,
    key: &str,
    kind: &str,
) -> Result<&'a Asset, UpdateError> {
    assets
        .get(key)
        .ok_or_else(|| UpdateError::Override(format!("release has no {kind} asset for {key}")))
}

pub fn restart_app(paths: &RuntimePaths) -> ! {
    super::update_files::restart_app(paths)
}

pub fn pending_restart_exists() -> bool {
    super::update_files::pending_app_exists()
}
