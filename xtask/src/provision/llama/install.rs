use super::helper::built_server;
use crate::build_paths;
use crate::chain::{Base, Link, Step, StepFuture};
use living_voices::provision::llama::layout::llama_server_install_path;
use std::fs;
use std::path::Path;

pub struct InstallStep {
    base: Base,
}

impl InstallStep {
    pub fn new(next: Option<Link>) -> Self {
        Self {
            base: Base::new(next),
        }
    }
}

impl Step for InstallStep {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }
    fn name(&self) -> &'static str {
        "build"
    }

    fn exec(&mut self) -> StepFuture<'_> {
        Box::pin(async move { self.install() })
    }
}

impl InstallStep {
    fn install(&self) -> Result<(), String> {
        let target = llama_server_install_path(&build_paths());
        if let Some(parent) = target.parent() {
            create_dir_all(parent)?;
        }

        fs::copy(built_server(), &target)
            .map_err(|err| format!("could not copy into {}: {err}", target.display()))?;

        println!("engine: {}", target.display());
        Ok(())
    }
}

fn create_dir_all(dir: &Path) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|err| format!("could not create {}: {err}", dir.display()))
}
