use std::fs::File;
use std::path::{Path, PathBuf};

use super::update_manager::{UpdateCoordinator, UpdateError};
use crate::backend::application::document::schema_sign::hash_only;
use crate::config::ReleaseFiles;
use crate::provision::manifest::release_manifest::{Asset, ReleaseManifest};

const DEFAULT_APP_BASE_URL: &str =
    "https://github.com/knands42/living-voices/releases/latest/download";
const DEFAULT_ENGINES_BASE_URL: &str =
    "https://github.com/knands42/living-voices/releases/download/engines-latest";

pub(super) struct ReleaseAssets<'a> {
    pub app: &'a Asset,
    pub text: &'a Asset,
    pub media: &'a Asset,
}

pub(super) struct Downloads {
    pub app: PathBuf,
    pub text: PathBuf,
    pub media: PathBuf,
}

impl UpdateCoordinator {
    pub(super) fn select_assets<'a>(
        &self,
        manifest: &'a ReleaseManifest,
    ) -> Result<ReleaseAssets<'a>, UpdateError> {
        let key = platform_key();
        Ok(ReleaseAssets {
            app: asset_for(&manifest.app.assets, &key, "app")?,
            text: asset_for(&manifest.engines.text.assets, &key, "text engine")?,
            media: asset_for(
                &manifest.engines.media.assets,
                std::env::consts::OS,
                "media engine",
            )?,
        })
    }

    pub(super) async fn download_assets(
        &self,
        staging: &Path,
        assets: &ReleaseAssets<'_>,
    ) -> Result<Downloads, UpdateError> {
        let app = self
            .download_asset(
                format!("{DEFAULT_APP_BASE_URL}/{}", assets.app.file),
                staging.join(&assets.app.file),
                assets.app,
            )
            .await?;
        let text = self
            .download_asset(
                format!("{DEFAULT_ENGINES_BASE_URL}/{}", assets.text.file),
                staging.join(&assets.text.file),
                assets.text,
            )
            .await?;
        let media = self
            .download_asset(
                format!("{DEFAULT_ENGINES_BASE_URL}/{}", assets.media.file),
                staging.join(&assets.media.file),
                assets.media,
            )
            .await?;

        Ok(Downloads { app, text, media })
    }

    async fn download_asset(
        &self,
        url: impl AsRef<str>,
        destination: PathBuf,
        asset: &Asset,
    ) -> Result<PathBuf, UpdateError> {
        crate::provision::fetch::to_file(url.as_ref(), &destination, |_, _, _| {})
            .await
            .map_err(UpdateError::Fetch)?;
        self.verify_asset(&destination, asset)?;
        Ok(destination)
    }

    fn verify_asset(&self, path: &Path, asset: &Asset) -> Result<(), UpdateError> {
        let file = File::open(path).map_err(|err| UpdateError::Verify(err.to_string()))?;
        let (sha256, size) = hash_only(file).map_err(|err| UpdateError::Verify(err.to_string()))?;

        if size != asset.size {
            return Err(UpdateError::Verify(format!(
                "{} is {size} bytes, expected {}",
                asset.file, asset.size
            )));
        }
        if sha256 != asset.sha256 {
            return Err(UpdateError::Verify(format!(
                "{} did not match its sha256",
                asset.file
            )));
        }

        Ok(())
    }
}

fn platform_key() -> String {
    if let Some(key) = appimage_key() {
        return key;
    }

    let file = ReleaseFiles::default().text_engine_release_file;
    let key = file.strip_prefix("llama-server-").unwrap_or(&file);
    key.strip_suffix(".exe").unwrap_or(key).to_string()
}

fn appimage_key() -> Option<String> {
    let path = PathBuf::from(std::env::var_os("APPIMAGE")?);
    let name = path.file_name()?.to_str()?;
    name.strip_prefix("LivingVoices-")?
        .strip_suffix(".AppImage")
        .map(str::to_string)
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

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn verify_asset_rejects_a_changed_file() {
        let root = std::env::temp_dir().join(format!("lv-verify-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).expect("dirs");
        let path = root.join("artifact.bin");
        std::fs::write(&path, b"release").expect("write");
        let asset = Asset {
            file: "artifact.bin".to_string(),
            sha256: "bad".to_string(),
            size: 7,
        };

        let coordinator =
            UpdateCoordinator::new(crate::config::runtime_paths::RuntimePaths::at(&root));
        assert!(coordinator.verify_asset(&path, &asset).is_err());
        std::fs::remove_dir_all(&root).ok();
    }
}
