use std::ffi::OsStr;
use std::path::PathBuf;

use crate::backend::application::gallery::ADVENTURES_DIR;
use crate::backend::application::gallery::helper::slug;
use crate::backend::domain::adventure::Adventure;

const LORE_DIR: &str = "lore";
const LORE_FILE: &str = "main.png";
const LOCATIONS_DIR: &str = "locations";

#[derive(Clone, Debug)]
pub struct AdventureGallery {
    root: PathBuf,
}

impl AdventureGallery {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn lore_image(&self, adventure: &Adventure) -> Option<PathBuf> {
        self.lore_image_by_title(&adventure.title)
    }

    pub fn lore_image_by_title(&self, title: &str) -> Option<PathBuf> {
        let path = self.adventure_dir(title).join(LORE_DIR).join(LORE_FILE);

        path.is_file().then_some(path)
    }

    /// The path the next shot of this scene is written to:
    /// `<location_dir>/<scene>_<n>.png`, numbered and never overwritten.
    pub fn next_location_prefix(&self, adventure: &Adventure, scene: &str) -> String {
        let name = slug(scene);
        let next = self
            .numbered_shots(adventure, scene)
            .map(|(number, _)| number)
            .max()
            .map_or(0, |last| last + 1);

        format!(
            "{}/{name}_{next}",
            self.location_dir(adventure, scene).display()
        )
    }

    pub fn latest_location(&self, adventure: &Adventure, scene: &str) -> Option<PathBuf> {
        self.numbered_shots(adventure, scene)
            .max_by_key(|(number, path)| (*number, path.file_name().map(OsStr::to_owned)))
            .map(|(_, path)| path)
    }

    /// Every shot of one scene already on disk, paired with its number.
    fn numbered_shots(
        &self,
        adventure: &Adventure,
        scene: &str,
    ) -> impl Iterator<Item = (u32, PathBuf)> {
        let directory = self.location_dir(adventure, scene);
        let head = format!("{}_", slug(scene));

        std::fs::read_dir(directory)
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|extension| extension == "png"))
            .filter_map(move |path| {
                let number = crate::backend::application::gallery::helper::trailing_number(
                    path.file_stem()?,
                    &head,
                )?;
                Some((number, path))
            })
    }

    fn adventure_dir(&self, title: &str) -> PathBuf {
        self.root.join(ADVENTURES_DIR).join(slug(title))
    }

    fn location_dir(&self, adventure: &Adventure, scene: &str) -> PathBuf {
        self.adventure_dir(&adventure.title)
            .join(LOCATIONS_DIR)
            .join(slug(scene))
    }
}
