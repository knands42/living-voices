use crate::app::App;
use crate::backend::PersistenceError;
use crate::backend::application::port::image_port::ImageError;
use crate::backend::{apply_schema, inspect_schema, open_pool};
use crate::config::runtime_paths::RuntimePaths;
use crate::config::{Config, ConfigHandle};
use crate::provision::Gpu;
use crate::provision::manifest::BuildInfo;

const APP_NAME: &str = "Living Voices";

#[derive(thiserror::Error, Debug)]
pub enum StartupError {
    #[error("failed to initialize config: {0}")]
    Config(#[source] std::io::Error),
    #[error("failed to open database pool: {0}")]
    Pool(#[source] PersistenceError),
    #[error("database migration failed: {0}")]
    Migration(#[source] PersistenceError),
    #[error(
        "the database at {db} was created by an older build (migration {version} changed); \
         delete that file and start {app} again"
    )]
    StaleDatabase {
        db: String,
        version: i64,
        app: &'static str,
    },
    #[cfg(debug_assertions)]
    #[error("could not seed demo world: {0}")]
    Seed(#[source] PersistenceError),
    #[error("failed to initialize the app context: {0}")]
    Compose(#[source] ImageError),
}

/// Everything both front-ends need before they can draw: the store, the app and
/// the graphics probe.
pub struct Booted {
    pub app: App,
    pub config: ConfigHandle,
    pub gpu: Gpu,
}

pub fn init_logging(paths: &RuntimePaths) {
    crate::config::init_logging(paths);
    log_panics::init();
}

pub fn setup_requested() -> bool {
    std::env::args().skip(1).any(|arg| arg == "--setup")
}

pub async fn boot(paths: RuntimePaths) -> Result<Booted, StartupError> {
    if crate::provision::manifest::update::pending_restart_exists() {
        crate::provision::manifest::update::restart_app(&paths);
    }
    BuildInfo::current().log();
    let config = Config::from_paths(paths).map_err(StartupError::Config)?;
    log::info!("Config loaded from {}", config.config_file.display());

    let gpu = Gpu::detect();
    log::info!("graphics: {} {}", gpu.card_label(), gpu.vram_label());

    let pool = prepare_database(&config).await?;
    let handle = ConfigHandle::new(config.clone());
    let app = App::new(pool, handle.clone()).map_err(StartupError::Compose)?;

    #[cfg(debug_assertions)]
    seed(&config).await?;

    Ok(Booted {
        app,
        config: handle,
        gpu,
    })
}

async fn prepare_database(config: &Config) -> Result<sqlx::SqlitePool, StartupError> {
    let pool = open_pool(config.db_path.to_string_lossy().as_ref())
        .await
        .map_err(StartupError::Pool)?;

    let schema = inspect_schema(&pool)
        .await
        .map_err(StartupError::Migration)?;
    log::debug!(
        "database schema: applied {}, target {}, pending {}",
        schema.applied,
        schema.target,
        schema.pending
    );
    if schema.changes_existing_database() {
        let backup = config
            .runtime_paths
            .backup_path(schema.applied, schema.target);
        log::info!(
            "upgrading database schema {} -> {}; update backup would be {}",
            schema.applied,
            schema.target,
            backup.display()
        );
    }

    apply_schema(&pool).await.map_err(|err| match err {
        PersistenceError::Migration(sqlx::migrate::MigrateError::VersionMismatch(version)) => {
            StartupError::StaleDatabase {
                db: config.db_path.display().to_string(),
                version,
                app: APP_NAME,
            }
        }
        other => StartupError::Migration(other),
    })?;

    Ok(pool)
}

#[cfg(debug_assertions)]
async fn seed(config: &Config) -> Result<(), StartupError> {
    use crate::backend::{run_seeds, seed_titles};

    log::info!("Seeding demo world: {}", seed_titles().join(", "));

    let adventures = run_seeds(config.db_path.to_string_lossy().as_ref())
        .await
        .map_err(StartupError::Seed)?;
    log::info!("Seeded {} adventures", adventures.len());

    Ok(())
}
