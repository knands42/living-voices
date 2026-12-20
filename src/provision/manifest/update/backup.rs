use std::fs;

use super::update_manager::{UpdateCoordinator, UpdateError};
use crate::provision::manifest::BuildInfo;

impl UpdateCoordinator {
    pub(super) async fn backup_database(&self, to_schema: i64) -> Result<(), UpdateError> {
        let source = self.paths.db_path();
        if !source.is_file() {
            return Ok(());
        }

        let backup = self
            .paths
            .backup_path(BuildInfo::current().schema_version, to_schema);
        if let Some(parent) = backup.parent() {
            fs::create_dir_all(parent).map_err(|err| UpdateError::Backup(err.to_string()))?;
        }
        if backup.exists() {
            fs::remove_file(&backup).map_err(|err| UpdateError::Backup(err.to_string()))?;
        }

        let pool = crate::backend::open_pool(source.to_string_lossy().as_ref())
            .await
            .map_err(|err| UpdateError::Backup(err.to_string()))?;
        let target = backup.to_string_lossy().replace('\'', "\'\'");
        sqlx::query(sqlx::AssertSqlSafe(format!("VACUUM INTO '{target}'")))
            .execute(&pool)
            .await
            .map_err(|err| UpdateError::Backup(err.to_string()))?;
        pool.close().await;
        Ok(())
    }
}
