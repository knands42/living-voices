use crate::chain::{Base, Link, Step, StepFuture};
use crate::llama_task::helper::tarball_path;
use crate::progress::Progress;
use living_voices::provision::fetch;

const LLAMA_URL: &str = "https://github.com/ggml-org/llama.cpp/archive/refs/tags/v0.9.0.tar.gz";

pub struct FetchStep {
    base: Base,
}

impl FetchStep {
    pub fn new(next: Option<Link>) -> Self {
        Self {
            base: Base::new(next),
        }
    }
}

impl Step for FetchStep {
    fn base(&self) -> &Base {
        &self.base
    }
    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }
    fn name(&self) -> &'static str {
        "fetch"
    }

    fn exec(&mut self) -> StepFuture<'_> {
        Box::pin(async move { self.fetch().await })
    }
}

impl FetchStep {
    async fn fetch(&mut self) -> Result<(), String> {
        let tarball = tarball_path();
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
