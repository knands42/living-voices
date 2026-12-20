pub mod update_manager;

mod backup;
mod check;
mod download;
mod fetch_update;
mod install;
mod restart;

pub use restart::{pending_restart_exists, restart_app};
pub use update_manager::{
    CHECK_INTERVAL, Change, DEFAULT_MANIFEST_URL, UPDATE_URL_ENV, UpdateAvailable,
    UpdateCoordinator, UpdateError, UpdateOutcome,
};
