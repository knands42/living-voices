use crate::provision::comfy::layout::COMFY_VERSION;
use crate::provision::llama::layout::LLAMA_SERVER_BIN;

pub const DEFAULT_TEXT_ENGINE_VARIANT: &str = "default";
pub const DEFAULT_TEXT_ENGINE_BACKEND: &str = "vulkan";

pub const PROVIDED_ADAPTERS: &[&str] = &[
    "goodness.gguf",
    "humor.gguf",
    "impulsiveness.gguf",
    "loving.gguf",
    "mathematical.gguf",
    "nonchalance.gguf",
    "poeticism.gguf",
    "remorse.gguf",
    "sarcasm.gguf",
    "sycophancy.gguf",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseFiles {
    pub text_engine_release_file: String,
    pub media_engine_release_file: String,
    pub adapters: &'static [&'static str],
}

impl Default for ReleaseFiles {
    fn default() -> Self {
        Self::new(DEFAULT_TEXT_ENGINE_VARIANT, DEFAULT_TEXT_ENGINE_BACKEND)
    }
}

impl ReleaseFiles {
    pub fn new(variant: &str, backend: &str) -> Self {
        Self {
            text_engine_release_file: text_engine_release_file(variant, backend),
            media_engine_release_file: media_engine_release_file(std::env::consts::OS),
            adapters: PROVIDED_ADAPTERS,
        }
    }
}

pub fn text_engine_release_file(variant: &str, backend: &str) -> String {
    let os = std::env::consts::OS;
    let arch = std::env::consts::ARCH;

    match os {
        "windows" => format!("{LLAMA_SERVER_BIN}-{os}-{arch}-{backend}.exe"),
        _ => format!("{LLAMA_SERVER_BIN}-{os}-{arch}-{variant}-{backend}"),
    }
}

pub fn media_engine_release_file(os: &str) -> String {
    format!("comfyui-{COMFY_VERSION}-{os}.tar.zst")
}
