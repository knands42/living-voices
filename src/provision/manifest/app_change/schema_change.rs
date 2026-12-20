use std::fs;

use crate::config::runtime_paths::RuntimePaths;
use crate::provision::manifest::{BuildInfo, UpdateError};

pub fn exec_change(paths: &RuntimePaths, to_schema: i64) -> Result<(), UpdateError> {
    let source = paths.db_path();
    if !source.is_file() {
        return Ok(());
    }

    let backup = paths.backup_path(BuildInfo::current().schema_version, to_schema);
    if let Some(parent) = backup.parent() {
        fs::create_dir_all(parent).map_err(|err| UpdateError::Backup(err.to_string()))?;
    }
    fs::copy(&source, &backup)
        .map(|_| ())
        .map_err(|err| UpdateError::Backup(err.to_string()))
}
