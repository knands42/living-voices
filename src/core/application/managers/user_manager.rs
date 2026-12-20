use sqlx::SqlitePool;

use crate::core::PersistenceError;
use crate::core::application::adventure_manager::AdventureManagerError;
use crate::core::application::state::SharedState;
use crate::core::persistence::player_persistence::{
    get_username as load_username, set_username as save_username,
};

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
        let mut conn = self.pool.acquire().await.map_err(PersistenceError::from)?;
        Ok(load_username(&mut conn).await?)
    }

    pub async fn set_username(&self, username: &str) -> Result<String, AdventureManagerError> {
        let mut conn = self.pool.acquire().await.map_err(PersistenceError::from)?;
        save_username(&mut conn, username).await?;
        Ok(username.to_string())
    }
}
