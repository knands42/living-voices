use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use super::base_dir;
use crate::provision::comfy::layout::comfy_dir;
use crate::provision::llama::layout::llama_dir;

const DEFAULT_TEXT_MODEL_URL: &str = "http://localhost:11434/v1";
const DEFAULT_MEMORY_MODEL_URL: &str = "http://localhost:11434/v1";
const DEFAULT_IMAGE_MODEL_URL: &str = "http://localhost:8188";
const DEFAULT_IMAGE_OUTPUT_DIR: &str = "comfyui/output";

const DEFAULT_CAST_TEMPERATURE: f32 = 0.85;
const DEFAULT_PERSONA_TEMPERATURE: f32 = 0.9;
const DEFAULT_NARRATOR_TEMPERATURE: f32 = 0.7;
const DEFAULT_MEMORY_TEMPERATURE: f32 = 0.1;
const DEFAULT_REQUEST_TIMEOUT_SECS: u16 = 120;
const DEFAULT_KEEP_ALIVE: &str = "5m";

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum SupportedModel {
    Qwen,
    FluxQ4,
    FluxQ8,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(default)]
pub struct Models {
    pub cast: TextModel,
    pub persona: TextModel,
    pub narrator: TextModel,
    pub memory: TextModel,
    pub image: ImageModel,
}

impl Default for Models {
    fn default() -> Self {
        Self {
            cast: TextModel::cast_default(),
            persona: TextModel::persona_default(),
            narrator: TextModel::narrator_default(),
            memory: TextModel::memory_default(),
            image: ImageModel::default(),
        }
    }
}

/// Which voice the one chat engine is serving right now.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum TextRole {
    #[default]
    Cast,
    Persona,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(default)]
pub struct TextModel {
    /// Fallback endpoint. A provisioned text engine replaces it through
    pub enabled: bool,
    pub base_url: String,
    pub model: String,
    pub temperature: f32,
    pub request_timeout_secs: u16,
    /// Ollama's `keep_alive`, e.g. "5m", "1h", "0" to unload, "-1" to keep forever.
    pub keep_alive: String,
}

impl TextModel {
    pub fn cast_default() -> Self {
        Self {
            temperature: DEFAULT_CAST_TEMPERATURE,
            ..Self::default()
        }
    }

    pub fn persona_default() -> Self {
        Self {
            temperature: DEFAULT_PERSONA_TEMPERATURE,
            ..Self::default()
        }
    }

    pub fn narrator_default() -> Self {
        Self {
            temperature: DEFAULT_NARRATOR_TEMPERATURE,
            enabled: false,
            ..Self::default()
        }
    }

    pub fn memory_default() -> Self {
        Self {
            temperature: DEFAULT_MEMORY_TEMPERATURE,
            base_url: DEFAULT_MEMORY_MODEL_URL.to_string(),
            ..Self::default()
        }
    }

    pub fn with_endpoint(mut self, base_url: &str) -> Self {
        self.base_url = format!("{}/v1", base_url.trim_end_matches('/'));
        self
    }

    pub fn loras_dir(&self) -> PathBuf {
        let dir = llama_dir().join("loras");
        if let Err(err) = std::fs::create_dir_all(&dir) {
            log::warn!("could not create {}: {err}", dir.display());
        }
        dir
    }
}

impl Default for TextModel {
    fn default() -> Self {
        Self {
            enabled: true,
            base_url: DEFAULT_TEXT_MODEL_URL.to_string(),
            model: String::new(),
            temperature: DEFAULT_CAST_TEMPERATURE,
            request_timeout_secs: DEFAULT_REQUEST_TIMEOUT_SECS,
            keep_alive: DEFAULT_KEEP_ALIVE.to_string(),
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(default)]
pub struct ImageModel {
    pub enabled: bool,
    pub backend: String,
    pub base_url: String,
    pub workflow: SupportedModel,
    pub output_dir: PathBuf,
}

impl ImageModel {
    pub fn with_endpoint(mut self, base_url: &str) -> Self {
        self.base_url = base_url.trim_end_matches('/').to_string();
        self
    }

    pub fn loras_dir(&self) -> PathBuf {
        let dir = comfy_dir().join("models").join("loras");
        if let Err(err) = std::fs::create_dir_all(&dir) {
            log::warn!("could not create {}: {err}", dir.display());
        }
        dir
    }
}

impl Default for ImageModel {
    fn default() -> Self {
        Self {
            enabled: true,
            backend: "comfyui".to_string(),
            base_url: DEFAULT_IMAGE_MODEL_URL.to_string(),
            workflow: SupportedModel::FluxQ8,
            output_dir: base_dir().join(DEFAULT_IMAGE_OUTPUT_DIR),
        }
    }
}
