use std::path::PathBuf;
use living_voices::provision::fetch;
use crate::llama_workflow::{Base, Link, Step, StepFuture};
use crate::llama_workflow::helper::provision_dir;
use crate::progress::Progress;

const LLAMA_URL: &str = "https://github.com/ggml-org/llama.cpp/archive/refs/tags/v0.9.0.tar.gz";

struct FetchStep {
    base: Base
}

impl FetchStep {
    pub fn new(next: Option<Link>) -> Self {
        Self { base: Base::new(next) }
    }
}

impl Step for FetchStep {
    fn base(&self) -> &Base { &self.base }
    fn base_mut(&mut self) -> &mut Base { &mut self.base }
    fn name(&self) -> &'static str { "fetch" }

    fn exec(&mut self) -> StepFuture<'_> {
        Box::pin(async move { FetchStep::fetch().await })
    }
}

impl FetchStep {
    async fn fetch() -> Result<(), String> {
        let tarball = tarball();
        if tarball.is_file() {
            println!("archive: {} (cached)", tarball.display());
            return Ok(());
        }

        println!("downloading {}", crate::env_or("LLAMA_URL", LLAMA_URL));
        let mut progress = Progress::default();
        fetch::to_file(
            &crate::env_or("LLAMA_URL", LLAMA_URL),
            &tarball,
            |file, written, total| progress.report(&file, written, total),
        )
            .await?;
        progress.finish();

        println!("archive: {}", tarball.display());
        Ok(())
    }
}

fn tarball() -> PathBuf {
    provision_dir()
        .join("archive")
        .join("llama_archive")
        .join("llama.tar.gz")
}
