pub mod appdir;
pub mod image;
mod scripts;

use crate::chain::{Factory, chain, run_chain};
use crate::release::prepare::PrepareStep;

use self::appdir::AssembleAppDirStep;
use self::image::BuildAppImageStep;

const PREPARE: Factory = |next| Box::new(PrepareStep::new(next));
const APPDIR: Factory = |next| Box::new(AssembleAppDirStep::new(next));
const APPIMAGE: Factory = |next| Box::new(BuildAppImageStep::new(next));

pub async fn build() -> Result<(), String> {
    let mut head = chain(&[PREPARE, APPDIR, APPIMAGE]);
    run_chain(head.as_mut()).await
}
