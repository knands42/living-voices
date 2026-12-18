use serde::{Deserialize, Serialize};
use std::fmt::Display;
use uuid::Uuid;

use crate::backend::domain::lora::{Lora, LoraKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum CharacterStatus {
    #[default]
    Present,
    Away,
    Unavailable,
}

impl CharacterStatus {
    pub const ALL: [CharacterStatus; 3] = [
        CharacterStatus::Present,
        CharacterStatus::Away,
        CharacterStatus::Unavailable,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            CharacterStatus::Away => "away",
            CharacterStatus::Present => "present",
            CharacterStatus::Unavailable => "unavailable",
        }
    }

    pub fn from_str(value: &str) -> Self {
        match value {
            "away" => CharacterStatus::Away,
            "present" => CharacterStatus::Present,
            "unavailable" => CharacterStatus::Unavailable,
            _ => CharacterStatus::Present,
        }
    }
}

impl From<String> for CharacterStatus {
    fn from(value: String) -> Self {
        match value.as_str() {
            "away" => CharacterStatus::Away,
            "present" => CharacterStatus::Present,
            "unavailable" => CharacterStatus::Unavailable,
            _ => CharacterStatus::Present,
        }
    }
}

impl Display for CharacterStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// How much of the character an image should show. None of the image prompt slots
/// know about framing: it is applied when the finished prompt is assembled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageFraming {
    Portrait,
    FullBody,
    FullBodyPose,
}

#[derive(Clone, Debug)]
pub struct Character {
    pub id: Uuid,
    pub adventure_id: Uuid,
    pub name: String,
    pub gender: String,
    pub headline: String,
    pub status: CharacterStatus,
    pub backstory: String,
    pub is_player: bool,
    pub lore: String,
    pub loras: Vec<Lora>,       // TODO: Why an array for a single character?
    pub traits: Vec<String>,    // Speaks only in tidal registers, ...
    pub tags: Vec<String>,      // Protagonist, Brave ...
    pub relations: Vec<String>, // Son of Dragoon
    pub message_example: Option<String>,

    /// The authored identity, prompt-shaped: face, hair, build and marks, without
    /// clothing or pose. Everything else is derived from it.
    pub appearance: Option<String>,
    /// Identity as the story has left it. `None` means nothing has changed it.
    pub appearance_current_body: Option<String>,
    /// What the character wears right now, kept apart from identity so it can change.
    pub appearance_current_outfit: String,
    /// The pose for this beat's pose shot. Lives in session_character, not character.
    pub appearance_current_pose: Option<String>,
}

impl Character {
    pub const PLACEHOLDER_NAME: &'static str = "new character";
    pub const PLACEHOLDER_GENDER: &'static str = "male";

    pub fn new(
        id: Uuid,
        name: String,
        gender: String,
        adventure_id: Uuid,
        headline: impl Into<String>,
        backstory: impl Into<String>,
        status: CharacterStatus,
        is_player: bool,
    ) -> Self {
        Self {
            id,
            adventure_id,
            name,
            gender,
            headline: headline.into(),
            backstory: backstory.into(),
            lore: String::new(),
            loras: Vec::new(),
            appearance: None,
            appearance_current_body: None,
            appearance_current_outfit: String::new(),
            appearance_current_pose: None,
            status,
            is_player,
            traits: vec![],
            tags: vec![],
            relations: vec![],
            message_example: None,
        }
    }

    /// The character a fresh page edits. It is persisted immediately so every field
    /// can be saved on its own, but it carries nothing yet — the name is a
    /// placeholder the player is expected to replace.
    pub fn draft(adventure_id: Uuid) -> Self {
        Self::new(
            Uuid::new_v4(),
            Self::PLACEHOLDER_NAME.to_string(),
            Self::PLACEHOLDER_GENDER.to_string(),
            adventure_id,
            "",
            "",
            CharacterStatus::Present,
            false,
        )
    }

    /// True while the character is still the placeholder its page opened with.
    pub fn is_placeholder(&self) -> bool {
        self.name == Self::PLACEHOLDER_NAME
    }

    pub fn with_appearance(mut self, appearance: impl Into<String>) -> Self {
        self.appearance = Some(appearance.into());
        self
    }

    pub fn with_appearance_current_body(
        mut self,
        appearance_current_body: impl Into<String>,
    ) -> Self {
        self.appearance_current_body = Some(appearance_current_body.into());
        self
    }

    pub fn with_appearance_current_outfit(
        mut self,
        appearance_current_outfit: impl Into<String>,
    ) -> Self {
        self.appearance_current_outfit = appearance_current_outfit.into();
        self
    }

    pub fn with_appearance_current_pose(
        mut self,
        appearance_current_pose: impl Into<String>,
    ) -> Self {
        self.appearance_current_pose = Some(appearance_current_pose.into());
        self
    }

    pub fn add_tag(&mut self, tag: String) {
        self.tags.push(tag);
    }

    pub fn add_trait(&mut self, trait_: String) {
        self.traits.push(trait_);
    }

    pub fn remove_tag(&mut self, tag: String) {
        self.tags.retain(|t| t != &tag);
    }

    pub fn add_relation(&mut self, relation: String) {
        self.relations.push(relation);
    }

    pub fn with_message_example(mut self, message_example: impl Into<String>) -> Self {
        self.message_example = Some(message_example.into());
        self
    }

    /// The identity an original shot is drawn from.
    pub fn identity(&self) -> Option<&str> {
        self.appearance.as_deref()
    }

    pub fn has_image_loras(&self) -> bool {
        self.loras.iter().any(|lora| lora.kind == LoraKind::Image)
    }

    pub fn current_body_or_default(&self) -> Option<&str> {
        self.appearance_current_body.as_deref().or(self.identity())
    }

    pub fn render(&self) -> String {
        let mut lines = vec![format!("### {}", self.name)];
        if !self.headline.trim().is_empty() {
            lines.push(format!(
                "*Headline*: {}.",
                self.headline.trim_end_matches(".")
            ));
        }
        if !self.backstory.trim().is_empty() {
            lines.push(format!(
                "*Backstory*: {}.",
                self.backstory.trim_end_matches(".")
            ));
        }
        if !self.lore.trim().is_empty() {
            lines.push(format!("*Lore*: {}.", self.lore.trim_end_matches(".")));
        }
        if let Some(section) = render_list("*Traits*", &self.traits) {
            lines.push(section);
        }
        if let Some(section) = render_list("*Relations*", &self.relations) {
            lines.push(section);
        }
        if let Some(look) = self.current_body_or_default() {
            lines.push(format!("*Appearance*: {}.", look.trim_end_matches(".")));
        }

        lines.join("\n")
    }

    pub fn message_example(&self) -> Option<&str> {
        let example = self.message_example.as_deref()?.trim();

        if example.is_empty() {
            return None;
        }

        Some(example)
    }
}

fn render_list(label: &str, items: &[String]) -> Option<String> {
    let kept: Vec<&str> = items
        .iter()
        .map(|item| item.trim())
        .filter(|item| !item.is_empty())
        .collect();

    if kept.is_empty() {
        return None;
    }

    Some(format!(
        "{label}: {}.",
        kept.join(", ").trim_end_matches(".")
    ))
}
