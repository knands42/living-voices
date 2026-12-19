use crate::build_paths;
use living_voices::provision::comfy::layout::{
    COMFY_VERSION, comfy_custom_nodes_dir, comfy_dir, comfy_lock, comfy_main,
};

use crate::chain::{Base, Link, Step, StepFuture};

pub struct AssertInstalledStep {
    base: Base,
}

impl AssertInstalledStep {
    pub fn new(next: Option<Link>) -> Self {
        Self {
            base: Base::new(next),
        }
    }
}

impl Step for AssertInstalledStep {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn name(&self) -> &'static str {
        "assert"
    }

    fn exec(&mut self) -> StepFuture<'_> {
        Box::pin(async move { Self::assert_installed() })
    }
}

impl AssertInstalledStep {
    fn assert_installed() -> Result<(), String> {
        for file in [comfy_main(&build_paths()), comfy_lock(&build_paths())] {
            if !file.is_file() {
                return Err(format!("{} is missing after install", file.display()));
            }
        }

        let nodes = comfy_custom_nodes_dir(&build_paths());
        if !nodes.is_dir() {
            return Err(format!("{} is missing after install", nodes.display()));
        }

        println!(
            "engine: {} ({COMFY_VERSION}, locked deps, interpreter inside)",
            comfy_dir(&build_paths()).display()
        );
        Ok(())
    }
}
