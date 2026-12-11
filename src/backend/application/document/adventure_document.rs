use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use crate::backend::domain::character::CharacterStatus;
use crate::backend::domain::lora::Lora;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AdventureDocument {
    pub schema_version: u32,
    pub adventure: DocumentAdventure,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DocumentAdventure {
    pub key: String,                 // slug(title)
    pub title: String,
    pub headline: String,
    pub tone: String,
    #[serde(default)] pub tags: Vec<String>,
    pub license: Option<String>,
    pub author: Option<String>,      // attribution for a community catalog
    pub authored_at: DateTime<Utc>,  // provenance, not created_at
    pub lore: String,
    pub narrator: DocumentNarrator,
    #[serde(default)] pub cast: Vec<DocumentCharacter>,
    #[serde(default)] pub acts: Vec<DocumentAct>,
    #[serde(default)] pub facts: Vec<DocumentFact>,
    pub state: DocumentState,
    pub initial_messages: Vec<DocumentMessage>,
    #[serde(default)] pub art: Vec<ArtRef>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DocumentCharacter {
    pub key: String,
    pub name: String,
    pub genre: String,
    pub headline: String,
    pub backstory: String,
    pub lore: String,
    pub status: CharacterStatus,
    pub is_player: bool,
    #[serde(default)] pub traits: Vec<String>,
    #[serde(default)] pub tags: Vec<String>,
    #[serde(default)] pub relations: Vec<String>,
    pub message_example: Option<String>,
    pub appearance: Option<String>,
    pub outfit: String,              // appearance_current_outfit, authored
    #[serde(default)] pub adapters: Vec<Lora>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DocumentNarrator {}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DocumentAct {
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DocumentFact {}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DocumentState {}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DocumentMessage {}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ArtRef {                  // the join key into manifest.files
    pub character: Option<String>,   // None = adventure-level (cover, location)
    pub shot: Option<String>,        // "full_body" | "pose" | "portrait"
    pub number: u32,                 // ordering, from trailing_number
    pub file: String,                // "art/characters/wren/wren_full_body_0.png"
}