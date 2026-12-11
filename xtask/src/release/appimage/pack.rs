use std::fs;
use std::process::Command;

use crate::chain::{Base, Link, Step, StepFuture};
use crate::cmd;
use crate::release::appimage::scripts::{
    APP_DIR, INSTALL_SCRIPT, appimage_name, install_script, make_executable, release_name,
};
use crate::release::{
    checksum_path, clean_staging, copy_file, dist_dir, file_name, remove_dir_all, sha256, stage,
};

pub struct PackReleaseStep {
    base: Base,
}

impl PackReleaseStep {
    pub fn new(next: Option<Link>) -> Self {
        Self {
            base: Base::new(next),
        }
    }
}

impl Step for PackReleaseStep {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn name(&self) -> &'static str {
        "pack"
    }

    fn exec(&mut self) -> StepFuture<'_> {
        Box::pin(async move { Self::pack() })
    }
}

impl PackReleaseStep {
    fn pack() -> Result<(), String> {
        let staged = stage()?;
        let name = release_name();
        let release = dist_dir().join(&name);

        if release.exists() {
            fs::remove_dir_all(&release)
                .map_err(|err| format!("could not remove {}: {err}", release.display()))?;
        }

        for directory in ["llama", "provision"] {
            let path = release.join(directory);
            fs::create_dir_all(&path)
                .map_err(|err| format!("could not create {}: {err}", path.display()))?;
        }

        copy_file(
            &dist_dir().join(appimage_name()),
            &release.join(appimage_name()),
        )?;
        copy_file(
            &staged.llama,
            &release.join("llama").join(file_name(&staged.llama)?),
        )?;

        let bundle = file_name(&staged.bundle)?;
        copy_file(&staged.bundle, &release.join("provision").join(&bundle))?;
        copy_file(
            &checksum_path(&staged.bundle),
            &release.join("provision").join(format!("{bundle}.sha256")),
        )?;

        let install = release.join(INSTALL_SCRIPT);
        fs::write(&install, install_script())
            .map_err(|err| format!("could not write {}: {err}", install.display()))?;
        make_executable(&install)?;

        let archive = dist_dir().join(format!("{name}.tar.zst"));
        cmd::run(
            Command::new("tar")
                .arg("-C")
                .arg(dist_dir())
                .args(["--zstd", "-cf"])
                .arg(&archive)
                .arg(&name),
            "tar --zstd",
        )?;

        let digest = sha256(&archive)?;
        let checksum = checksum_path(&archive);
        fs::write(&checksum, format!("{digest}  {name}.tar.zst\n"))
            .map_err(|err| format!("could not write {}: {err}", checksum.display()))?;

        println!("release: {}", archive.display());
        clean_staging()?;

        // appimagetool and tar have read them; only the image and the archive ship.
        for consumed in [dist_dir().join(APP_DIR), release] {
            if consumed.exists() {
                remove_dir_all(&consumed)?;
            }
        }

        Ok(())
    }
}
