use super::comfy::layout::{comfy_bundle, comfy_dir, comfy_main};
use super::llama::layout::{
    CHAT_MODEL_ALIAS, CHAT_MODEL_FILE, MEMORY_MODEL_ALIAS, MEMORY_MODEL_FILE, NARRATOR_MODEL_ALIAS,
    NARRATOR_MODEL_FILE, PERSONA_MODEL_ALIAS, PERSONA_MODEL_FILE, llama_models_dir,
};
use crate::backend::domain::lora::Lora;
use crate::config::runtime_paths::RuntimePaths;
use crate::config::{ConfigHandle, Settings, TextRole};
use crate::provision::comfy::comfy_server::ComfyServer;
use crate::provision::comfy::setup;
use crate::provision::llama::llama_server::{
    CHAT_PORT, EngineProfile, LlamaServer, MEMORY_PORT, NARRATOR_PORT,
};
use crate::provision::llama::model;
use crate::provision::util::human_bytes;
use crate::provision::{ComfyEvent, extract};

const PROGRESS_EVERY_BYTES: u64 = 64 * 1024 * 1024;

/// The text models the app talks to. The narrator gets a server of its own only
/// when it loads weights the cast engine does not already hold.
pub struct TextEngine {
    pub chat: LlamaServer,
    pub narrator: Option<LlamaServer>,
    pub memory: LlamaServer,
}

impl TextEngine {
    pub fn chat_url(&self) -> &str {
        self.chat.base_url()
    }

    pub fn narrator_url(&self) -> Option<&str> {
        self.narrator.as_ref().map(LlamaServer::base_url)
    }

    pub fn memory_url(&self) -> &str {
        self.memory.base_url()
    }
}

pub struct MediaEngine {
    pub server: ComfyServer,
}

impl MediaEngine {
    pub fn media_url(&self) -> &str {
        self.server.base_url()
    }
}

/// Start every engine `settings`, never persist the outcome on disk
pub async fn start_provisioning<T, M>(
    paths: &RuntimePaths,
    settings: &Settings,
    mut text_engine_callback: T,
    mut media_engine_callback: M,
) -> Result<(), String>
where
    T: FnMut(String, u64, Option<u64>),
    M: FnMut(ComfyEvent),
{
    if let Err(err) = paths.engine_store().ensure_initialized() {
        log::warn!("could not write engine manifest: {err}");
    }

    match provision_text_engine(paths, settings, &mut text_engine_callback).await {
        Ok(_) => {
            log::info!("chat, narrator & memory engine setup");
        }
        Err(err) => {
            log::warn!("text engine unavailable: {err}");
        }
    };

    if settings.models.image.enabled {
        match provision_media_engine(paths, &mut media_engine_callback).await {
            Ok(_) => {
                log::info!("media engine setup");
            }
            Err(err) => {
                log::warn!("media engine unavailable: {err}");
            }
        }
    }

    Ok(())
}

pub fn default_text_progress_logger() -> impl FnMut(String, u64, Option<u64>) {
    let mut last_logged = 0;

    move |file_name, written, total| {
        if written.saturating_sub(last_logged) < PROGRESS_EVERY_BYTES {
            return;
        }

        last_logged = written;
        match total {
            Some(total) => log::info!(
                "llama model {file_name}: {} / {}",
                human_bytes(written),
                human_bytes(total)
            ),
            None => log::info!("llama model {file_name}: {}", human_bytes(written)),
        }
    }
}

pub fn default_media_progress_logger() -> impl FnMut(ComfyEvent) {
    let mut last_logged = 0;

    move |event| match event {
        ComfyEvent::InstallingDeps => log::info!("comfy: installing python deps"),
        ComfyEvent::InstallingModel {
            file,
            written,
            total,
        } => {
            if written == 0 || written.saturating_sub(last_logged) >= PROGRESS_EVERY_BYTES {
                last_logged = written;
                match total {
                    Some(total) => log::info!(
                        "comfy model {file}: {} / {}",
                        human_bytes(written),
                        human_bytes(total)
                    ),
                    None => log::info!("comfy model {file}: {}", human_bytes(written)),
                }
            }
        }
    }
}

/// Download every model a role will spawn, and no more
async fn provision_text_engine<F>(
    paths: &RuntimePaths,
    settings: &Settings,
    on_progress: &mut F,
) -> Result<(), String>
where
    F: FnMut(String, u64, Option<u64>),
{
    model::ensure_cast_model(paths, &mut *on_progress).await?;
    // At most one of cast and persona runs at a time, so both ship and the role picks.
    model::ensure_persona_model(paths, &mut *on_progress).await?;
    if settings.models.narrator.enabled {
        model::ensure_narrator_model(paths, &mut *on_progress).await?;
    }
    model::ensure_memory_model(paths, &mut *on_progress).await?;
    if let Err(err) = model::ensure_adapters(paths, &mut *on_progress).await {
        log::warn!("voice adapters unavailable: {err}");
    }
    Ok(())
}

