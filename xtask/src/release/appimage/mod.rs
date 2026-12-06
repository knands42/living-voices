pub mod appdir;
pub mod image;
pub mod pack;
mod scripts;

use crate::chain::{Factory, chain, run_chain};
use crate::release::prepare::PrepareStep;

use self::appdir::AssembleAppDirStep;
use self::image::BuildAppImageStep;
use self::pack::PackReleaseStep;

const PREPARE: Factory = |next| Box::new(PrepareStep::new(next));
const APPDIR: Factory = |next| Box::new(AssembleAppDirStep::new(next));
const APPIMAGE: Factory = |next| Box::new(BuildAppImageStep::new(next));
const PACK: Factory = |next| Box::new(PackReleaseStep::new(next));

pub async fn build() -> Result<(), String> {
    let mut head = chain(&[PREPARE, APPDIR, APPIMAGE, PACK]);
    run_chain(head.as_mut()).await
}
