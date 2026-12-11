pub mod assemble;
pub mod installer;
pub mod publish;
mod scripts;

use std::path::PathBuf;
use std::process::Command;
use std::sync::OnceLock;

use crate::chain::{Factory, chain, run_chain};
use crate::cmd;
use crate::release::dist_dir;
use crate::release::prepare::PrepareStep;

use self::assemble::AssembleTreeStep;
use self::installer::BuildInstallerStep;
use self::publish::PublishStep;

const PREPARE: Factory = |next| Box::new(PrepareStep::new(next));
const ASSEMBLE: Factory = |next| Box::new(AssembleTreeStep::new(next));
const INSTALLER: Factory = |next| Box::new(BuildInstallerStep::new(next));
const PUBLISH: Factory = |next| Box::new(PublishStep::new(next));

pub async fn build() -> Result<(), String> {
    let mut head = chain(&[PREPARE, ASSEMBLE, INSTALLER, PUBLISH]);
    run_chain(head.as_mut()).await
}

pub(super) fn release_name() -> String {
    format!(
        "LivingVoices-windows-x86_64{}",
        crate::release::variant_suffix()
    )
}

static VERSION: OnceLock<String> = OnceLock::new();

/// Resolved once per run: both installer scripts are written from it, so a commit
/// landing mid-build must not change the version recorded in the setup's metadata.
pub(super) fn version() -> String {
    VERSION
        .get_or_init(|| {
            cmd::output(
                Command::new("git").args(["describe", "--tags", "--always", "--dirty"]),
                "git describe",
            )
            .map(|version| version.trim().replace('/', "-"))
            .unwrap_or_else(|_| "dev".to_string())
        })
        .clone()
}

pub(super) fn tree_dir() -> PathBuf {
    dist_dir().join(release_name())
}

pub(super) fn setup_path() -> PathBuf {
    dist_dir().join(format!("{}-setup.exe", release_name()))
}
