use crate::chain::{Base, Link, Step, StepFuture};
use crate::release::windows::{setup_path, tree_dir};
use crate::release::{checksum_path, clean_staging, file_name, remove_dir_all, sha256, write_file};

/// Last step: record the checksum, then drop both directories the build used as
/// scaffolding (`dist/` should only ever hold shippable files).
pub struct PublishStep {
    base: Base,
}

impl PublishStep {
    pub fn new(next: Option<Link>) -> Self {
        Self {
            base: Base::new(next),
        }
    }
}

impl Step for PublishStep {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn name(&self) -> &'static str {
        "publish"
    }

    fn exec(&mut self) -> StepFuture<'_> {
        Box::pin(async move { Self::publish() })
    }
}

impl PublishStep {
    fn publish() -> Result<(), String> {
        let setup = setup_path();
        let digest = sha256(&setup)?;
        let name = file_name(&setup)?;

        println!("installer: {}", setup.display());
        write_file(&checksum_path(&setup), &format!("{digest}  {name}\n"))?;

        remove_dir_all(&tree_dir())?;
        clean_staging()
    }
}
