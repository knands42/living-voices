use std::fs;

use living_voices::config::runtime_paths::repo_root;

use crate::chain::{Base, Link, Step, StepFuture};
use crate::release::appimage::scripts::{APP_DIR, PAYLOAD_DIR, app_run, desktop_entry, make_executable};
use crate::release::{copy_dir_all, copy_file, dist_dir, stage};

const ICON: &str = "assets/living-voices.png";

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
        Box::pin(async move { Self::assemble() })
    }
}

impl AssembleAppDirStep {
    fn assemble() -> Result<(), String> {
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

        println!("appdir: {}", appdir.display());
        Ok(())
    }
}
