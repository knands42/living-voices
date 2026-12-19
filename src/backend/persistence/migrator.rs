use sqlx::{SqlitePool, migrate::Migrator};

use crate::backend::persistence::error::PersistenceError;

static MIGRATIONS: Migrator = sqlx::migrate!("./migrations");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SchemaState {
    pub applied: i64,
    pub target: i64,
    pub pending: usize,
}

impl SchemaState {
    pub fn needs_migration(&self) -> bool {
        self.pending > 0
    }

    pub fn is_fresh(&self) -> bool {
        self.applied == 0
    }

    pub fn changes_existing_database(&self) -> bool {
        !self.is_fresh() && self.needs_migration()
    }
}

pub async fn inspect_schema(pool: &SqlitePool) -> Result<SchemaState, PersistenceError> {
    let migrations_table: Option<String> = sqlx::query_scalar(
        "SELECT name FROM sqlite_master WHERE type = 'table' AND name = '_sqlx_migrations'",
    )
    .fetch_optional(pool)
    .await?;

    let applied_versions: Vec<i64> = match migrations_table {
        Some(_) => {
            sqlx::query_scalar("SELECT version FROM _sqlx_migrations ORDER BY version")
                .fetch_all(pool)
                .await?
        }
        None => Vec::new(),
    };

    let applied = applied_versions.iter().copied().max().unwrap_or(0);
    let target = schema_version();
    let pending = MIGRATIONS
        .migrations
        .iter()
        .filter(|migration| !applied_versions.contains(&migration.version))
        .count();

    Ok(SchemaState {
        applied,
        target,
        pending,
    })
}

pub async fn apply_schema(pool: &SqlitePool) -> Result<(), PersistenceError> {
    MIGRATIONS.run(pool).await?;
    Ok(())
}

pub async fn run_migrations(pool: &SqlitePool) -> Result<(), PersistenceError> {
    apply_schema(pool).await
}

pub fn schema_version() -> i64 {
    MIGRATIONS
        .migrations
        .iter()
        .map(|migration| migration.version)
        .max()
        .unwrap_or(0)
}
