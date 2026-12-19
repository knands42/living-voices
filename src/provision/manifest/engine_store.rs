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

#[cfg(test)]
mod test {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "living_voices_store_{name}_{}",
            uuid::Uuid::new_v4()
        ))
    }

    #[test]
    fn missing_manifest_falls_back_to_build_targets_and_is_written_once() {
        // given an empty root
        let root = scratch("initialise");
        let store = EngineStore::new(&root);

        // when resolving before any manifest exists
        assert_eq!(
            store.active_id(Component::Text),
            Component::Text.target_id()
        );
        assert_eq!(
            store.component_dir(Component::Text),
            root.join("engines")
                .join("text")
                .join(Component::Text.target_id())
        );

        // when initialized
        store.ensure_initialized().expect("write manifest");

        // then both components are recorded and the file parses
        let manifest = store.manifest_path();
        assert!(manifest.is_file());
        let installed: Installed =
            serde_json::from_str(&fs::read_to_string(&manifest).expect("read manifest"))
                .expect("parse manifest");
        assert_eq!(installed.components.len(), 2);
        assert_eq!(installed.components["text"].id, Component::Text.target_id());
        assert_eq!(
            installed.components["media"].id,
            Component::Media.target_id()
        );

        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn activating_a_component_switches_the_resolved_directory() {
        // given a store with the target active
        let root = scratch("activate");
        let store = EngineStore::new(&root);
        store
            .activate(Component::Text, "llama-next")
            .expect("activate");

        // then the manifest points at the new id and paths follow it
        assert_eq!(store.active_id(Component::Text), "llama-next");
        assert_eq!(
            store.component_dir(Component::Text),
            root.join("engines/text/llama-next")
        );

        std::fs::remove_dir_all(&root).ok();
    }
}
