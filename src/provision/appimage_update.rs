use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Output;
use std::time::Duration;

use thiserror::Error;

pub const CHECK_INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);

const TOOL_DIR: &str = "usr/lib/living-voices/appimageupdatetool";
const TOOL_ENTRY: &str = "AppRun";

#[derive(Error, Debug)]
pub enum UpdateError {
    #[error("this build cannot update itself; updates come from the AppImage")]
    Unsupported,
    #[error("could not run the AppImage updater: {0}")]
    Spawn(String),
    #[error("the AppImage updater failed: {0}")]
    Failed(String),
}

pub fn supported() -> bool {
    image_path().is_some() && tool_path().is_some()
}

pub async fn check() -> Result<bool, UpdateError> {
    let (tool, image) = resolve()?;
    check_at(&tool, &image).await
}

pub async fn apply() -> Result<(), UpdateError> {
    let (tool, image) = resolve()?;
    apply_at(&tool, &image).await
}

pub fn restart() -> ! {
    if let Some(image) = image_path()
        && let Err(err) = std::process::Command::new(&image).spawn()
    {
        log::error!("could not restart {}: {err}", image.display());
    }

    std::process::exit(0);
}

async fn check_at(tool: &Path, image: &Path) -> Result<bool, UpdateError> {
    let output = run(tool, &[OsStr::new("-j"), image.as_os_str()]).await?;

    match output.status.code() {
        Some(0) => Ok(false),
        Some(1) => Ok(true),
        _ => Err(UpdateError::Failed(detail(&output))),
    }
}

async fn apply_at(tool: &Path, image: &Path) -> Result<(), UpdateError> {
    let output = run(tool, &[OsStr::new("-O"), image.as_os_str()]).await?;

    if output.status.success() {
        Ok(())
    } else {
        Err(UpdateError::Failed(detail(&output)))
    }
}

async fn run(tool: &Path, args: &[&OsStr]) -> Result<Output, UpdateError> {
    let root = tool.parent().unwrap_or_else(|| Path::new("/"));

    // The extracted updater's AppRun reads APPDIR to find its own checkrt hook.
    tokio::process::Command::new(tool)
        .args(args)
        .env("APPDIR", root)
        .output()
        .await
        .map_err(|err| UpdateError::Spawn(format!("{}: {err}", tool.display())))
}

fn resolve() -> Result<(PathBuf, PathBuf), UpdateError> {
    match (tool_path(), image_path()) {
        (Some(tool), Some(image)) => Ok((tool, image)),
        _ => Err(UpdateError::Unsupported),
    }
}

fn image_path() -> Option<PathBuf> {
    std::env::var_os("APPIMAGE").map(PathBuf::from)
}

fn tool_path() -> Option<PathBuf> {
    let appdir = std::env::var_os("APPDIR")
        .map(PathBuf::from)
        .or_else(appdir_from_exe)?;
    let tool = appdir.join(TOOL_DIR).join(TOOL_ENTRY);

    tool.is_file().then_some(tool)
}

fn appdir_from_exe() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let appdir = exe.parent()?.parent()?.parent()?.to_path_buf();

    appdir.join("usr/bin").is_dir().then_some(appdir)
}

fn detail(output: &Output) -> String {
    let stderr = String::from_utf8_lossy(&output.stderr);
    let stderr = stderr.trim();
    let status = match output.status.code() {
        Some(code) => format!("exit code {code}"),
        None => "terminated by a signal".to_string(),
    };

    if stderr.is_empty() {
        status
    } else {
        format!("{status}: {stderr}")
    }
}

#[cfg(all(test, unix))]
mod test {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    fn scratch(name: &str) -> PathBuf {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let stamp = NEXT.fetch_add(1, Ordering::Relaxed);

        std::env::temp_dir().join(format!(
            "lv-appimage-update-{name}-{}-{stamp}",
            std::process::id()
        ))
    }

    fn fake_tool(path: &Path, exit_code: i32, argv: &Path) {
        use std::os::unix::fs::PermissionsExt;

        let script = format!(
            "#!/bin/sh\nprintf '%s\\n' \"$@\" > '{}'\nexit {exit_code}\n",
            argv.display()
        );
        std::fs::write(path, script).expect("write");
        let mut permissions = std::fs::metadata(path).expect("meta").permissions();
        permissions.set_mode(0o755);
        std::fs::set_permissions(path, permissions).expect("chmod");
    }

    fn recorded(path: &Path) -> Vec<String> {
        std::fs::read_to_string(path)
            .expect("argv")
            .lines()
            .map(str::to_string)
            .collect()
    }

    #[tokio::test]
    async fn check_reads_availability_from_the_exit_code() {
        // given a tool whose exit code reports no update, an update, or a failure
        let base = scratch("check");
        std::fs::create_dir_all(&base).expect("dirs");
        let tool = base.join("tool");
        let image = base.join("LivingVoices.AppImage");
        let argv = base.join("argv.txt");

        for (exit_code, expected) in [(0, Ok(false)), (1, Ok(true))] {
            fake_tool(&tool, exit_code, &argv);

            // when
            let result = check_at(&tool, &image).await.expect("check");

            // then
            assert_eq!(result, expected);
            assert_eq!(
                recorded(&argv),
                vec!["-j".to_string(), image.to_string_lossy().into_owned()]
            );
        }

        fake_tool(&tool, 2, &argv);
        assert!(check_at(&tool, &image).await.is_err());

        std::fs::remove_dir_all(&base).ok();
    }

    #[tokio::test]
    async fn apply_overwrites_the_running_image_and_reports_failures() {
        // given a tool that records its arguments
        let base = scratch("apply");
        std::fs::create_dir_all(&base).expect("dirs");
        let tool = base.join("tool");
        let image = base.join("LivingVoices.AppImage");
        let argv = base.join("argv.txt");
        fake_tool(&tool, 0, &argv);

        // when
        apply_at(&tool, &image).await.expect("apply");

        // then the update overwrites the image in place
        assert_eq!(
            recorded(&argv),
            vec!["-O".to_string(), image.to_string_lossy().into_owned()]
        );

        // when the updater fails
        fake_tool(&tool, 3, &argv);

        // then the error names the exit code
        let err = apply_at(&tool, &image).await.expect_err("should fail");
        assert!(err.to_string().contains("exit code 3"), "{err}");

        std::fs::remove_dir_all(&base).ok();
    }
}
