use std::fs::{self, File};
use std::path::{Path, PathBuf};

use crate::backend::application::document::schema_sign::hash_only;
use crate::config::ReleaseFiles;
use crate::config::runtime_paths::RuntimePaths;
use crate::provision::manifest::release_manifest::Asset;
use crate::provision::manifest::{BuildInfo, UpdateError};

pub const DEFAULT_APP_BASE_URL: &str =
    "https://github.com/knands42/living-voices/releases/latest/download";
pub const DEFAULT_ENGINES_BASE_URL: &str =
    "https://github.com/knands42/living-voices/releases/download/engines-latest";

pub fn app_target() -> Result<PathBuf, UpdateError> {
    std::env::var_os("APPIMAGE")
        .map(PathBuf::from)
        .or_else(|| std::env::current_exe().ok())
        .ok_or_else(|| UpdateError::Override("could not resolve the app executable".to_string()))
}

pub fn platform_key() -> String {
    if let Some(key) = appimage_key() {
        return key;
    }

    let file = ReleaseFiles::default().text_engine_release_file;
    let key = file.strip_prefix("llama-server-").unwrap_or(&file);
    key.strip_suffix(".exe").unwrap_or(key).to_string()
}

fn appimage_key() -> Option<String> {
    let path = PathBuf::from(std::env::var_os("APPIMAGE")?);
    let name = path.file_name()?.to_str()?;
    name.strip_prefix("LivingVoices-")?
        .strip_suffix(".AppImage")
        .map(str::to_string)
}

pub async fn download_asset(
    url: impl AsRef<str>,
    destination: &Path,
    asset: &Asset,
) -> Result<(), UpdateError> {
    crate::provision::fetch::to_file(url.as_ref(), destination, |_, _, _| {})
        .await
        .map_err(UpdateError::Fetch)?;
    verify_asset(destination, asset)
}

pub fn verify_asset(path: &Path, asset: &Asset) -> Result<(), UpdateError> {
    let file = File::open(path).map_err(|err| UpdateError::Verify(err.to_string()))?;
    let (sha256, size) = hash_only(file).map_err(|err| UpdateError::Verify(err.to_string()))?;

    if size != asset.size {
        return Err(UpdateError::Verify(format!(
            "{} is {size} bytes, expected {}",
            asset.file, asset.size
        )));
    }
    if sha256 != asset.sha256 {
        return Err(UpdateError::Verify(format!(
            "{} did not match its sha256",
            asset.file
        )));
    }

    Ok(())
}

pub fn replace_file(source: &Path, target: &Path) -> Result<(), UpdateError> {
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|err| UpdateError::Override(err.to_string()))?;
    }

    let old = target.with_extension("old");
    if old.exists() {
        let _ = fs::remove_file(&old);
    }
    if target.exists() {
        fs::rename(target, &old).map_err(|err| UpdateError::Override(err.to_string()))?;
    }

    if fs::rename(source, target).is_err() {
        if fs::copy(source, target).is_err() {
            if old.exists() {
                let _ = fs::rename(&old, target);
            }
            return Err(UpdateError::Override(format!(
                "could not replace {}",
                target.display()
            )));
        }
        let _ = fs::remove_file(source);
    }

    let _ = fs::remove_file(&old);
    Ok(())
}

#[cfg(unix)]
pub fn make_executable(path: &Path) -> Result<(), UpdateError> {
    use std::os::unix::fs::PermissionsExt;

    let mut permissions = fs::metadata(path)
        .map_err(|err| UpdateError::Override(err.to_string()))?
        .permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(path, permissions).map_err(|err| UpdateError::Override(err.to_string()))
}

#[cfg(not(unix))]
pub fn make_executable(_path: &Path) -> Result<(), UpdateError> {
    Ok(())
}

pub fn pending_app_path(target: &Path) -> PathBuf {
    let mut name = target.as_os_str().to_os_string();
    name.push(".new");
    PathBuf::from(name)
}

pub fn stage_app(source: &Path, target: &Path) -> Result<(), UpdateError> {
    let pending = pending_app_path(target);
    if pending.exists() {
        fs::remove_file(&pending).map_err(|err| UpdateError::Override(err.to_string()))?;
    }
    if fs::rename(source, &pending).is_err() {
        fs::copy(source, &pending).map_err(|err| UpdateError::Override(err.to_string()))?;
    }
    make_executable(&pending)
}

pub fn pending_app_exists() -> bool {
    app_target()
        .ok()
        .is_some_and(|target| pending_app_path(&target).is_file())
}

#[cfg_attr(not(windows), allow(unused_variables))]
pub fn restart_app(paths: &RuntimePaths) -> ! {
    let target = app_target().unwrap_or_else(|err| {
        log::error!("could not locate the app executable: {err}");
        std::process::exit(1);
    });
    let pending = pending_app_path(&target);

    if !pending.is_file() {
        spawn(&target, &[]);
        std::process::exit(0);
    }

    #[cfg(windows)]
    {
        run_update_script(paths, &target, &pending);
    }

    #[cfg(not(windows))]
    {
        if let Err(err) = replace_file(&pending, &target) {
            log::error!("could not apply the pending app update: {err}");
        }
        spawn(&target, &[]);
    }

    std::process::exit(0);
}

fn spawn(program: &Path, args: &[std::ffi::OsString]) {
    let mut command = std::process::Command::new(program);
    command.args(args);
    if let Err(err) = command.spawn() {
        log::error!("could not restart {}: {err}", program.display());
    }
}

#[cfg(windows)]
fn run_update_script(paths: &RuntimePaths, target: &Path, pending: &Path) {
    let script = paths.update_script();
    if !script.is_file() {
        log::error!("update script is missing at {}", script.display());
        return;
    }

    let spawned = std::process::Command::new("cmd")
        .arg("/C")
        .arg("call")
        .arg(&script)
        .arg(std::process::id().to_string())
        .arg(pending)
        .arg(target)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
    if let Err(err) = spawned {
        log::error!("could not start the update script: {err}");
    }
}

pub async fn backup_database(paths: &RuntimePaths, to_schema: i64) -> Result<(), UpdateError> {
    let source = paths.db_path();
    if !source.is_file() {
        return Ok(());
    }

    let backup = paths.backup_path(BuildInfo::current().schema_version, to_schema);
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

#[cfg(test)]
mod test {
    use super::*;
    use crate::config::runtime_paths::RuntimePaths;

    #[test]
    fn verify_asset_rejects_a_changed_file() {
        let root = std::env::temp_dir().join(format!("lv-verify-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).expect("dirs");
        let path = root.join("artifact.bin");
        fs::write(&path, b"release").expect("write");
        let asset = Asset {
            file: "artifact.bin".to_string(),
            sha256: "bad".to_string(),
            size: 7,
        };

        assert!(verify_asset(&path, &asset).is_err());
        fs::remove_dir_all(&root).ok();
    }
}
