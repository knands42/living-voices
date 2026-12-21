use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use living_voices::config::runtime_paths::repo_root;
use living_voices::provision::fetch;

use crate::chain::{Base, Link, Step, StepFuture};
use crate::cmd;
use crate::progress::Progress;
use crate::release::appimage::scripts::{
    APP_DIR, PAYLOAD_DIR, app_run, desktop_entry, make_executable,
};
use crate::release::{copy_dir_all, copy_file, dist_dir, stage};

const ICON: &str = "assets/living-voices.png";
const UPDATE_TOOL_URL: &str = "https://github.com/AppImageCommunity/AppImageUpdate/releases/download/continuous/appimageupdatetool-x86_64.AppImage";
const UPDATE_TOOL_DIR: &str = "usr/lib/living-voices/appimageupdatetool";

pub struct AssembleAppDirStep {
    base: Base,
}

impl AssembleAppDirStep {
    pub fn new(next: Option<Link>) -> Self {
        Self {
            base: Base::new(next),
        }
    }
}

impl Step for AssembleAppDirStep {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn name(&self) -> &'static str {
        "appdir"
    }

    fn exec(&mut self) -> StepFuture<'_> {
        Box::pin(async move { Self::assemble().await })
    }
}

impl AssembleAppDirStep {
    async fn assemble() -> Result<(), String> {
        let staged = stage()?;
        let appdir = dist_dir().join(APP_DIR);
        let icon = repo_root().join(ICON);

        if !icon.is_file() {
            return Err(format!(
                "missing {}; add a 256x256 icon before building the AppImage",
                icon.display()
            ));
        }

        if appdir.exists() {
            fs::remove_dir_all(&appdir)
                .map_err(|err| format!("could not remove {}: {err}", appdir.display()))?;
        }

        for directory in [
            "usr/bin",
            "usr/share/applications",
            "usr/share/icons/hicolor/256x256/apps",
        ] {
            let path = appdir.join(directory);
            fs::create_dir_all(&path)
                .map_err(|err| format!("could not create {}: {err}", path.display()))?;
        }

        copy_file(&staged.binary, &appdir.join("usr/bin/living_voices"))?;
        copy_file(&icon, &appdir.join("living-voices.png"))?;

        let payload = appdir.join(PAYLOAD_DIR);
        copy_dir_all(&staged.engines, &payload.join("engines"))?;
        copy_dir_all(&staged.provision, &payload.join("provision"))?;
        copy_file(
            &icon,
            &appdir.join("usr/share/icons/hicolor/256x256/apps/living-voices.png"),
        )?;

        let desktop = appdir.join("living-voices.desktop");
        fs::write(&desktop, desktop_entry())
            .map_err(|err| format!("could not write {}: {err}", desktop.display()))?;
        copy_file(
            &desktop,
            &appdir.join("usr/share/applications/living-voices.desktop"),
        )?;

        let run = appdir.join("AppRun");
        fs::write(&run, app_run())
            .map_err(|err| format!("could not write {}: {err}", run.display()))?;
        make_executable(&run)?;

        Self::install_update_tool(&appdir).await?;

        println!("appdir: {}", appdir.display());
        Ok(())
    }

    async fn install_update_tool(appdir: &Path) -> Result<(), String> {
        let tool = Self::update_tool().await?;
        let extract = dist_dir().join("appimageupdatetool-extract");

        if extract.exists() {
            fs::remove_dir_all(&extract)
                .map_err(|err| format!("could not remove {}: {err}", extract.display()))?;
        }
        fs::create_dir_all(&extract)
            .map_err(|err| format!("could not create {}: {err}", extract.display()))?;

        let mut command = Command::new(&tool);
        command.arg("--appimage-extract").current_dir(&extract);
        cmd::run(&mut command, "appimageupdatetool")?;

        copy_dir_all(
            &extract.join("squashfs-root"),
            &appdir.join(UPDATE_TOOL_DIR),
        )?;
        fs::remove_dir_all(&extract).ok();

        Ok(())
    }

    async fn update_tool() -> Result<PathBuf, String> {
        let tool = repo_root()
            .join("provision")
            .join("appimageupdatetool.AppImage");
        if !tool.is_file() {
            let url = crate::env_or("APPIMAGE_UPDATETOOL_URL", UPDATE_TOOL_URL);
            let mut progress = Progress::default();
            fetch::to_file(&url, &tool, |file, written, total| {
                progress.report(&file, written, total);
            })
            .await?;
            progress.finish();
        }

        make_executable(&tool)?;
        Ok(tool)
    }
}
