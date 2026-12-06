pub mod assemble;
pub mod installer;
pub mod publish;
mod scripts;

use std::path::PathBuf;

use crate::chain::{Factory, chain, run_chain};
use crate::release::prepare::PrepareStep;
use crate::release::{dist_dir, version};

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
        "LivingVoices-{}-windows-x86_64{}",
        version(),
        crate::release::variant_suffix()
    )
}

pub(super) fn tree_dir() -> PathBuf {
    dist_dir().join(release_name())
}

pub(super) fn setup_path() -> PathBuf {
    dist_dir().join(format!("{}-setup.exe", release_name()))
}
