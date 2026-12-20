use crate::config::runtime_paths::RuntimePaths;
use std::path::PathBuf;

pub const LLAMA_VERSION: &str = "v0.9.0";
pub const LLAMA_TARBALL_URL: &str =
    "https://github.com/ggml-org/llama.cpp/archive/refs/tags/v0.9.0.tar.gz";

pub const CHAT_MODEL_FILE: &str = "Llama-3.1-8B-Stheno-v3.4-Q5_K_M.gguf";
pub const CHAT_MODEL_URL: &str = "https://huggingface.co/bartowski/Llama-3.1-8B-Stheno-v3.4-GGUF/resolve/main/Llama-3.1-8B-Stheno-v3.4-Q5_K_M.gguf";
pub const CHAT_MODEL_ALIAS: &str = "Llama-3.1-8B-Stheno-v3.4-Q5_K_M.gguf";

/// Ships as the cast weights: enabling the narrator role then costs no second model.
pub const NARRATOR_MODEL_FILE: &str = "Llama-3.1-8B-Stheno-v3.4-Q5_K_M.gguf";
pub const NARRATOR_MODEL_URL: &str = "https://huggingface.co/bartowski/Llama-3.1-8B-Stheno-v3.4-GGUF/resolve/main/Llama-3.1-8B-Stheno-v3.4-Q5_K_M.gguf";
pub const NARRATOR_MODEL_ALIAS: &str = "Llama-3.1-8B-Stheno-v3.4-Q5_K_M.gguf";

/// The solo companion voice. Same weights as the cast and narrator: one llama-3.1
/// base for every role, so any Llama-3.1-8B adapter fits the 1:1 adventure too.
pub const PERSONA_MODEL_FILE: &str = "Llama-3.1-8B-Stheno-v3.4-Q5_K_M.gguf";
pub const PERSONA_MODEL_URL: &str = "https://huggingface.co/bartowski/Llama-3.1-8B-Stheno-v3.4-GGUF/resolve/main/Llama-3.1-8B-Stheno-v3.4-Q5_K_M.gguf";
pub const PERSONA_MODEL_ALIAS: &str = "Llama-3.1-8B-Stheno-v3.4-Q5_K_M.gguf";

/// The background summarizer
pub const MEMORY_MODEL_FILE: &str = "qwen2.5-7b-memory-distiller.Q4_K_M.gguf";
pub const MEMORY_MODEL_URL: &str = "https://huggingface.co/sennaLLMLearner/qwen2.5-7b-memory-distiller/resolve/main/qwen2.5-7b-memory-distiller.Q4_K_M.gguf";
pub const MEMORY_MODEL_ALIAS: &str = "qwen2.5-7b-memory-distiller.Q4_K_M.gguf";

/// The engine binary, shipped next to `models/`.
pub const LLAMA_SERVER_BIN: &str = "llama-server";

pub fn text_engine_id() -> String {
    format!("llama-{LLAMA_VERSION}")
}

/// Voice adapters live as assets of the `voice-adapters` release. Every one is
/// trained for the llama-3.1-8b base the chat engine serves, so they come down
/// with the models and a fresh install can pick a voice in the builder.
pub const VOICE_ADAPTERS_URL: &str =
    "https://github.com/knands42/living-voices/releases/download/voice-adapters";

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

pub fn adapter_url(file: &str) -> String {
    format!("{VOICE_ADAPTERS_URL}/{file}")
}

/// Whether the narrator role loads anything the cast engine does not already hold.
pub fn narrator_has_own_weights() -> bool {
    NARRATOR_MODEL_FILE != CHAT_MODEL_FILE
}

pub fn llama_dir(paths: &RuntimePaths) -> PathBuf {
    paths.text_engine_dir()
}

pub fn llama_models_dir(paths: &RuntimePaths) -> PathBuf {
    paths.llama_models_dir()
}

pub fn llama_server_install_path(paths: &RuntimePaths) -> PathBuf {
    #[cfg(windows)]
    let name = format!("{LLAMA_SERVER_BIN}.exe");
    #[cfg(not(windows))]
    let name = LLAMA_SERVER_BIN.to_string();

    llama_dir(paths).join(name)
}

pub fn llama_server_binary(paths: &RuntimePaths) -> PathBuf {
    let installed = llama_server_install_path(paths);
    if installed.is_file() {
        return installed;
    }

    #[cfg(windows)]
    return paths.bundled(&format!("llama/{LLAMA_SERVER_BIN}.exe"));

    #[cfg(not(windows))]
    paths.bundled(&format!("llama/{LLAMA_SERVER_BIN}"))
}
