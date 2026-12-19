use crate::backend::application::adventure_manager::AdventureManagerError;
use crate::backend::application::state::SharedState;
use sqlx::SqlitePool;

#[derive(Clone, Debug)]
pub struct UserManager {
    state: SharedState,
    pool: SqlitePool,
}

impl UserManager {
    pub fn new(state: SharedState, pool: SqlitePool) -> Self {
        Self { state, pool }
    }

    pub async fn get_username(&self) -> Result<String, AdventureManagerError> {
        todo!()
    }

    pub async fn set_username(&self, username: &str) -> Result<String, AdventureManagerError> {
        todo!()
    }
}
