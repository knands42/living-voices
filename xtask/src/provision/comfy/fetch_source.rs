use crate::build_paths;
use std::fs;
use std::process::Command;

use living_voices::provision::comfy::layout::{
    COMFY_COMMIT, COMFY_REPO, COMFY_VERSION, comfy_dir, comfy_main,
};

use crate::chain::{Base, Link, Step, StepFuture};
use crate::cmd;

pub struct FetchSourceStep {
    base: Base,
}

impl FetchSourceStep {
    pub fn new(next: Option<Link>) -> Self {
        Self {
            base: Base::new(next),
        }
    }
}

impl Step for FetchSourceStep {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn name(&self) -> &'static str {
        "source"
    }

    fn exec(&mut self) -> StepFuture<'_> {
        Box::pin(async move { Self::fetch_source() })
    }
}

impl FetchSourceStep {
    fn fetch_source() -> Result<(), String> {
        let dir = comfy_dir(&build_paths());
        let repo = crate::env_or("COMFY_REPO", COMFY_REPO);
        let commit = crate::env_or("COMFY_COMMIT", COMFY_COMMIT);

        if !comfy_main(&build_paths()).is_file() {
            cmd::run(
                Command::new("git")
                    .args(["clone", "--filter=blob:none", "--no-checkout"])
                    .arg(&repo)
                    .arg(&dir),
                "git clone",
            )?;
        }

        if dir.join(".git").is_dir() {
            cmd::run(
                Command::new("git")
                    .arg("-C")
                    .arg(&dir)
                    .args(["fetch", "--depth", "1", "origin"])
                    .arg(&commit),
                "git fetch",
            )?;

            cmd::run(
                Command::new("git").arg("-C").arg(&dir).args([
                    "checkout",
                    "--detach",
                    "--quiet",
                    "FETCH_HEAD",
                ]),
                "git checkout",
            )?;

            let head = cmd::output(
                Command::new("git")
                    .arg("-C")
                    .arg(&dir)
                    .args(["rev-parse", "HEAD"]),
                "git rev-parse",
            )?;

            if head.trim() != commit {
                return Err(format!(
                    "{} is checked out at {}, not {commit}",
                    dir.display(),
                    head.trim()
                ));
            }
        } else {
            let stamp = dir.join(".comfy-source");
            let body = fs::read_to_string(&stamp)
                .map_err(|err| format!("could not read {}: {err}", stamp.display()))?;

            if !body.contains(&commit) {
                return Err(format!(
                    "{} is not {commit} -> `just provision-clean && cargo xtask comfy install`",
                    dir.display()
                ));
            }
        }

        println!("source: {} @ {COMFY_VERSION} ({commit})", dir.display());
        Ok(())
    }
}
