use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use sqlx::SqlitePool;
use uuid::Uuid;

use crate::backend::PersistenceError;
use crate::backend::application::document::adventure_document::{
    Document, DocumentCharacter, DocumentSpeaker,
};
use crate::backend::application::document::schema_exporter::{CHARACTERS_DIR};
use crate::backend::application::document::schema_sign::{
    self, DOCUMENT_FILE, SIGNATURE_FILE, SchemaSignError, Signature,
};
use crate::backend::application::gallery::adventure_gallery::{AdventureGallery, PRESENTATION_DIR};
use crate::backend::application::gallery::character_gallery::CharacterGallery;
use crate::backend::domain::adventure::{Adventure, AdventureStatus, Provenance};
use crate::backend::domain::character::{Character, CharacterStatus};
use crate::backend::domain::lore::Lore;
use crate::backend::domain::memory::{Act, ActStatus, State};
use crate::backend::domain::message::Message;
use crate::backend::domain::narrator::Narrator;
use crate::backend::persistence::act_persistence::upsert_act;
use crate::backend::persistence::adventure_persistence::{insert_adventure, update_adventure};
use crate::backend::persistence::characters_persistence::insert_character;
use crate::backend::persistence::fact_persistence::upsert_facts;
use crate::backend::persistence::lore_persistence::insert_lore;
use crate::backend::persistence::message_persistence::insert_messages;
use crate::backend::persistence::narrator_persistence::insert_default_narrator;
use crate::backend::persistence::state_persistence::upsert_state;
use crate::config::{ImageModel, TextModel};

