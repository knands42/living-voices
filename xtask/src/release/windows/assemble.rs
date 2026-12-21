use living_voices::config::runtime_paths::{UPDATE_SCRIPT_FILE, repo_root};

use crate::chain::{Base, Link, Step, StepFuture};
use crate::release::windows::tree_dir;
use crate::release::{copy_dir_all, copy_file, create_dir_all, file_name, remove_dir_all, stage};

/// The installer compilers embed files, not archives, so the payload has to exist
/// as a directory until the .exe is written.
pub struct AssembleTreeStep {
    base: Base,
}

impl AssembleTreeStep {
    pub fn new(next: Option<Link>) -> Self {
        Self {
            base: Base::new(next),
        }
    }
}

impl Step for AssembleTreeStep {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn name(&self) -> &'static str {
        "payload"
    }

    fn exec(&mut self) -> StepFuture<'_> {
        Box::pin(async move { Self::assemble() })
    }
}

impl AssembleTreeStep {
    fn assemble() -> Result<(), String> {
        let staged = stage()?;
        let dir = tree_dir();

        if dir.exists() {
            remove_dir_all(&dir)?;
        }
        create_dir_all(&dir)?;

        copy_file(&staged.binary, &dir.join(file_name(&staged.binary)?))?;
        copy_file(
            &repo_root().join("assets").join(UPDATE_SCRIPT_FILE),
            &dir.join(UPDATE_SCRIPT_FILE),
        )?;
        copy_dir_all(&staged.engines, &dir.join("engines"))?;
        copy_dir_all(&staged.provision, &dir.join("provision"))?;

        println!("payload: {}", dir.display());
        Ok(())
    }
}
