use std::fmt::Display;

use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::backend::domain::{
    character::Character,
    lora::{Lora, LoraKind},
    lore::Lore,
    message::Message,
    narrator::Narrator,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum AdventureStatus {
    #[default]
    Draft,
    Private,
    Public,
}

impl AdventureStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            AdventureStatus::Draft => "draft",
            AdventureStatus::Private => "private",
            AdventureStatus::Public => "public",
        }
    }

    pub fn from_str(value: &str) -> Self {
        match value {
            "private" => AdventureStatus::Private,
            "public" => AdventureStatus::Public,
            _ => AdventureStatus::Draft,
        }
    }
}

impl Display for AdventureStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl From<String> for AdventureStatus {
    fn from(value: String) -> Self {
        AdventureStatus::from_str(value.as_str())
    }
}

#[derive(Debug, Clone, Default)]
pub struct Provenance {
    pub author: String,
    pub license: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum AdventureOrigin {
    #[default]
    Created,
    Seeded,
    Imported,
}

impl AdventureOrigin {
    pub const fn as_str(self) -> &'static str {
        match self {
            AdventureOrigin::Created => "created",
            AdventureOrigin::Seeded => "seeded",
            AdventureOrigin::Imported => "imported",
        }
    }

    pub fn from_str(value: &str) -> Self {
        match value {
            "seeded" => AdventureOrigin::Seeded,
            "imported" => AdventureOrigin::Imported,
            _ => AdventureOrigin::Created,
        }
    }

    pub fn is_local(self) -> bool {
        self == AdventureOrigin::Created
    }
}

