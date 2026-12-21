use std::path::{Path, PathBuf};

use crate::provision::manifest::engine_store::{Component, EngineStore};

const CONFIG_FILE: &str = "config.toml";
#[cfg(debug_assertions)]
const LOCAL_CONFIG_FILE: &str = "config-local.toml";
const DB_FILE: &str = "living_voices.db";
const LOG_FILE: &str = "living-voices.log";
pub const UPDATE_SCRIPT_FILE: &str = "update.cmd";

/// Runtime layout: one centralized place for all app paths.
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
        let engine_payload = std::env::var_os("LIVING_VOICES_ENGINES")
            .map(PathBuf::from)
            .unwrap_or_else(|| root.clone());

        Self::with_engine_payload(root, engine_payload)
    }

    pub fn with_engine_payload(
        root: impl Into<PathBuf>,
        engine_payload: impl Into<PathBuf>,
    ) -> Self {
        let root = root.into();
        #[cfg(debug_assertions)]
        let config_file = root.join(LOCAL_CONFIG_FILE);
        #[cfg(not(debug_assertions))]
        let config_file = root.join(CONFIG_FILE);

        Self {
            root,
            config_file,
            engine_payload: engine_payload.into(),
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

    pub fn update_script(&self) -> PathBuf {
        #[cfg(windows)]
        if let Ok(exe) = std::env::current_exe()
            && let Some(dir) = exe.parent()
        {
            let installed = dir.join(UPDATE_SCRIPT_FILE);
            if installed.is_file() {
                return installed;
            }
            #[cfg(debug_assertions)]
            {
                let source = repo_root().join("assets").join(UPDATE_SCRIPT_FILE);
                if source.is_file() {
                    return source;
                }
            }
            return installed;
        }
        self.root.join(UPDATE_SCRIPT_FILE)
    }

    pub fn export_dir(&self) -> PathBuf {
        self.root.join("export")
    }

    pub fn backups_dir(&self) -> PathBuf {
        self.root.join("backups")
    }

    pub fn updates_dir(&self) -> PathBuf {
        self.root.join("updates")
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
        self.root.join("llama")
    }

    pub fn llama_models_dir(&self) -> PathBuf {
        self.llama_dir().join("models")
    }

    pub fn llama_loras_dir(&self) -> PathBuf {
        self.llama_dir().join("loras")
    }

    pub fn comfy_dir(&self) -> PathBuf {
        self.root.join("comfyui")
    }

    pub fn comfy_output_dir(&self) -> PathBuf {
        self.comfy_dir().join("output")
    }

    pub fn comfy_models_dir(&self) -> PathBuf {
        self.comfy_dir().join("models")
    }

    pub fn comfy_loras_dir(&self) -> PathBuf {
        self.comfy_models_dir().join("loras")
    }

    pub fn comfy_custom_nodes_dir(&self) -> PathBuf {
        self.media_engine_dir().join("custom_nodes")
    }

    pub fn adopt_legacy_models(&self) -> Result<(), String> {
        let store = self.engine_store();
        for (component, subdir, destination) in [
            (Component::Text, "models", self.llama_models_dir()),
            (Component::Text, "loras", self.llama_loras_dir()),
            (Component::Media, "models", self.comfy_models_dir()),
        ] {
            let source = store.component_dir(component).join(subdir);
            move_missing(&source, &destination)
                .map_err(|err| format!("could not move {}: {err}", source.display()))?;
        }
        Ok(())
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

pub fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

#[cfg(not(debug_assertions))]
fn release_root() -> PathBuf {
    if let Ok(home) = std::env::var("LIVING_VOICES_HOME") {
        return PathBuf::from(home);
    }

    let home = std::env::home_dir().expect("could not find the user home directory");
    home.join(".living-voices")
}

fn move_missing(source: &Path, destination: &Path) -> std::io::Result<()> {
    if !source.is_dir() {
        return Ok(());
    }
    std::fs::create_dir_all(destination)?;
    for entry in std::fs::read_dir(source)? {
        let entry = entry?;
        let from = entry.path();
        let to = destination.join(entry.file_name());
        if from.is_dir() {
            move_missing(&from, &to)?;
        } else if !to.exists() {
            std::fs::rename(&from, &to)?;
        }
    }
    Ok(())
}
