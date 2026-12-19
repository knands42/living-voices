use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

use crate::backend::application::gallery::ADVENTURES_DIR;
use crate::backend::application::gallery::helper::{ordered_shots, slug};
use crate::backend::domain::adventure::Adventure;

pub(crate) const PRESENTATION_DIR: &str = "presentation";
const LOCATIONS_DIR: &str = "locations";

#[derive(Clone, Debug)]
pub struct AdventureGallery {
    root: PathBuf,
}

impl AdventureGallery {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// Copies the adventure's whole gallery folder to a new title.
    pub fn copy_adventure_gallery(&self, from_title: &str, to_title: &str) -> std::io::Result<()> {
        let from = self.adventure_dir(from_title);
        if !from.is_dir() {
            return Ok(());
        }

        copy_dir(&from, &self.adventure_dir(to_title))
    }

    pub fn delete_adventure_gallery(&self, title: &str) -> std::io::Result<()> {
        let directory = self.adventure_dir(title);
        if directory.is_dir() {
            fs::remove_dir_all(directory)?;
        }
        Ok(())
    }

    /// Every presentation image of the adventure, ordered.
    pub fn all_presentation_images(&self, adventure_title: &str) -> Vec<PathBuf> {
        ordered_shots(self.numbered_shots_for_adventure_presentation(adventure_title))
    }

    pub fn adventure_presentation_dir(&self, adventure_title: &str) -> PathBuf {
        self.adventure_dir(adventure_title).join(PRESENTATION_DIR)
    }

    /// The first presentation image: the one the catalogue shows as the cover.
    pub fn presentation_image(&self, adventure_title: &str) -> Option<PathBuf> {
        self.all_presentation_images(adventure_title)
            .into_iter()
            .next()
    }

    /// Every location image of the adventure, ordered by scene and then by shot.
    pub fn all_location_images(&self, adventure: &Adventure) -> Vec<PathBuf> {
        self.scene_names(adventure)
            .into_iter()
            .flat_map(|scene| ordered_shots(self.numbered_shots_for_scene(adventure, &scene)))
            .collect()
    }

    /// The path the next shot of this scene is written to:
    /// `<location_dir>/<scene>_<n>.png`, numbered and never overwritten.
    pub fn next_location_prefix(&self, adventure: &Adventure, scene: &str) -> String {
        let name = slug(scene);
        let next = self
            .numbered_shots_for_scene(adventure, scene)
            .map(|(number, _)| number)
            .max()
            .map_or(0, |last| last + 1);

        format!(
            "{}/{name}_{next}",
            self.location_dir(adventure, scene).display()
        )
    }

    pub fn latest_location(&self, adventure: &Adventure, scene: &str) -> Option<PathBuf> {
        self.numbered_shots_for_scene(adventure, scene)
            .max_by_key(|(number, path)| (*number, path.file_name().map(OsStr::to_owned)))
            .map(|(_, path)| path)
    }

    /// Everything the adventure has on disk: presentation first, then the scenes.
    pub fn expose_all_gallery(&self, adventure: &Adventure) -> Vec<PathBuf> {
        let mut all_images = self.all_presentation_images(&adventure.title);
        all_images.extend(self.all_location_images(adventure));

        all_images
    }

    /// Every shot of one scene already on disk, paired with its number.
    fn numbered_shots_for_scene(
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

    /// Every scene that has a folder on disk, name-ordered so the export and the
    /// gallery grid agree.
    fn scene_names(&self, adventure: &Adventure) -> Vec<String> {
        let directory = self.adventure_dir(&adventure.title).join(LOCATIONS_DIR);

        let mut names: Vec<String> = std::fs::read_dir(directory)
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .filter(|entry| entry.path().is_dir())
            .filter_map(|entry| entry.file_name().into_string().ok())
            .collect();
        names.sort();

        names
    }

    fn numbered_shots_for_adventure_presentation(
        &self,
        adventure_title: &str,
    ) -> impl Iterator<Item = (u32, PathBuf)> {
        let directory = self.adventure_presentation_dir(adventure_title);
        let head = "presentation_";

        std::fs::read_dir(directory)
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|extension| extension == "png"))
            .filter_map(move |path| {
                let number = crate::backend::application::gallery::helper::trailing_number(
                    path.file_stem()?,
                    head,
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

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;

    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let source = entry.path();
        let destination = to.join(entry.file_name());

        if source.is_dir() {
            copy_dir(&source, &destination)?;
        } else {
            fs::copy(&source, &destination)?;
        }
    }

    Ok(())
}
