use std::fs;
use std::path::{Path, PathBuf};

use crate::provision::manifest::engine_store::{Component, EngineStore};

const CONFIG_FILE: &str = "config.toml";
#[cfg(debug_assertions)]
const LOCAL_CONFIG_FILE: &str = "config-local.toml";
const DB_FILE: &str = "living_voices.db";
const LOG_FILE: &str = "living-voices.log";

/// Where build tooling and debug runs find the source tree.
pub fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Runtime layout: one writable home for config, data and engines, plus the
/// read-only engine payload shipped by a release when one exists.
#[derive(Debug, Clone)]
pub struct RuntimePaths {
    root: PathBuf,
    config_file: PathBuf,
    engine_payload: PathBuf,
}

impl Default for RuntimePaths {
    fn default() -> Self {
        Self::resolve()
    }
}

impl RuntimePaths {
    pub fn resolve() -> Self {
        #[cfg(debug_assertions)]
        let root = repo_root();

        #[cfg(not(debug_assertions))]
        let root = release_root();

        Self::at(root)
    }

    pub fn at(root: impl Into<PathBuf>) -> Self {
        let root = root.into();
        #[cfg(debug_assertions)]
        let config_file = root.join(LOCAL_CONFIG_FILE);
        #[cfg(not(debug_assertions))]
        let config_file = root.join(CONFIG_FILE);

        let engine_payload = std::env::var_os("LIVING_VOICES_ENGINES")
            .map(PathBuf::from)
            .unwrap_or_else(|| root.clone());

        Self {
            root,
            config_file,
            engine_payload,
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn config_dir(&self) -> &Path {
        &self.root
    }

    pub fn config_file(&self) -> &Path {
        &self.config_file
    }

    pub fn db_path(&self) -> PathBuf {
        self.root.join(DB_FILE)
    }

    pub fn log_file(&self) -> PathBuf {
        self.root.join(LOG_FILE)
    }

    pub fn export_dir(&self) -> PathBuf {
        self.root.join("export")
    }

    pub fn backups_dir(&self) -> PathBuf {
        self.root.join("backups")
    }

    pub fn backup_path(&self, from_version: i64, to_version: i64) -> PathBuf {
        self.backups_dir()
            .join(format!("living_voices-v{from_version}-to-v{to_version}.db"))
    }

    pub fn engine_store(&self) -> EngineStore {
        EngineStore::new(&self.root)
    }

    pub fn text_engine_dir(&self) -> PathBuf {
        self.engine_store().component_dir(Component::Text)
    }

    pub fn media_engine_dir(&self) -> PathBuf {
        self.engine_store().component_dir(Component::Media)
    }

    pub fn llama_dir(&self) -> PathBuf {
        self.text_engine_dir()
    }

    pub fn llama_models_dir(&self) -> PathBuf {
        self.llama_dir().join("models")
    }

    pub fn llama_loras_dir(&self) -> PathBuf {
        self.llama_dir().join("loras")
    }

    pub fn comfy_dir(&self) -> PathBuf {
        self.media_engine_dir()
    }

    pub fn comfy_output_dir(&self) -> PathBuf {
        self.root.join("comfyui").join("output")
    }

    /// Moves galleries written inside an engine install into the stable output
    /// directory, so replacing an engine never hides existing art.
    pub fn adopt_legacy_gallery(&self) -> Result<(), String> {
        let media_root = self.engine_store().engines_dir().join("media");
        let Ok(engines) = fs::read_dir(&media_root) else {
            return Ok(());
        };

        let target = self.comfy_output_dir().join("adventures");
        let mut moved = 0;
        for engine in engines.flatten() {
            let legacy = engine.path().join("output").join("adventures");
            if !legacy.is_dir() {
                continue;
            }
            moved += merge_missing(&legacy, &target)?;
        }

        if moved > 0 {
            log::info!(
                "moved {moved} legacy gallery file(s) into {}",
                target.display()
            );
        }
        Ok(())
    }

    pub fn comfy_models_dir(&self) -> PathBuf {
        self.comfy_dir().join("models")
    }

    pub fn comfy_loras_dir(&self) -> PathBuf {
        self.comfy_models_dir().join("loras")
    }

    pub fn comfy_custom_nodes_dir(&self) -> PathBuf {
        self.comfy_dir().join("custom_nodes")
    }

    pub fn engine_payload(&self) -> &Path {
        &self.engine_payload
    }

    /// A file the release ships: an installed copy under the writable root
    /// wins, the bundled payload is the fallback.
    pub fn bundled(&self, relative: &str) -> PathBuf {
        let installed = self.root.join(relative);
        if installed.exists() {
            installed
        } else {
            self.engine_payload.join(relative)
        }
    }
}

#[cfg(not(debug_assertions))]
fn release_root() -> PathBuf {
    if let Ok(home) = std::env::var("LIVING_VOICES_HOME") {
        return PathBuf::from(home);
    }

    let home = std::env::home_dir().expect("could not find the user home directory");
    home.join(".living-voices")
}

fn merge_missing(from: &Path, to: &Path) -> Result<u64, String> {
    fs::create_dir_all(to).map_err(|err| format!("could not create {}: {err}", to.display()))?;

    let mut moved = 0;
    let entries =
        fs::read_dir(from).map_err(|err| format!("could not read {}: {err}", from.display()))?;

    for entry in entries {
        let entry = entry.map_err(|err| format!("could not read {}: {err}", from.display()))?;
        let source = entry.path();
        let destination = to.join(entry.file_name());

        if source.is_dir() {
            moved += merge_missing(&source, &destination)?;
        } else if !destination.exists() {
            if fs::rename(&source, &destination).is_err() {
                fs::copy(&source, &destination).map_err(|err| {
                    format!(
                        "could not move {} to {}: {err}",
                        source.display(),
                        destination.display()
                    )
                })?;
                fs::remove_file(&source)
                    .map_err(|err| format!("could not remove {}: {err}", source.display()))?;
            }
            moved += 1;
        }
    }

    Ok(moved)
}