#[derive(thiserror::Error, Debug)]
pub enum SchemaImporterError {
    #[error("could not read {path}: {source}")]
    Read {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("could not stage {path}: {source}")]
    Stage {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("{path} is not part of a package: {reason}")]
    Layout { path: String, reason: String },
    #[error("the document is not valid: {0}")]
    Document(#[from] serde_json::Error),
    #[error(transparent)]
    Signature(#[from] SchemaSignError),
    #[error("{path} does not match the hash adventure.json recorded for it")]
    Tampered { path: String },
    #[error(transparent)]
    Database(#[from] PersistenceError),
}

pub struct SchemaImporter {
    pub character_gallery: CharacterGallery,
    pub adventure_gallery: AdventureGallery,
}

impl SchemaImporter {
    /// Reads a package, checks its seal and every asset, then writes it back as a new adventure.
    pub async fn import_adventure(
        &self,
        pool: &SqlitePool,
        zip_package: &Path,
    ) -> Result<Uuid, SchemaImporterError> {
        // TODO: Unzip first
        let package: &Path = zip_package;
        let document = read_package(package)?;
        self.stage_assets(package, &document)?;

        persist(pool, &document).await
    }

    fn stage_assets(
        &self,
        package: &Path,
        document: &Document,
    ) -> Result<(), SchemaImporterError> {
        for file in &document.files {
            let from = package.join(&file.path);
            for to in self.targets(document, &file.path)? {
                if let Some(parent) = to.parent() {
                    fs::create_dir_all(parent).map_err(|source| SchemaImporterError::Stage {
                        path: parent.to_path_buf(),
                        source,
                    })?;
                }

                fs::copy(&from, &to).map_err(|source| SchemaImporterError::Stage {
                    path: from.clone(),
                    source,
                })?;
            }
        }

        Ok(())
    }

    /// A character's shots and adapters are also an adapter the chat spawn may load,
    /// so one packaged file can have to land in two places.
    fn targets(
        &self,
        document: &Document,
        path: &str,
    ) -> Result<Vec<PathBuf>, SchemaImporterError> {
        let layout = |reason: &str| SchemaImporterError::Layout {
            path: path.to_string(),
            reason: reason.to_string(),
        };

        let (adventure_key, rest) = path
            .split_once('/')
            .ok_or_else(|| layout("every asset sits under the adventure folder"))?;

        if adventure_key != document.adventure.key {
            return Err(layout(&format!(
                "the adventure folder is {adventure_key}, the document says {}",
                document.adventure.key
            )));
        }

        let (folder, rest) = rest
            .split_once('/')
            .ok_or_else(|| layout("every asset sits in characters/ or presentation/"))?;

        match folder {
            CHARACTERS_DIR => {
                let (key, rest) = rest
                    .split_once('/')
                    .ok_or_else(|| layout("a character file sits in no character folder"))?;
                let gallery = self.character_gallery.character_directory(&document.adventure.title, key);

                let mut targets = vec![];
                if has_extension(rest, "png") {
                    targets.push(gallery.join(rest));
                }
                let (lora_folder, lora_type) = rest
                    .split_once('/')
                    .ok_or_else(|| layout("a lora folder has no content"))?;
                let (lora_type, lora_file) = lora_type
                    .split_once('/')
                    .ok_or_else(|| layout("a lora file has no content"))?;
                if has_extension(lora_file, "safetensor") {
                    if lora_type == "image" {
                        let target_image_lora = ImageModel::loras_dir();
                        targets.push(target_image_lora.join(lora_file));
                    } else {
                        let target_image_lora = TextModel::loras_dir();
                        targets.push(target_image_lora.join(lora_file));
                    }
                }

                Ok(targets)
            }
            // `presentation` is what the gallery reads on disk; a hand-made package may
            // carry either name for the showcase banner.
            PRESENTATION_DIR => Ok(vec![
                self
                    .adventure_gallery
                    .adventure_presentation_dir(&document.adventure.title)
                    .join(rest),
            ]),
            _ => Err(layout("only characters/ and lore/ are staged")),
        }
    }
}

/// Everything the package promises without touching the database: the seal holds,
/// and every file the manifest lists is still the file it hashed.
fn read_package(package: &Path) -> Result<Document, SchemaImporterError> {
    let encoded = read(package.join(DOCUMENT_FILE))?;
    let signature: Signature = serde_json::from_slice(&read(package.join(SIGNATURE_FILE))?)?;
    signature.verify(&encoded)?;

    let document: Document = serde_json::from_slice(&encoded)?;
    for file in &document.files {
        let (sha256, bytes) =
            schema_sign::hash_file(&package.join(&file.path)).map_err(|source| {
                SchemaImporterError::Read {
                    path: package.join(&file.path),
                    source,
                }
            })?;

        if sha256 != file.sha256 || bytes != file.bytes {
            return Err(SchemaImporterError::Tampered {
                path: file.path.clone(),
            });
        }
    }

    Ok(document)
}


async fn persist(pool: &SqlitePool, document: &Document) -> Result<Uuid, SchemaImporterError> {
    let packaged = &document.adventure;
    let adventure_id = Uuid::new_v4();
    let adventure = Adventure::new(
        adventure_id,
        packaged.title.clone(),
        packaged.headline.clone(),
        Narrator::new(
            Uuid::new_v4(),
            adventure_id,
            packaged.narrator.name.clone(),
            packaged.narrator.instructions.clone(),
        ),
        packaged.tone.clone(),
        Lore::new(Uuid::new_v4(), packaged.lore.clone()),
        AdventureStatus::Draft,
        packaged.authored_at,
        chrono::Utc::now(),
    )
    .with_provenance(Provenance {
        author: packaged.provenance.author.clone(),
        license: packaged.provenance.license.clone(),
    });

    let mut tx = pool.begin().await.map_err(PersistenceError::from)?;

    insert_adventure(
        &mut *tx,
        adventure_id,
        &packaged.title,
        &packaged.headline,
        &packaged.tone,
        packaged.tags.clone(),
    )
    .await?;

    insert_default_narrator(&mut *tx, adventure.narrator.id, adventure_id).await?;
    insert_lore(&mut *tx, adventure_id, &adventure.lore).await?;

    let mut ids_by_key: HashMap<&str, Uuid> = HashMap::with_capacity(packaged.cast.len());
    for cast in &packaged.cast {
        let character = cast_of(adventure_id, cast);
        insert_character(&mut *tx, adventure_id, &character).await?;
        ids_by_key.insert(cast.key.as_str(), character.id);
    }

    // The document records no live act, so the last one is the one the story was in.
    let last = packaged.acts.iter().map(|act| act.ordinal).max();
    for packaged_act in &packaged.acts {
        let mut act = Act::new(
            adventure_id,
            packaged_act.ordinal,
            packaged_act.goal.clone(),
        );
        act.trigger = packaged_act.trigger.clone();
        if Some(packaged_act.ordinal) == last {
            act.status = ActStatus::Active;
        }

        upsert_act(&mut *tx, &act).await?;
    }

    let mut state = State::new(Uuid::new_v4(), adventure_id);
    state.day = packaged.state.day.clone();
    state.place = packaged.state.place.clone();
    state.place_description = packaged.state.place_description.clone();
    state.characters_present = packaged.state.characters_present.clone();
    state.open_threads = packaged.state.open_threads.clone();
    state.character_conditions = packaged.state.conditions.clone();
    upsert_state(&mut *tx, &state).await?;

    upsert_facts(&mut *tx, adventure_id, &packaged.facts).await?;

    let messages: Vec<Message> = packaged
        .initial_messages
        .iter()
        .map(|message| {
            let character_id = match &message.speaker {
                DocumentSpeaker::Narrator => None,
                DocumentSpeaker::Character { key } => ids_by_key.get(key.as_str()).copied(),
            };
            let narrator_id = match message.speaker {
                DocumentSpeaker::Narrator => Some(adventure.narrator.id),
                DocumentSpeaker::Character { .. } => None,
            };

            Message::new(
                adventure_id,
                character_id,
                narrator_id,
                message.text.clone(),
                message.ooc,
            )
        })
        .collect();
    insert_messages(&mut *tx, &messages).await?;

    // Provenance, the narrator text and the lore text are not part of the inserts above.
    update_adventure(&mut *tx, &adventure).await?;

    tx.commit().await.map_err(PersistenceError::from)?;

    log::info!(
        "adventure imported: {} '{}' with {} files",
        adventure_id,
        packaged.title,
        document.files.len()
    );

    Ok(adventure_id)
}

fn cast_of(adventure_id: Uuid, cast: &DocumentCharacter) -> Character {
    let mut character = Character::new(
        Uuid::new_v4(),
        cast.name.clone(),
        cast.genre.clone(),
        adventure_id,
        cast.headline.clone(),
        cast.backstory.clone(),
        cast.status,
        cast.is_player,
    );

    character.lore = cast.lore.clone();
    character.loras = cast.adapters.clone();
    character.traits = cast.traits.clone();
    character.tags = cast.tags.clone();
    character.relations = cast.relations.clone();
    character.message_example = cast.message_example.clone();
    character.appearance = cast.appearance.clone();
    character.appearance_current_outfit = cast.outfit.clone();

    character
}

fn read(path: PathBuf) -> Result<Vec<u8>, SchemaImporterError> {
    fs::read(&path).map_err(|source| SchemaImporterError::Read { path, source })
}

fn has_extension(name: &str, extension: &str) -> bool {
    name.rsplit_once('.')
        .is_some_and(|(_, found)| found.eq_ignore_ascii_case(extension))
}
