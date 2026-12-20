use std::path::Path;

use crate::provision::manifest::UpdateError;

pub const DEFAULT_APP_BASE_URL: &str =
    "https://github.com/knands42/living-voices/releases/latest/download";
pub const DEFAULT_ENGINES_BASE_URL: &str =
    "https://github.com/knands42/living-voices/releases/download/engines-latest";

pub async fn fetch(url: impl AsRef<str>, target: &Path) -> Result<(), UpdateError> {
    let staging = target.with_extension("new");
    crate::provision::fetch::to_file(url.as_ref(), &staging, |_, _, _| {})
        .await
        .map_err(UpdateError::Fetch)?;

    if target.exists() {
        std::fs::remove_file(target).map_err(|err| UpdateError::Override(err.to_string()))?;
    }
    std::fs::rename(&staging, target).map_err(|err| UpdateError::Override(err.to_string()))
}

#[cfg(unix)]
pub fn make_executable(path: &Path) -> Result<(), UpdateError> {
    use std::os::unix::fs::PermissionsExt;

    let mut permissions = std::fs::metadata(path)
        .map_err(|err| UpdateError::Override(err.to_string()))?
        .permissions();
    permissions.set_mode(0o755);
    std::fs::set_permissions(path, permissions)
        .map_err(|err| UpdateError::Override(err.to_string()))
}

#[cfg(not(unix))]
pub fn make_executable(_path: &Path) -> Result<(), UpdateError> {
    Ok(())
}
