use std::sync::Arc;

use thiserror::Error;
use tokio::sync::Mutex;

use crate::backend::domain::lora::Lora;
use crate::config::ConfigHandle;
use crate::provision::{RunningEngines, start_engines};

#[derive(Error, Debug)]
pub enum EnginesError {
    #[error("could not start the engines: {0}")]
    Start(String),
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

    pub async fn ensure(&self, config: &ConfigHandle, loras: &[Lora]) -> Result<(), EnginesError> {
        let Some(shared) = self.running.as_ref() else {
            return Ok(());
        };

        // Held across the spawn on purpose: a second caller waits here instead of
        // loading a duplicate server onto the same card.
        let mut guard = shared.lock().await;

        if guard.as_mut().is_some_and(|engines| engines.serves(loras)) {
            return Ok(());
        }

        // A dead server and a new adapter set both free the card before the
        // replacement loads, and a failed start leaves the handle empty to retry.
        *guard = None;

        let engines = start_engines(config, loras)
            .await
            .map_err(EnginesError::Start)?;

        *guard = Some(Engines {
            engines,
            loras: loras.to_vec(),
        });

        Ok(())
    }
}

#[derive(Debug)]
struct Engines {
    engines: RunningEngines,
    loras: Vec<Lora>,
}

impl Engines {
    // llama-server bakes `--lora` into its argv, so the adapter set is part of the
    // identity of a running chat server, not something to reload in place.
    fn serves(&mut self, loras: &[Lora]) -> bool {
        self.engines.text.chat.is_running() && self.loras == loras
    }
}
