use std::io::Error as IoError;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use crate::config::release_files::ReleaseFiles;
use super::{ImageModel, Settings, TextModel, TextRole, load_settings};
use crate::config::runtime_paths::RuntimePaths;
use crate::provision::llama::layout::narrator_has_own_weights;

#[derive(Debug, Clone)]
pub struct Config {
    pub settings: Settings,
    pub config_dir: PathBuf,
    pub config_file: PathBuf,
    pub db_path: PathBuf,
    pub runtime_paths: RuntimePaths,
    pub release_files: ReleaseFiles,
    pub text_role: TextRole,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            settings: Settings::default(),
            config_dir: PathBuf::new(),
            config_file: PathBuf::new(),
            db_path: PathBuf::new(),
            runtime_paths: RuntimePaths::default(),
            release_files: ReleaseFiles::default(),
            text_role: TextRole::default(),
        }
    }
}

impl Config {
    pub fn new() -> Result<Self, IoError> {
        Self::from_paths(RuntimePaths::resolve())
    }

    pub fn from_paths(runtime_paths: RuntimePaths) -> Result<Self, IoError> {
        let config_dir = runtime_paths.config_dir().to_path_buf();
        let config_file = runtime_paths.config_file().to_path_buf();
        let db_path = runtime_paths.db_path();

        if !config_file.exists() {
            log::info!(
                "Config setup being initialized at {}",
                config_file.display()
            );
            Settings::write_template(&config_file)?;
        }

        let mut settings = load_settings(&runtime_paths);
        if settings.models.image.output_dir.is_relative() {
            settings.models.image.output_dir = config_dir.join(&settings.models.image.output_dir);
        }
        log::info!("Config loaded from {}", config_file.display());

        Ok(Self {
            settings,
            config_dir,
            config_file,
            db_path,
            runtime_paths,
            release_files: ReleaseFiles::default(),
            text_role: TextRole::default(),
        })
    }

    pub fn needs_setup(&self) -> bool {
        !self.settings.setup.prompted_gate
    }

    pub fn set_custom_config(
        &mut self,
        narrator_engine: bool,
        image_engine: bool,
    ) -> Result<(), IoError> {
        self.settings.setup.prompted_gate = true;
        self.settings.models.narrator.enabled = narrator_engine;
        self.settings.models.image.enabled = image_engine;
        self.settings.update_file(&self.config_file)
    }

    fn text(&self) -> TextModel {
        match self.text_role {
            TextRole::Cast => self.settings.models.cast.clone(),
            TextRole::Persona => self.settings.models.persona.clone(),
        }
    }

    fn narrator_answers_for_itself(&self) -> bool {
        self.settings.models.narrator.enabled && !self.needs_setup() && narrator_has_own_weights()
    }
}

/// One config for the whole app, readable at request time.
#[derive(Clone)]
pub struct ConfigHandle(Arc<RwLock<Config>>);

impl PartialEq for ConfigHandle {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl std::fmt::Debug for ConfigHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ConfigHandle")
    }
}

impl Default for ConfigHandle {
    fn default() -> Self {
        Self::new(Config::default())
    }
}

impl ConfigHandle {
    pub fn new(config: Config) -> Self {
        Self(Arc::new(RwLock::new(config)))
    }

    pub fn load() -> Result<Self, IoError> {
        Config::new().map(Self::new)
    }

    pub fn settings(&self) -> Settings {
        self.read().settings.clone()
    }

    pub fn cast(&self) -> TextModel {
        self.read().settings.models.cast.clone()
    }

    pub fn persona(&self) -> TextModel {
        self.read().settings.models.persona.clone()
    }

    pub fn text(&self) -> TextModel {
        self.read().text()
    }

    pub fn text_role(&self) -> TextRole {
        self.read().text_role
    }

    pub fn set_text_role(&self, role: TextRole) {
        self.write().text_role = role;
    }

    pub fn narrator(&self) -> TextModel {
        let config = self.read();
        let mut narrator = config.settings.models.narrator.clone();

        if !config.narrator_answers_for_itself() {
            let text = config.text();
            narrator.base_url = text.base_url;
            narrator.model = text.model;
        }

        narrator
    }

    pub fn runs_narrator_engine(&self) -> bool {
        self.read().narrator_answers_for_itself()
    }

    pub fn memory(&self) -> TextModel {
        self.read().settings.models.memory.clone()
    }

    pub fn config_file(&self) -> PathBuf {
        self.read().config_file.clone()
    }

    pub fn config_dir(&self) -> PathBuf {
        self.read().config_dir.clone()
    }

    pub fn db_path(&self) -> PathBuf {
        self.read().db_path.clone()
    }

    pub fn runtime_paths(&self) -> RuntimePaths {
        self.read().runtime_paths.clone()
    }
    
    pub fn release_files(&self) -> ReleaseFiles {
        self.read().release_files.clone()
    }

    pub fn needs_setup(&self) -> bool {
        self.read().needs_setup()
    }

    pub fn set_custom_config(
        &self,
        narrator_engine: bool,
        image_engine: bool,
    ) -> Result<(), IoError> {
        let mut config = self.write();
        config.set_custom_config(narrator_engine, image_engine)
    }

    pub fn set_text_endpoints(&self, chat_base_url: &str, memory_base_url: &str) {
        let mut config = self.write();
        retarget_text_endpoint(&mut config.settings.models.cast, chat_base_url);
        retarget_text_endpoint(&mut config.settings.models.persona, chat_base_url);
        retarget_text_endpoint(&mut config.settings.models.memory, memory_base_url);
    }

    pub fn set_chat_endpoint(&self, chat_base_url: &str) {
        let mut config = self.write();
        retarget_text_endpoint(&mut config.settings.models.cast, chat_base_url);
        retarget_text_endpoint(&mut config.settings.models.persona, chat_base_url);
    }

    pub fn set_narrator_endpoint(&self, narrator_base_url: &str) {
        retarget_text_endpoint(
            &mut self.write().settings.models.narrator,
            narrator_base_url,
        );
    }

    pub fn set_memory_endpoint(&self, memory_base_url: &str) {
        retarget_text_endpoint(&mut self.write().settings.models.memory, memory_base_url);
    }

    pub fn set_media_endpoint(&self, media_url: &str) {
        retarget_image_endpoint(&mut self.write().settings.models.image, media_url);
    }

    fn read(&self) -> std::sync::RwLockReadGuard<'_, Config> {
        self.0.read().expect("the config lock is poisoned")
    }

    fn write(&self) -> std::sync::RwLockWriteGuard<'_, Config> {
        self.0.write().expect("the config lock is poisoned")
    }
}

fn retarget_text_endpoint(model: &mut TextModel, base_url: &str) {
    *model = model.clone().with_endpoint(base_url);
}

fn retarget_image_endpoint(model: &mut ImageModel, base_url: &str) {
    *model = model.clone().with_endpoint(base_url);
}
