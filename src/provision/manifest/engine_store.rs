use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::provision::comfy::layout::media_engine_id;
use crate::provision::llama::layout::text_engine_id;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Component {
    Text,
    Media,
}

impl Component {
    pub fn key(self) -> &'static str {
        match self {
            Component::Text => "text",
            Component::Media => "media",
        }
    }

    pub fn target_id(self) -> String {
        match self {
            Component::Text => text_engine_id(),
            Component::Media => media_engine_id(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ComponentRecord {
    id: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Installed {
    #[serde(default)]
    components: BTreeMap<String, ComponentRecord>,
}

#[derive(Debug, Clone)]
pub struct EngineStore {
    root: PathBuf,
}

impl EngineStore {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn engines_dir(&self) -> PathBuf {
        self.root.join("engines")
    }

    pub fn manifest_path(&self) -> PathBuf {
        self.root.join("installed.json")
    }

    pub fn component_dir_for(&self, component: Component, id: &str) -> PathBuf {
        self.engines_dir().join(component.key()).join(id)
    }

    pub fn active_id(&self, component: Component) -> String {
        self.load()
            .components
            .get(component.key())
            .map(|record| record.id.clone())
            .unwrap_or_else(|| component.target_id())
    }

    pub fn component_dir(&self, component: Component) -> PathBuf {
        self.component_dir_for(component, &self.active_id(component))
    }

    pub fn target_dir(&self, component: Component) -> PathBuf {
        self.component_dir_for(component, &component.target_id())
    }

    /// Writes the manifest once so every runtime has an explicit active
    /// component table, filling missing entries with this build's targets.
    pub fn ensure_initialized(&self) -> Result<(), String> {
        let mut installed = self.load();
        let mut changed = false;
        for component in [Component::Text, Component::Media] {
            if !installed.components.contains_key(component.key()) {
                installed.components.insert(
                    component.key().to_string(),
                    ComponentRecord {
                        id: component.target_id(),
                    },
                );
                changed = true;
            }
        }
        if changed {
            self.save(&installed)?;
        }
        Ok(())
    }

    pub fn activate(&self, component: Component, id: &str) -> Result<(), String> {
        let mut installed = self.load();
        installed.components.insert(
            component.key().to_string(),
            ComponentRecord { id: id.to_string() },
        );
        self.save(&installed)
    }

    fn load(&self) -> Installed {
        let path = self.manifest_path();
        let Ok(text) = fs::read_to_string(&path) else {
            return Installed::default();
        };

        match serde_json::from_str(&text) {
            Ok(installed) => installed,
            Err(err) => {
                log::warn!("could not read {}: {err}", path.display());
                Installed::default()
            }
        }
    }

    fn save(&self, installed: &Installed) -> Result<(), String> {
        fs::create_dir_all(&self.root)
            .map_err(|err| format!("could not create {}: {err}", self.root.display()))?;

        let path = self.manifest_path();
        let body = serde_json::to_string_pretty(installed)
            .map_err(|err| format!("could not encode {}: {err}", path.display()))?;
        let staging = Path::new(&path).with_extension("json.tmp");

        fs::write(&staging, body)
            .map_err(|err| format!("could not write {}: {err}", staging.display()))?;

        if let Err(_err) = fs::rename(&staging, &path) {
            let _ = fs::remove_file(&path);
            return fs::rename(&staging, &path)
                .map_err(|err| format!("could not install {}: {err}", path.display()));
        }

        Ok(())
    }
}
