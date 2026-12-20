use sqlx::SqlitePool;

use crate::ai::{ActClose, ChatHandler, ComfyImage, MemoryHandler, NarratorHandler};
use crate::backend::application::director::Director;
use crate::backend::application::document::schema_exporter::SchemaExporter;
use crate::backend::application::document::schema_importer::SchemaImporter;
use crate::backend::application::gallery::adventure_gallery::AdventureGallery;
use crate::backend::application::gallery::character_gallery::CharacterGallery;
use crate::backend::application::managers::message::message_manager::MessageManager;
use crate::backend::application::managers::user_manager::UserManager;
use crate::backend::application::port::chat_port::{ChatPort, NarratorPort, PromptPort};
use crate::backend::application::port::image_port::{ImageError, ImagePort};
use crate::backend::application::port::memory_port::{ActCloserPort, MemoryDistillerPort};
use crate::{
    backend::application::{
        adventure_manager::AdventureManager, character_manager::CharacterManager,
        engines::EnginesHandle, memory_manager::MemoryManager, state::SharedState,
    },
    config::ConfigHandle,
    provision::Gpu,
    ui,
};

#[derive(Clone)]
pub struct AppContext<
    C: ChatPort + Clone,
    N: NarratorPort + Clone,
    M: MemoryDistillerPort + Clone + 'static,
    A: ActCloserPort + Clone + 'static,
    P: PromptPort + Clone,
    I: ImagePort + Clone + 'static,
> {
    pub adventure_manager: AdventureManager,
    pub user_manager: UserManager,
    pub schema_exporter: SchemaExporter,
    pub schema_importer: SchemaImporter,
    pub character_manager: CharacterManager<P, I>,
    pub message_manager: MessageManager<C, N, M, A>,
    pub adventure_gallery: AdventureGallery,
    pub engines: EnginesHandle,
}

pub type DefaultContext =
    AppContext<ChatHandler, NarratorHandler, MemoryHandler, ActClose, ChatHandler, ComfyImage>;

pub struct App {
    pool: SqlitePool,
    state: SharedState,
    engines: EnginesHandle,
    ctx: DefaultContext,
}

impl App {
    pub fn new(pool: SqlitePool, config: ConfigHandle) -> Result<Self, ImageError> {
        let state = SharedState::new();
        let engines = EnginesHandle::local();
        let ctx = build_context(pool.clone(), state.clone(), config, engines.clone())?;

        Ok(Self {
            pool,
            state,
            engines,
            ctx,
        })
    }

    pub fn context_for(&self, config: ConfigHandle) -> Result<DefaultContext, ImageError> {
        build_context(
            self.pool.clone(),
            self.state.clone(),
            config,
            self.engines.clone(),
        )
    }

    pub fn engines(&self) -> &EnginesHandle {
        &self.engines
    }

    pub fn ctx(&self) -> &DefaultContext {
        &self.ctx
    }

    pub fn run(&self, config: ConfigHandle, gpu: Gpu, open_setup: bool) -> iced::Result {
        ui::run(self.ctx.clone(), config, gpu, open_setup)
    }
}

fn build_context(
    pool: SqlitePool,
    state: SharedState,
    config: ConfigHandle,
    engines: EnginesHandle,
) -> Result<DefaultContext, ImageError> {
    let settings = config.settings();
    let image_model = settings.models.image.clone();

    // the narrator shares the chat text endpoint/config.
    let distiller = MemoryHandler::new(config.clone());
    let closer = ActClose::new(config.clone());
    let narrator_handler = NarratorHandler::new(config.clone());
    let image_handler = ComfyImage::new(config.clone())?;
    let chat_handler = ChatHandler::new(config.clone());

    let director = Director::new(settings.director.clone());

    let gallery_root = image_model.output_dir;
    let character_gallery = CharacterGallery::new(gallery_root.clone());
    let adventure_gallery = AdventureGallery::new(gallery_root.clone());

    let user_manager = UserManager::new(state.clone(), pool.clone());
    let adventures = AdventureManager::new(
        state.clone(),
        pool.clone(),
        config.clone(),
        engines.clone(),
        adventure_gallery.clone(),
    );
    let paths = config.runtime_paths();
    let schema_exporter = SchemaExporter::new(
        paths.clone(),
        character_gallery.clone(),
        adventure_gallery.clone(),
        adventures.clone(),
    );
    let schema_importer = SchemaImporter::new(
        paths,
        character_gallery.clone(),
        adventure_gallery.clone(),
        adventures.clone(),
    );
    let characters = CharacterManager::new(
        state.clone(),
        pool.clone(),
        chat_handler.clone(),
        image_handler,
        character_gallery,
        config,
    );
    let memory_manager = MemoryManager::new(
        state.clone(),
        pool.clone(),
        distiller,
        closer,
        settings.memory.clone(),
    );
    let messages = MessageManager::new(
        state,
        pool,
        chat_handler,
        narrator_handler,
        director,
        memory_manager,
    );

    Ok(AppContext {
        adventure_manager: adventures,
        user_manager,
        schema_exporter,
        schema_importer,
        character_manager: characters,
        message_manager: messages,
        adventure_gallery,
        engines,
    })
}
