use std::path::{Path, PathBuf};
use std::process::Command;

use crate::chain::{Base, Link, Step, StepFuture};
use crate::cmd;
use crate::release::windows::scripts::{inno_script, nsis_script};
use crate::release::windows::{setup_path, tree_dir};
use crate::release::{dist_dir, write_file};

pub struct BuildInstallerStep {
    base: Base,
}

impl BuildInstallerStep {
    pub fn new(next: Option<Link>) -> Self {
        Self {
            base: Base::new(next),
        }
    }
}

impl Step for BuildInstallerStep {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn name(&self) -> &'static str {
        "installer"
    }

    fn exec(&mut self) -> StepFuture<'_> {
        Box::pin(async move { Self::build() })
    }
}

impl BuildInstallerStep {
    fn build() -> Result<(), String> {
        let tree = tree_dir();
        let setup = setup_path();

        if let Some(iscc) = on_path(&["iscc.exe", "iscc"]) {
            let script = dist_dir().join("livingvoices.iss");
            write_file(&script, &inno_script(&tree))?;
            cmd::run(Command::new(iscc).arg(&script), "iscc")?;
        } else if let Some(makensis) = on_path(&["makensis.exe", "makensis"]) {
            let script = dist_dir().join("livingvoices.nsi");
            write_file(&script, &nsis_script(&tree))?;
            cmd::run(Command::new(makensis).arg(&script), "makensis")?;
        } else {
            return Err(
                "no installer compiler on PATH: `winget install JRSoftware.InnoSetup` or `scoop install nsis`"
                    .to_string(),
            );
        }

        if !setup.is_file() {
            return Err(format!(
                "the installer compiler wrote no {}; the script it was given is in {}",
                setup.display(),
                dist_dir().display()
            ));
        }

        Ok(())
    }
}

fn on_path(names: &[&str]) -> Option<PathBuf> {
    let paths = std::env::var_os("PATH")?;

    std::env::split_paths(&paths)
        .flat_map(|directory| names.iter().map(move |name| directory.join(name)))
        .find(|candidate| Path::new(candidate).is_file())
}
