use sqlx::{SqlitePool, migrate::Migrator};

use crate::backend::persistence::error::PersistenceError;

static MIGRATIONS: Migrator = sqlx::migrate!("./migrations");

pub async fn run_migrations(pool: &SqlitePool) -> Result<(), PersistenceError> {
    MIGRATIONS.run(pool).await?;
    Ok(())
}

pub fn schema_version() -> i64 {
    MIGRATIONS
        .migrations
        .iter()
        .map(|migration| migration.version)
        .max()
        .unwrap_or(0)
}
