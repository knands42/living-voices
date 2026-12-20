use std::sync::Arc;

use thiserror::Error;
use tokio::sync::Mutex;

use crate::backend::domain::lora::Lora;
use crate::config::{ConfigHandle, TextRole};
use crate::provision::{ComfyEvent, RunningEngines, start_engines, start_provisioning};

#[derive(Error, Debug)]
pub enum EnginesError {
    #[error("could not start the engines: {0}")]
    Start(String),
    #[error("could not install the engines: {0}")]
    Install(String),
    #[error("could not save the setup answer: {0}")]
    Setup(String),
}

/// One step of downloading what the engines need before they can spawn.
#[derive(Debug, Clone, PartialEq)]
pub enum InstallEvent {
    TextModel {
        file: String,
        written: u64,
        total: Option<u64>,
    },
    MediaDependencies,
    MediaModel {
        file: String,
        written: u64,
        total: Option<u64>,
    },
}

// Cloning shares the processes: the last clone to drop is what stops the servers.
#[derive(Clone, Debug)]
pub struct EnginesHandle {
    running: Option<Arc<Mutex<Option<Engines>>>>,
}

impl EnginesHandle {
    pub fn local() -> Self {
        Self {
            running: Some(Arc::new(Mutex::new(None))),
        }
    }

    pub fn detached() -> Self {
        Self { running: None }
    }

    pub fn save_setup_choice(
        &self,
        config: &ConfigHandle,
        narrator_engine: bool,
        media_engine: bool,
    ) -> Result<(), EnginesError> {
        config
            .set_custom_config(narrator_engine, media_engine)
            .map_err(|err| EnginesError::Setup(err.to_string()))
    }

    /// Downloads the models
    pub async fn install<F>(&self, config: &ConfigHandle, on_event: F) -> Result<(), EnginesError>
    where
        F: FnMut(InstallEvent) + Send,
    {
        let settings = config.settings();
        let paths = config.runtime_paths();
        let sink = std::sync::Mutex::new(on_event);

        start_provisioning(
            &paths,
            &settings,
            |file, written, total| {
                emit(
                    &sink,
                    InstallEvent::TextModel {
                        file,
                        written,
                        total,
                    },
                )
            },
            |event| {
                let event = match event {
                    ComfyEvent::InstallingDeps => InstallEvent::MediaDependencies,
                    ComfyEvent::InstallingModel {
                        file,
                        written,
                        total,
                    } => InstallEvent::MediaModel {
                        file,
                        written,
                        total,
                    },
                };
                emit(&sink, event);
            },
        )
        .await
        .map_err(EnginesError::Install)
    }

    pub async fn stop(&self) {
        if let Some(shared) = &self.running {
            *shared.lock().await = None;
        }
    }

    pub async fn ensure(&self, config: &ConfigHandle, loras: &[Lora]) -> Result<(), EnginesError> {
        let Some(shared) = self.running.as_ref() else {
            return Ok(());
        };

        let mut guard = shared.lock().await;

        let text_role = config.text_role();
        if guard
            .as_mut()
            .is_some_and(|engines| engines.should_keep_same_server(loras, text_role))
        {
            return Ok(());
        }

        *guard = None;

        let paths = config.runtime_paths();
        let engines = start_engines(&paths, config, loras)
            .await
            .map_err(EnginesError::Start)?;

        *guard = Some(Engines {
            engines,
            loras: loras.to_vec(),
            text_role,
        });

        Ok(())
    }
}

#[derive(Debug)]
struct Engines {
    engines: RunningEngines,
    loras: Vec<Lora>,
    text_role: TextRole,
}

impl Engines {
    fn should_keep_same_server(&mut self, loras: &[Lora], text_role: TextRole) -> bool {
        self.engines.text.chat.is_running() && self.loras == loras && self.text_role == text_role
    }
}

fn emit<F>(sink: &std::sync::Mutex<F>, event: InstallEvent)
where
    F: FnMut(InstallEvent),
{
    match sink.lock() {
        Ok(mut sink) => sink(event),
        Err(poisoned) => poisoned.into_inner()(event),
    }
}
