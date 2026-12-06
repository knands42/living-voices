use std::path::PathBuf;

use crate::backend::application::gallery::helper::slug;
use crate::backend::domain::adventure::Adventure;

const IMAGE_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "webp"];

#[derive(Clone, Debug)]
pub struct AdventureGallery {
    root: PathBuf,
}

impl AdventureGallery {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn lore_image(&self, adventure: &Adventure) -> Option<PathBuf> {
        let adventure_title = slug(adventure.title.as_str());
        let directory = self.root.join(slug(&adventure.title));
        let entries = std::fs::read_dir(&directory).ok()?;
        
        let lore_image_filename = format!("{adventure_title}/lore/background.png");

        None
    }
}
