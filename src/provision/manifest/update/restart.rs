use std::fs;
use std::path::{Path, PathBuf};

use super::update_manager::{UpdateCoordinator, UpdateError};
use crate::config::runtime_paths::RuntimePaths;

pub(super) fn stage_app(source: &Path) -> Result<(), UpdateError> {
    let target = app_target()?;
    let pending = pending_app_path(&target);

    if pending.exists() {
        fs::remove_file(&pending).map_err(|err| UpdateError::Override(err.to_string()))?;
    }
    if fs::rename(source, &pending).is_err() {
        fs::copy(source, &pending).map_err(|err| UpdateError::Override(err.to_string()))?;
    }
    make_executable(&pending)
}

pub fn pending_restart_exists() -> bool {
    app_target()
        .ok()
        .is_some_and(|target| pending_app_path(&target).is_file())
}

impl UpdateCoordinator {
    pub fn restart_app(&self) -> ! {
        restart_at(&self.paths)
    }
}

pub fn restart_app(paths: &RuntimePaths) -> ! {
    restart_at(paths)
}

#[cfg_attr(not(windows), allow(unused_variables))]
fn restart_at(paths: &RuntimePaths) -> ! {
    let target = app_target().unwrap_or_else(|err| {
        log::error!("could not locate the app executable: {err}");
        std::process::exit(1);
    });
    let pending = pending_app_path(&target);

    if !pending.is_file() {
        spawn(&target);
        std::process::exit(0);
    }

    #[cfg(windows)]
    run_update_script(paths, &target, &pending);

    #[cfg(not(windows))]
    {
        if let Err(err) = replace_pending(&pending, &target) {
            log::error!("could not apply the pending app update: {err}");
        }
        spawn(&target);
    }

    std::process::exit(0);
}

fn app_target() -> Result<PathBuf, UpdateError> {
    std::env::var_os("APPIMAGE")
        .map(PathBuf::from)
        .or_else(|| std::env::current_exe().ok())
        .ok_or_else(|| UpdateError::Override("could not resolve the app executable".to_string()))
}

fn pending_app_path(target: &Path) -> PathBuf {
    let mut name = target.as_os_str().to_os_string();
    name.push(".new");
    PathBuf::from(name)
}

fn spawn(program: &Path) {
    if let Err(err) = std::process::Command::new(program).spawn() {
        log::error!("could not restart {}: {err}", program.display());
    }
}

#[cfg(not(windows))]
fn replace_pending(source: &Path, target: &Path) -> Result<(), UpdateError> {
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
fn make_executable(path: &Path) -> Result<(), UpdateError> {
    use std::os::unix::fs::PermissionsExt;

    let mut permissions = fs::metadata(path)
        .map_err(|err| UpdateError::Override(err.to_string()))?
        .permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(path, permissions).map_err(|err| UpdateError::Override(err.to_string()))
}

#[cfg(not(unix))]
fn make_executable(_path: &Path) -> Result<(), UpdateError> {
    Ok(())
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
