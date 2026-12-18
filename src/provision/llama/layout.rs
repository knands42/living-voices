use crate::config::base_dir;
use crate::provision::bundled;
use std::path::PathBuf;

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

/// Whether the narrator role loads anything the cast engine does not already hold.
pub fn narrator_has_own_weights() -> bool {
    NARRATOR_MODEL_FILE != CHAT_MODEL_FILE
}

pub fn llama_dir() -> PathBuf {
    base_dir().join("llama")
}

pub fn llama_models_dir() -> PathBuf {
    llama_dir().join("models")
}

pub fn llama_server_binary() -> PathBuf {
    #[cfg(windows)]
    return bundled(&format!("llama/{LLAMA_SERVER_BIN}.exe"));

    #[cfg(not(windows))]
    bundled(&format!("llama/{LLAMA_SERVER_BIN}"))
}
