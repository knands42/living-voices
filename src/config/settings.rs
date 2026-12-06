use serde::{Deserialize, Serialize};
use std::io::Error as IoError;
use std::path::Path;

use super::{DirectorSettings, MemorySettings, Models, SetupSettings};

#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub models: Models,
    pub memory: MemorySettings,
    pub director: DirectorSettings,
    pub setup: SetupSettings,
}

impl Settings {
    pub fn load(path: &Path) -> Self {
        Self::load_layered(&[path])
    }

    /// Debug builds layer `config-local.toml` over `config.toml`, so the local
    /// file only has to carry the keys it changes.
    #[cfg(debug_assertions)]
    pub fn load_with_override(base: &Path, overrides: &Path) -> Self {
        if !overrides.exists() {
            return Self::load(base);
        }

        log::info!("Config overrides from {}", overrides.display());
        Self::load_layered(&[base, overrides])
    }

    fn load_layered(paths: &[&Path]) -> Self {
        let mut merged = toml::Value::Table(toml::Table::new());

        for path in paths {
            match Self::read_layer(path) {
                Ok(value) => merge(&mut merged, value),
                Err(err) => log::warn!("Ignoring {err}"),
            }
        }

        merged.try_into().unwrap_or_else(|err| {
            log::warn!("Invalid config: {err}");
            Self::default()
        })
    }

    fn read_layer(path: &Path) -> Result<toml::Value, String> {
        let text = std::fs::read_to_string(path)
            .map_err(|err| format!("config at {}: {err}", path.display()))?;
        let value: toml::Value =
            toml::from_str(&text).map_err(|err| format!("config at {}: {err}", path.display()))?;

        // A layer with a wrong type must not poison the layers under it.
        value
            .clone()
            .try_into::<Settings>()
            .map_err(|err| format!("config at {}: {err}", path.display()))?;

        Ok(value)
    }

    /// The commented template shipped with the binary, for a machine that has
    /// never run before.
    pub fn write_template(path: &Path) -> Result<(), IoError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        std::fs::write(path, include_str!("../../config.toml").as_bytes())?;

        log::info!("Default config created at {}", path.display());
        Ok(())
    }

    pub fn update_file(&self, path: &Path) -> Result<(), IoError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let body = toml::to_string_pretty(self).map_err(IoError::other)?;
        std::fs::write(path, body)?;
        log::info!("Config written to {}", path.display());

        Ok(())
    }
}

fn merge(base: &mut toml::Value, overrides: toml::Value) {
    match overrides {
        toml::Value::Table(override_table) => match base {
            toml::Value::Table(base_table) => {
                for (key, value) in override_table {
                    match base_table.get_mut(&key) {
                        Some(slot) => merge(slot, value),
                        None => {
                            base_table.insert(key, value);
                        }
                    }
                }
            }
            slot => *slot = toml::Value::Table(override_table),
        },
        other => *base = other,
    }
}
