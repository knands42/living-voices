use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::build_info::BuildInfo;
use super::engine_store::Component;
use crate::backend::application::document::schema_sign::hash_only;
use crate::provision::comfy::layout::comfy_bundle_name;
use crate::provision::llama::layout::text_engine_id;

pub const MANIFEST_FILE: &str = "release-manifest.json";
pub const MANIFEST_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asset {
    pub file: String,
    pub sha256: String,
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppRelease {
    pub version: String,
    pub schema_version: i64,
    #[serde(default)]
    pub assets: BTreeMap<String, Asset>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EngineRelease {
    pub id: String,
    #[serde(default)]
    pub assets: BTreeMap<String, Asset>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnginesRelease {
    pub text: EngineRelease,
    pub media: EngineRelease,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseManifest {
    pub manifest_version: u32,
    pub app: AppRelease,
    pub engines: EnginesRelease,
}

impl ReleaseManifest {
    pub fn current() -> Self {
        let build = BuildInfo::current();
        Self {
            manifest_version: MANIFEST_VERSION,
            app: AppRelease {
                version: build.app_version.to_string(),
                schema_version: build.schema_version,
                assets: BTreeMap::new(),
            },
            engines: EnginesRelease {
                text: EngineRelease {
                    id: Component::Text.target_id(),
                    assets: BTreeMap::new(),
                },
                media: EngineRelease {
                    id: Component::Media.target_id(),
                    assets: BTreeMap::new(),
                },
            },
        }
    }

    pub fn collect_dir(&mut self, dir: &Path) -> Result<(), String> {
        let mut files = Vec::new();
        collect_files(dir, &mut files)?;
        files.sort();

        for path in files {
            let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            self.collect_file(&path, name)?;
        }

        Ok(())
    }

    pub fn collect_file(&mut self, path: &Path, name: &str) -> Result<(), String> {
        if name == MANIFEST_FILE || name.ends_with(".sha256") || name.ends_with(".tmp") {
            return Ok(());
        }

        let target = classify(name);
        let Some(target) = target else {
            return Ok(());
        };

        let asset = asset_for(path, name)?;
        match target {
            Target::App(key) => {
                self.app.assets.insert(key, asset);
            }
            Target::Text(key) => {
                self.engines.text.assets.insert(key, asset);
            }
            Target::Media(key) => {
                self.engines.media.assets.insert(key, asset);
            }
        }

        Ok(())
    }

    pub fn write(&self, directory: &Path) -> Result<PathBuf, String> {
        fs::create_dir_all(directory)
            .map_err(|err| format!("could not create {}: {err}", directory.display()))?;
        let path = directory.join(MANIFEST_FILE);
        let body = serde_json::to_string_pretty(self)
            .map_err(|err| format!("could not encode manifest: {err}"))?;
        fs::write(&path, format!("{body}\n"))
            .map_err(|err| format!("could not write {}: {err}", path.display()))?;
        Ok(path)
    }

    pub fn expected_media_bundle() -> String {
        comfy_bundle_name()
    }
}

enum Target {
    App(String),
    Text(String),
    Media(String),
}

fn classify(name: &str) -> Option<Target> {
    if let Some(rest) = name.strip_prefix("LivingVoices-") {
        if let Some(key) = rest.strip_suffix(".AppImage") {
            return Some(Target::App(key.to_string()));
        }
        if let Some(key) = rest.strip_suffix("-setup.exe") {
            return Some(Target::App(key.to_string()));
        }
    }

    if let Some(rest) = name.strip_prefix("llama-server-") {
        let key = rest.strip_suffix(".exe").unwrap_or(rest);
        return Some(Target::Text(key.to_string()));
    }

    if name.starts_with("comfyui-") && name.ends_with(".tar.zst") {
        let os = name
            .trim_end_matches(".tar.zst")
            .rsplit_once('-')
            .map(|(_, os)| os.to_string())
            .unwrap_or_else(|| name.to_string());
        return Some(Target::Media(os));
    }

    let _ = text_engine_id();
    None
}

fn collect_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(err) => return Err(format!("could not read {}: {err}", dir.display())),
    };

    for entry in entries {
        let entry = entry.map_err(|err| format!("could not read {}: {err}", dir.display()))?;
        let path = entry.path();
        if path.is_dir() {
            collect_files(&path, out)?;
        } else if path.is_file() {
            out.push(path);
        }
    }

    Ok(())
}

fn asset_for(path: &Path, name: &str) -> Result<Asset, String> {
    let file =
        fs::File::open(path).map_err(|err| format!("could not open {}: {err}", path.display()))?;
    let (sha256, size) =
        hash_only(file).map_err(|err| format!("could not hash {}: {err}", path.display()))?;

    Ok(Asset {
        file: name.to_string(),
        sha256,
        size,
    })
}

#[cfg(test)]
mod test {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "living_voices_manifest_{name}_{}",
            uuid::Uuid::new_v4()
        ))
    }

    #[test]
    fn scans_app_text_and_media_assets_into_one_manifest() {
        // given a release directory with one artifact of each kind
        let dir = scratch("scan");
        fs::create_dir_all(&dir).expect("create dir");
        for file in [
            "LivingVoices-linux-x86_64-default-vulkan.AppImage",
            "LivingVoices-windows-x86_64-vulkan-setup.exe",
            "llama-server-linux-x86_64-default-vulkan",
            "comfyui-v0.44.1-linux.tar.zst",
        ] {
            fs::write(dir.join(file), b"artifact").expect("write artifact");
        }

        // when collected
        let mut manifest = ReleaseManifest::current();
        manifest.collect_dir(&dir).expect("collect");

        // then app, text and media assets are all classified by filename
        assert_eq!(manifest.app.version, env!("CARGO_PKG_VERSION"));
        assert!(
            manifest
                .app
                .assets
                .contains_key("linux-x86_64-default-vulkan")
        );
        assert!(manifest.app.assets.contains_key("windows-x86_64-vulkan"));
        assert!(
            manifest
                .engines
                .text
                .assets
                .contains_key("linux-x86_64-default-vulkan")
        );
        assert_eq!(manifest.engines.media.id, Component::Media.target_id());
        assert!(manifest.engines.media.assets.contains_key("linux"));
        assert_eq!(manifest.manifest_version, MANIFEST_VERSION);

        // and the written manifest round-trips
        let path = manifest.write(&dir).expect("write manifest");
        let decoded: ReleaseManifest =
            serde_json::from_str(&fs::read_to_string(path).expect("read")).expect("parse");
        assert_eq!(decoded, manifest);

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn ignores_checksums_and_unknown_files() {
        let dir = scratch("ignore");
        fs::create_dir_all(&dir).expect("create dir");
        fs::write(
            dir.join("LivingVoices-linux-x86_64.AppImage.sha256"),
            b"digest",
        )
        .expect("write");
        fs::write(dir.join("notes.txt"), b"hello").expect("write");

        let mut manifest = ReleaseManifest::current();
        manifest.collect_dir(&dir).expect("collect");

        assert!(manifest.app.assets.is_empty());
        assert!(manifest.engines.text.assets.is_empty());
        assert!(manifest.engines.media.assets.is_empty());

        fs::remove_dir_all(&dir).ok();
    }
}
