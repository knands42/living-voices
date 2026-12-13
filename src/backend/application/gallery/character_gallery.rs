use crate::backend::application::gallery::helper::{ordered_shots, slug, trailing_number};
use crate::backend::application::gallery::{ADVENTURES_DIR, CHARACTERS_DIR};
use crate::backend::domain::character::{Character, ImageFraming};
use std::ffi::OsStr;
use std::path::PathBuf;

/// Where the character images live and how they are named.
#[derive(Clone, Debug)]
pub struct CharacterGallery {
    root: PathBuf,
}

impl CharacterGallery {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// The prefix of the shot about to be generated ->
    /// "adventures/<adventure_name>/characters/<char_name>/<char_name>_<shot_type>_<number>"
    pub fn prefix(
        &self,
        adventure_title: &str,
        character: &Character,
        framing: ImageFraming,
    ) -> String {
        let next = self
            .numbered_shots(adventure_title, character, framing)
            .map(|(number, _)| number)
            .max()
            .map_or(0, |last| last + 1);

        let directory = self.relative_dir(adventure_title, character);
        let name = slug(&character.name);
        let shot = shot(framing);

        format!("{}/{name}_{shot}_{next}", directory.display())
    }

    pub fn latest(
        &self,
        adventure_title: &str,
        character: &Character,
        framing: ImageFraming,
    ) -> Option<PathBuf> {
        self.numbered_shots(adventure_title, character, framing)
            .max_by_key(|(number, path)| (*number, path.file_name().map(OsStr::to_owned)))
            .map(|(_, path)| path)
    }

    /// List of all ordered shots so far from a character, non-including the portrait
    pub fn gallery(&self, adventure_title: &str, character: &Character) -> Vec<PathBuf> {
        let mut shots = self.all_full_body_images(adventure_title, character);
        shots.extend(self.all_pose_images(adventure_title, character));

        shots
    }

    pub fn all_portrait_images(
        &self,
        adventure_title: &str,
        character: &Character,
    ) -> Vec<PathBuf> {
        self.ordered_shots(adventure_title, character, ImageFraming::Portrait)
    }

    pub fn all_full_body_images(
        &self,
        adventure_title: &str,
        character: &Character,
    ) -> Vec<PathBuf> {
        self.ordered_shots(adventure_title, character, ImageFraming::FullBody)
    }

    pub fn all_pose_images(&self, adventure_title: &str, character: &Character) -> Vec<PathBuf> {
        self.ordered_shots(adventure_title, character, ImageFraming::FullBodyPose)
    }

    /// Every shot of the character ordered, portraits first.
    pub fn expose_all_gallery(&self, adventure_title: &str, character: &Character) -> Vec<PathBuf> {
        let mut all_images = self.all_portrait_images(adventure_title, character);
        all_images.extend(self.all_full_body_images(adventure_title, character));
        all_images.extend(self.all_pose_images(adventure_title, character));

        all_images
    }

    fn ordered_shots(
        &self,
        adventure_title: &str,
        character: &Character,
        framing: ImageFraming,
    ) -> Vec<PathBuf> {
        ordered_shots(self.numbered_shots(adventure_title, character, framing))
    }

    /// Every shot of one framing already on disk, paired with the number `prefix` gave it.
    fn numbered_shots(
        &self,
        adventure_title: &str,
        character: &Character,
        framing: ImageFraming,
    ) -> impl Iterator<Item = (u32, PathBuf)> {
        let directory = self.shot_dir(adventure_title, character);
        let head = format!("{}_{}_", slug(&character.name), shot(framing));

        std::fs::read_dir(directory)
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "png"))
            .filter_map(move |path| {
                let number = trailing_number(path.file_stem()?, &head)?;
                Some((number, path))
            })
    }

    pub fn character_directory(&self, adventure_title: &str, character_name: &str) -> PathBuf {
        self.root.join(
            PathBuf::from(ADVENTURES_DIR)
                .join(slug(adventure_title))
                .join(CHARACTERS_DIR)
                .join(slug(character_name)),
        )
    }

    fn shot_dir(&self, adventure_title: &str, character: &Character) -> PathBuf {
        self.root
            .join(self.relative_dir(adventure_title, character))
    }

    fn relative_dir(&self, adventure_title: &str, character: &Character) -> PathBuf {
        PathBuf::from(ADVENTURES_DIR)
            .join(slug(adventure_title))
            .join(CHARACTERS_DIR)
            .join(slug(&character.name))
    }
}

fn shot(framing: ImageFraming) -> &'static str {
    match framing {
        ImageFraming::Portrait => "portrait",
        ImageFraming::FullBody => "full_body",
        ImageFraming::FullBodyPose => "pose",
    }
}
