use std::path::PathBuf;
use std::process::Command;

use living_voices::config::runtime_paths::repo_root;
use living_voices::provision::fetch;

use crate::chain::{Base, Link, Step, StepFuture};
use crate::cmd;
use crate::progress::Progress;
use crate::release::appimage::scripts::{APP_DIR, appimage_name, make_executable, on_path};
use crate::release::{checksum_path, clean_staging, dist_dir, remove_dir_all, sha256, write_file};

const APPIMAGETOOL_URL: &str = "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage";

pub struct BuildAppImageStep {
    base: Base,
}

impl BuildAppImageStep {
    pub fn new(next: Option<Link>) -> Self {
        Self {
            base: Base::new(next),
        }
    }
}

impl Step for BuildAppImageStep {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn name(&self) -> &'static str {
        "appimage"
    }

    fn exec(&mut self) -> StepFuture<'_> {
        Box::pin(async move { Self::build().await })
    }
}

impl BuildAppImageStep {
    async fn build() -> Result<(), String> {
        let appdir = dist_dir().join(APP_DIR);
        let name = appimage_name();
        let image = dist_dir().join(&name);
        let zsync = PathBuf::from(format!("{}.zsync", image.display()));

        if !appdir.is_dir() {
            return Err(format!(
                "missing {}; run the appdir step first",
                appdir.display()
            ));
        }

        if image.exists() {
            std::fs::remove_file(&image)
                .map_err(|err| format!("could not remove {}: {err}", image.display()))?;
        }

        let tool = Self::appimagetool().await?;
        let update_info = format!("gh-releases-zsync|knands42|living-voices|latest|{name}.zsync");
        let mut command = Command::new(&tool);
        command
            .arg(&appdir)
            .arg(&image)
            .arg("-u")
            .arg(&update_info)
            .current_dir(dist_dir())
            .env("ARCH", "x86_64")
            // A downloaded appimagetool is itself an AppImage; extraction avoids needing FUSE.
            .env("APPIMAGE_EXTRACT_AND_RUN", "1");

        cmd::run(&mut command, "appimagetool")?;

        if !zsync.is_file() {
            return Err(format!(
                "appimagetool did not write {}; install zsyncmake (the zsync package)",
                zsync.display()
            ));
        }

        let digest = sha256(&image)?;
        write_file(&checksum_path(&image), &format!("{digest}  {name}\n"))?;

        // appimagetool has read it; dist/ only ever holds shippable files.
        remove_dir_all(&appdir)?;
        clean_staging()?;

        println!("appimage: {}", image.display());

        Ok(())
    }

    async fn appimagetool() -> Result<PathBuf, String> {
        if let Some(tool) = on_path("appimagetool") {
            return Ok(tool);
        }

        let tool = repo_root().join("provision").join("appimagetool.AppImage");
        if !tool.is_file() {
            let url = crate::env_or("APPIMAGE_TOOL_URL", APPIMAGETOOL_URL);
            let mut progress = Progress::default();
            fetch::to_file(&url, &tool, |file, written, total| {
                progress.report(&file, written, total);
            })
            .await?;
            progress.finish();
            make_executable(&tool)?;
        }

        Ok(tool)
    }
}