#[derive(Debug, Clone)]
pub struct AdventureSummary {
    pub id: Uuid,
    pub title: String,
    pub headline: String,
    pub tone: String,
    pub status: AdventureStatus,
    pub provenance: Provenance,
    pub origin: AdventureOrigin,
    pub tags: Vec<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl AdventureSummary {
    pub fn new(
        id: Uuid,
        title: impl Into<String>,
        headline: impl Into<String>,
        tone: impl Into<String>,
        status: AdventureStatus,
        tags: Vec<String>,
        created_at: DateTime<Utc>,
        updated_at: DateTime<Utc>,
    ) -> Self {
        Self {
            id,
            title: title.into(),
            headline: headline.into(),
            tone: tone.into(),
            status,
            provenance: Provenance::default(),
            origin: AdventureOrigin::Created,
            tags,
            created_at,
            updated_at,
        }
    }

    pub fn with_provenance(mut self, provenance: Provenance) -> Self {
        self.provenance = provenance;
        self
    }

    pub fn with_origin(mut self, origin: AdventureOrigin) -> Self {
        self.origin = origin;
        self
    }

    pub fn newest(adventure_summaries: &[AdventureSummary]) -> Option<AdventureSummary> {
        adventure_summaries
            .iter()
            .max_by_key(|adventure| adventure.created_at)
            .cloned()
    }
}

#[derive(Debug, Clone)]
pub struct OngoingAdventure {
    pub session_id: Uuid,
    pub session_name: String,
    pub adventure: AdventureSummary,
    pub current_act: usize,
    pub total_acts: usize,
    pub last_played: DateTime<Utc>,
}

impl OngoingAdventure {
    pub fn new(
        session_id: Uuid,
        session_name: impl Into<String>,
        adventure: AdventureSummary,
        current_act: usize,
        total_acts: usize,
        last_played: DateTime<Utc>,
    ) -> Self {
        Self {
            session_id,
            session_name: session_name.into(),
            adventure,
            current_act,
            total_acts,
            last_played,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Adventure {
    pub id: Uuid,
    pub title: String,
    pub headline: String,
    pub narrator: Narrator,
    pub lore: Lore,
    pub tone: String,
    pub status: AdventureStatus,
    pub characters: Vec<Character>,
    pub provenance: Provenance,
    pub origin: AdventureOrigin,
    pub tags: Vec<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl Adventure {
    pub fn new(
        id: Uuid,
        title: impl Into<String>,
        headline: impl Into<String>,
        narrator: Narrator,
        tone: impl Into<String>,
        lore: Lore,
        status: AdventureStatus,
        created_at: DateTime<Utc>,
        updated_at: DateTime<Utc>,
    ) -> Self {
        Self {
            id,
            title: title.into(),
            headline: headline.into(),
            narrator,
            lore,
            characters: Vec::new(),
            tone: tone.into(),
            status,
            provenance: Provenance::default(),
            origin: AdventureOrigin::Created,
            tags: Vec::new(),
            created_at,
            updated_at,
        }
    }

    pub fn with_provenance(mut self, provenance: Provenance) -> Self {
        self.provenance = provenance;
        self
    }

    pub fn with_origin(mut self, origin: AdventureOrigin) -> Self {
        self.origin = origin;
        self
    }

    pub fn add_character(&mut self, character: Character) {
        self.characters.push(character);
    }

    pub fn loras(&self) -> Vec<Lora> {
        let mut loras: Vec<Lora> = Vec::new();

        for lora in self
            .characters
            .iter()
            .flat_map(|character| character.loras.iter())
            .filter(|lora| lora.kind == LoraKind::Text)
        {
            if !loras.iter().any(|known| known.name == lora.name) {
                loras.push(lora.clone());
            }
        }

        loras
    }

    pub fn add_tags(&mut self, tags: Vec<String>) {
        self.tags.extend(tags);
    }

    pub fn find_character(&self, character_id: Uuid) -> Option<&Character> {
        self.characters.iter().find(|c| c.id == character_id)
    }

    pub fn active_characters(&self, present_names: &[String]) -> Vec<&Character> {
        self.characters
            .iter()
            .filter(|c| !c.is_player)
            .filter(|c| present_names.iter().any(|name| name == &c.name))
            .collect()
    }

    pub fn solo_companion(&self) -> Option<&Character> {
        let mut companions = self
            .characters
            .iter()
            .filter(|character| !character.is_player && !character.is_placeholder());

        match (companions.next(), companions.next()) {
            (Some(companion), None) => Some(companion),
            _ => None,
        }
    }

    pub fn player_name(&self) -> Option<&str> {
        self.characters
            .iter()
            .find(|c| c.is_player)
            .map(|c| c.name.as_str())
    }

    pub fn spoken_by_player(&self, message: &Message) -> bool {
        let Some(player) = self.characters.iter().find(|c| c.is_player) else {
            return false;
        };

        message.character_id == Some(player.id)
    }

    pub fn speaker_name(&self, message: &Message) -> &str {
        if message.narrator_id.is_some() {
            return Message::NARRATOR_SPEAKER_NAME;
        }

        message
            .character_id
            .and_then(|character_id| self.find_character(character_id))
            .map_or(Message::UNKNOWN_SPEAKER_NAME, |character| {
                character.name.as_str()
            })
    }

    pub fn message_from_reply(&self, replier: &str, text: &str) -> Option<Message> {
        let character = if Adventure::is_narrator_reply(replier) {
            None
        } else {
            self.resolve_replier(replier)
        };

        let (character_id, narrator_id, speaker_name) = match character {
            Some(character) => (Some(character.id), None, character.name.as_str()),
            None => (None, Some(self.narrator.id), Message::NARRATOR_SPEAKER_NAME), // TODO: Consider not using narrator here, it might be good to have a chat bubble for an NPC outside the cast on the chat UI
        };

        let body = Adventure::strip_speaker_prefix(text, speaker_name);
        if body.trim().is_empty() {
            return None;
        }

        Some(Message::new(
            self.id,
            character_id,
            narrator_id,
            body,
            false,
        ))
    }

    /// The model sometimes echoes the speaker into the reply body as `"Name: ..."` -> Remove leftovers
    fn strip_speaker_prefix<'a>(text: &'a str, speaker_name: &str) -> &'a str {
        let trimmed = text.trim_start();
        let Some((head, rest)) = trimmed.split_once(':') else {
            return text;
        };

        if head.trim().eq_ignore_ascii_case(speaker_name.trim()) {
            rest.trim_start()
        } else {
            text
        }
    }

    fn resolve_replier(&self, replier: &str) -> Option<&Character> {
        let cleaned = Adventure::clean_replier(replier);
        if cleaned.is_empty() {
            return None;
        }
        self.characters
            .iter()
            .find(|c| c.name.eq_ignore_ascii_case(&cleaned))
    }

    fn clean_replier(replier: &str) -> String {
        let mut s = replier.trim();

        // Drop a leading header tag like `[CHARACTER]` or `[NARRATOR]`.
        if let Some(end) = s.find(']')
            && s.starts_with('[')
        {
            s = s[end + 1..].trim_start();
        }

        // Drop a trailing `| target: ...` or any trailing `|`/`:` qualifier.
        if let Some(idx) = s.find('|') {
            s = s[..idx].trim_end();
        }
        if let Some(idx) = s.find(':') {
            s = s[..idx].trim_end();
        }

        s.to_string()
    }

    fn is_narrator_reply(replier: &str) -> bool {
        let cleaned = Adventure::clean_replier(replier);
        cleaned.is_empty() || cleaned.eq_ignore_ascii_case(Message::NARRATOR_SPEAKER_NAME)
    }
}
