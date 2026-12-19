use super::helper::tarball_path;
use crate::chain::{Base, Link, Step, StepFuture};
use crate::progress::Progress;
use living_voices::provision::fetch;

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

        println!(
            "downloading {}",
            crate::env_or(
                "LLAMA_URL",
                living_voices::provision::llama::layout::LLAMA_TARBALL_URL
            )
        );
        let mut progress = Progress::default();
        fetch::to_file(
            &crate::env_or(
                "LLAMA_URL",
                living_voices::provision::llama::layout::LLAMA_TARBALL_URL,
            ),
            &tarball,
            |file, written, total| progress.report(&file, written, total),
        )
        .await?;
        progress.finish();

        println!("archive: {}", tarball.display());
        Ok(())
    }
}
