use crate::chain::{Base, Link, Step, StepFuture};
use crate::llama_task::helper::{
    create_dir_all, provision_dir, remove_dir_all, source_dir, tarball_path,
};
use std::fs;
use std::path::{Path, PathBuf};

pub struct ExtractStep {
    base: Base,
}

impl ExtractStep {
    pub fn new(next: Option<Link>) -> Self {
        Self {
            base: Base::new(next),
        }
    }
}

impl Step for ExtractStep {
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
        Box::pin(async move { self.extract() })
    }
}

impl ExtractStep {
    fn extract(&self) -> Result<(), String> {
        let source = source_dir();
        if source.join("CMakeLists.txt").is_file() {
            println!("source: {} (cached)", source.display());
            return Ok(());
        }

        let tarball = tarball_path();
        let staging = staging_dir();
        remove_dir_all(&staging)?;
        create_dir_all(&staging)?;

        let file = fs::File::open(&tarball)
            .map_err(|err| format!("could not open {}: {err}", tarball.display()))?;
        tar::Archive::new(flate2::read::GzDecoder::new(file))
            .unpack(&staging)
            .map_err(|err| format!("could not unpack {}: {err}", tarball.display()))?;

        let root = only_child(&staging)?;
        remove_dir_all(&source)?;
        fs::rename(&root, &source).map_err(|err| {
            format!(
                "could not move {} to {}: {err}",
                root.display(),
                source.display()
            )
        })?;
        remove_dir_all(&staging)?;

        println!("source: {}", source.display());
        Ok(())
    }
}

fn only_child(dir: &Path) -> Result<PathBuf, String> {
    let mut entries = Vec::new();
    for entry in
        fs::read_dir(dir).map_err(|err| format!("could not read {}: {err}", dir.display()))?
    {
        entries.push(
            entry
                .map_err(|err| format!("could not read {}: {err}", dir.display()))?
                .path(),
        );
    }

    match entries.len() {
        1 if entries[0].is_dir() => Ok(entries.remove(0)),
        _ => Err(format!(
            "{} should hold exactly one source directory",
            dir.display()
        )),
    }
}

fn staging_dir() -> PathBuf {
    provision_dir().join("llama.archive")
}
