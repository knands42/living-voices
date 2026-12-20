use crate::build_paths;
use std::fs;
use std::path::Path;
use std::process::Command;

use living_voices::config::runtime_paths::repo_root;
use living_voices::provision::comfy::layout::{
    COMFY_LOCK_FILE, comfy_dir, comfy_lock, comfy_python, comfy_venv_python,
};

use crate::chain::{Base, Link, Step, StepFuture};
use crate::cmd;

const TORCH_INDEX: &str = "https://download.pytorch.org/whl/cu130";
const PIP_VERSION: &str = "26.3";

pub struct CreateVenvStep {
    base: Base,
}

impl CreateVenvStep {
    pub fn new(next: Option<Link>) -> Self {
        Self {
            base: Base::new(next),
        }
    }
}

impl Step for CreateVenvStep {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn name(&self) -> &'static str {
        "venv"
    }

    fn exec(&mut self) -> StepFuture<'_> {
        Box::pin(async move { Self::create_venv() })
    }
}

impl CreateVenvStep {
    fn create_venv() -> Result<(), String> {
        let source_lock = repo_root().join(COMFY_LOCK_FILE);

        let venv = comfy_dir(&build_paths()).join("venv");
        if !comfy_venv_python(&build_paths()).is_file() {
            cmd::run(
                Command::new(comfy_python(&build_paths()))
                    .arg("-m")
                    .arg("venv")
                    .arg(&venv),
                "python -m venv",
            )?;
        }

        let runtime_lock = comfy_lock(&build_paths());
        fs::copy(&source_lock, &runtime_lock).map_err(|err| {
            format!(
                "could not copy {} into {}: {err}",
                source_lock.display(),
                runtime_lock.display()
            )
        })?;

        let python = comfy_venv_python(&build_paths());
        let wanted = crate::env_or("COMFY_PIP_VERSION", PIP_VERSION);

        if installed_pip(&python)? != wanted {
            cmd::run(
                Command::new(&python)
                    .args(["-m", "pip", "install", "--upgrade"])
                    .arg(format!("pip=={wanted}")),
                "pip upgrade",
            )?;
        }

        println!("installing the locked deps (a first run downloads several GB)");
        cmd::run(
            Command::new(&python)
                .args(["-m", "pip", "install", "--require-hashes", "--requirement"])
                .arg(&runtime_lock)
                .arg("--extra-index-url")
                .arg(crate::env_or("COMFY_TORCH_INDEX", TORCH_INDEX)),
            "pip install",
        )
    }
}

fn installed_pip(python: &Path) -> Result<String, String> {
    let version = cmd::output(
        Command::new(python).args(["-m", "pip", "--version"]),
        "pip --version",
    )?;

    version
        .split_whitespace()
        .nth(1)
        .map(str::to_string)
        .ok_or_else(|| format!("could not read the pip version from {version:?}"))
}
