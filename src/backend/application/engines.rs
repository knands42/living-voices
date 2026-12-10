use std::sync::Arc;

use thiserror::Error;
use tokio::sync::Mutex;

use crate::backend::domain::lora::Lora;
use crate::config::{ConfigHandle, TextRole};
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

        let mut guard = shared.lock().await;

        let text_role = config.text_role();
        if guard
            .as_mut()
            .is_some_and(|engines| engines.should_keep_same_server(loras, text_role))
        {
            return Ok(());
        }

        *guard = None;

        let engines = start_engines(config, loras)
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
