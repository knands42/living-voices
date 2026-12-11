use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::backend::domain::character::{CharacterStatus, ImageFraming};
use crate::backend::domain::lora::Lora;
use crate::backend::domain::memory::Fact;

pub const SCHEMA_VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Document {
    pub schema_version: u32,
    pub adventure: DocumentAdventure,
    #[serde(default)]
    pub files: Vec<DocumentFile>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DocumentAdventure {
    pub key: String,
    pub title: String,
    pub headline: String,
    pub tone: String,
    pub provenance: DocumentProvenance,
    pub authored_at: DateTime<Utc>,
    #[serde(default)]
    pub tags: Vec<String>,
    pub lore: String,
    pub narrator: DocumentNarrator,
    #[serde(default)]
    pub cast: Vec<DocumentCharacter>,
    #[serde(default)]
    pub acts: Vec<DocumentAct>,
    #[serde(default)]
    pub facts: Vec<Fact>,
    pub state: DocumentState,
    #[serde(default)]
    pub initial_messages: Vec<DocumentMessage>,
    #[serde(default)]
    pub art: Vec<ArtRef>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DocumentProvenance {
    pub author: String,
    pub license: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DocumentNarrator {
    pub name: String,
    pub instructions: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DocumentCharacter {
    pub key: String,
    pub name: String,
    pub genre: String,
    pub headline: String,
    pub backstory: String,
    pub lore: String,
    pub status: DocumentCharacterStatus,
    pub is_player: bool,
    #[serde(default)]
    pub traits: Vec<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub relations: Vec<String>,
    pub message_example: Option<String>,
    pub appearance: Option<String>,
    pub outfit: String,
    #[serde(default)]
    pub adapters: Vec<Lora>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DocumentCharacterStatus {
    Present,
    Away,
    Unavailable,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DocumentAct {
    pub ordinal: u16,
    pub goal: String,
    pub trigger: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DocumentState {
    pub day: String,
    pub place: String,
    pub place_description: String,
    #[serde(default)]
    pub characters_present: Vec<String>,
    #[serde(default)]
    pub open_threads: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DocumentMessage {
    pub speaker: DocumentSpeaker,
    pub text: String,
    #[serde(default)]
    pub ooc: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum DocumentSpeaker {
    Narrator,
    Character { key: String },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArtRef {
    pub character: Option<String>,
    pub shot: Option<DocumentShot>,
    pub number: u32,
    pub file: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DocumentShot {
    Portrait,
    FullBody,
    Pose,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DocumentFile {
    pub path: String,
    pub sha256: String,
    pub bytes: u64,
    pub media_type: String,
}

impl From<&CharacterStatus> for DocumentCharacterStatus {
    fn from(status: &CharacterStatus) -> Self {
        match status {
            CharacterStatus::Present => Self::Present,
            CharacterStatus::Away => Self::Away,
            CharacterStatus::Unavailable => Self::Unavailable,
        }
    }
}

impl From<&DocumentCharacterStatus> for CharacterStatus {
    fn from(status: &DocumentCharacterStatus) -> Self {
        match status {
            DocumentCharacterStatus::Present => Self::Present,
            DocumentCharacterStatus::Away => Self::Away,
            DocumentCharacterStatus::Unavailable => Self::Unavailable,
        }
    }
}

impl From<ImageFraming> for DocumentShot {
    fn from(framing: ImageFraming) -> Self {
        match framing {
            ImageFraming::Portrait => Self::Portrait,
            ImageFraming::FullBody => Self::FullBody,
            ImageFraming::FullBodyPose => Self::Pose,
        }
    }
}

impl From<DocumentShot> for ImageFraming {
    fn from(shot: DocumentShot) -> Self {
        match shot {
            DocumentShot::Portrait => Self::Portrait,
            DocumentShot::FullBody => Self::FullBody,
            DocumentShot::Pose => Self::FullBodyPose,
        }
    }
}