/// Provision comfyui engine
async fn provision_media_engine<M>(
    paths: &RuntimePaths,
    media_engine_callback: &mut M,
) -> Result<(), String>
where
    M: FnMut(ComfyEvent),
{
    if !comfy_main(paths).is_file() {
        let bundle = comfy_bundle(paths);
        let destination = comfy_dir(paths);
        log::info!("extracting {}", bundle.display());
        tokio::task::spawn_blocking(move || extract::tar_zst(&bundle, &destination))
            .await
            .map_err(|err| format!("extract task failed: {err}"))??;
    }

    log::info!("setting up comfy (first run downloads deps and the image model)");
    setup::run_pipeline(paths, &mut *media_engine_callback).await?;
    Ok(())
}

async fn start_text_engine(
    paths: &RuntimePaths,
    config: &ConfigHandle,
    loras: &[Lora],
) -> Result<TextEngine, String> {
    let chat = match config.text_role() {
        TextRole::Persona => start_persona_engine(paths, loras).await?,
        _ => start_chat_engine(paths, loras).await?,
    };

    let narrator = start_narrator_engine(paths, config).await?;
    let memory = start_memory_engine(paths).await?;

    Ok(TextEngine {
        chat,
        narrator,
        memory,
    })
}

/// The engine that follows the open adventure, so its adapter set can change with it.
async fn start_chat_engine(paths: &RuntimePaths, loras: &[Lora]) -> Result<LlamaServer, String> {
    let chat_model = llama_models_dir(paths).join(CHAT_MODEL_FILE);
    let mut chat = LlamaServer::spawn(
        paths,
        &chat_model,
        CHAT_MODEL_ALIAS,
        CHAT_PORT,
        &EngineProfile::chat(),
        loras,
    )?;

    chat.wait_until_ready().await?;
    log::info!("chat engine answering on {}", chat.base_url());

    Ok(chat)
}

async fn start_persona_engine(paths: &RuntimePaths, loras: &[Lora]) -> Result<LlamaServer, String> {
    let persona_model = llama_models_dir(paths).join(PERSONA_MODEL_FILE);
    let mut persona = LlamaServer::spawn(
        paths,
        &persona_model,
        PERSONA_MODEL_ALIAS,
        CHAT_PORT,
        &EngineProfile::persona(),
        loras,
    )?;

    persona.wait_until_ready().await?;
    log::info!("persona engine answering on {}", persona.base_url());

    Ok(persona)
}

async fn start_narrator_engine(
    paths: &RuntimePaths,
    config: &ConfigHandle,
) -> Result<Option<LlamaServer>, String> {
    if !config.runs_narrator_engine() {
        return Ok(None);
    }

    let narrator_model = llama_models_dir(paths).join(NARRATOR_MODEL_FILE);
    let mut narrator = LlamaServer::spawn(
        paths,
        &narrator_model,
        NARRATOR_MODEL_ALIAS,
        NARRATOR_PORT,
        &EngineProfile::narrator(),
        &[],
    )?;

    narrator.wait_until_ready().await?;
    log::info!("narrator engine answering on {}", narrator.base_url());

    Ok(Some(narrator))
}

/// The distiller is app-wide, so it is spawned once and outlives every adventure.
async fn start_memory_engine(paths: &RuntimePaths) -> Result<LlamaServer, String> {
    let memory_model = llama_models_dir(paths).join(MEMORY_MODEL_FILE);
    let mut memory = LlamaServer::spawn(
        paths,
        &memory_model,
        MEMORY_MODEL_ALIAS,
        MEMORY_PORT,
        &EngineProfile::memory(),
        &[],
    )?;

    memory.wait_until_ready().await?;
    log::info!("memory engine answering on {}", memory.base_url());

    Ok(memory)
}

async fn start_media_engine(paths: &RuntimePaths) -> Result<MediaEngine, String> {
    let mut server = ComfyServer::spawn(paths)?;
    server.wait_until_ready().await?;

    log::info!("media engine answering on {}", server.base_url());

    Ok(MediaEngine { server })
}

// Holds the server processes: `LlamaServer` and `ComfyServer` kill their child on drop,
// so whoever owns this decides how long the engines live.
pub struct RunningEngines {
    pub text: TextEngine,
    pub media: Option<MediaEngine>,
}

impl RunningEngines {
    // Both servers search for a free port, so the real endpoints only exist after spawn.
    pub fn stamp(&self, config: &ConfigHandle) {
        config.set_text_endpoints(self.text.chat_url(), self.text.memory_url());
        config.set_narrator_endpoint(self.text.narrator_url().unwrap_or(self.text.chat_url()));

        if let Some(media) = &self.media {
            config.set_media_endpoint(media.media_url());
        }
    }
}

impl std::fmt::Debug for RunningEngines {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RunningEngines")
            .field("chat", &self.text.chat_url())
            .field("narrator", &self.text.narrator_url())
            .field("memory", &self.text.memory_url())
            .field("media", &self.media.as_ref().map(MediaEngine::media_url))
            .finish()
    }
}

pub async fn start_engines(
    paths: &RuntimePaths,
    config: &ConfigHandle,
    loras: &[Lora],
) -> Result<RunningEngines, String> {
    let text = start_text_engine(paths, config, loras).await?;

    let image_enabled = config.settings().models.image.enabled && !config.needs_setup();
    let media = if image_enabled {
        start_media_engine(paths)
            .await
            .inspect_err(|err| log::warn!("media engine unavailable: {err}"))
            .ok()
    } else {
        None
    };

    let engines = RunningEngines { text, media };
    engines.stamp(config);

    Ok(engines)
}
