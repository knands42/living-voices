use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};

use sqlx::SqlitePool;
use uuid::Uuid;
use zip::ZipArchive;
use zip::read::ZipFile;

use crate::backend::PersistenceError;
use crate::backend::application::document::adventure_document::{
    Document, DocumentCharacter, DocumentSpeaker,
};
use crate::backend::application::document::schema_exporter::{
    CHARACTERS_DIR, LORAS_DIR, lora_folder,
};
use crate::backend::application::document::schema_sign::{
    DOCUMENT_FILE, SIGNATURE_FILE, SchemaSignError, Signature, hash_only,
};
use crate::backend::application::gallery::adventure_gallery::{AdventureGallery, PRESENTATION_DIR};
use crate::backend::application::gallery::character_gallery::CharacterGallery;
use crate::backend::domain::adventure::{Adventure, AdventureStatus, Provenance};
use crate::backend::domain::character::Character;
use crate::backend::domain::lora::LoraKind;
use crate::backend::domain::lore::Lore;
use crate::backend::domain::memory::{Act, ActStatus, State};
use crate::backend::domain::message::Message;
use crate::backend::domain::narrator::Narrator;
use crate::backend::persistence::act_persistence::upsert_act;
use crate::backend::persistence::adventure_persistence::{
    insert_adventure, unique_adventure_title, update_adventure,
};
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
    #[error("could not read the archive {path}: {source}")]
    Archive {
        path: PathBuf,
        #[source]
        source: zip::result::ZipError,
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

#[derive(Clone, Debug)]
pub struct SchemaImporter {
    pub character_gallery: CharacterGallery,
    pub adventure_gallery: AdventureGallery,
}

impl SchemaImporter {
    pub fn new(character_gallery: CharacterGallery, adventure_gallery: AdventureGallery) -> Self {
        Self {
            character_gallery,
            adventure_gallery,
        }
    }

    pub fn get_adventure_name(&self, package_path: &Path) -> Result<String, SchemaImporterError> {
        let document = read_package(package_path)?;
        Ok(document.adventure.title)
    }

    /// Reads a package, checks its seal and every asset, then writes it back as a new adventure.
    pub async fn import_adventure(
        &self,
        pool: &SqlitePool,
        package_path: &Path,
        title_override: Option<&str>,
    ) -> Result<Uuid, SchemaImporterError> {
        let document = read_package(package_path)?;
        let requested_title = title_override
            .map(str::trim)
            .filter(|title| !title.is_empty())
            .unwrap_or(&document.adventure.title)
            .to_string();

        let title = {
            let mut conn = pool.acquire().await.map_err(PersistenceError::from)?;
            unique_adventure_title(&mut conn, &requested_title).await?
        };

        self.stage_assets(package_path, &document, &title)?;

        persist(pool, &document, &title).await
    }

    /// The archive is read twice on purpose: every entry is verified before a byte is
    /// written into the galleries, so a tampered package never lands half-staged.
    fn stage_assets(
        &self,
        package: &Path,
        document: &Document,
        title: &str,
    ) -> Result<(), SchemaImporterError> {
        let mut archive = open(package)?;

        for file in &document.files {
            let to = self.target(document, title, &file.path)?;

            if let Some(parent) = to.parent() {
                fs::create_dir_all(parent).map_err(|source| SchemaImporterError::Stage {
                    path: parent.to_path_buf(),
                    source,
                })?;
            }

            let mut source = entry(package, &mut archive, &file.path)?;
            let mut destination =
                File::create(&to).map_err(|source| SchemaImporterError::Stage {
                    path: to.to_path_buf(),
                    source,
                })?;

            std::io::copy(&mut source, &mut destination).map_err(|source| {
                SchemaImporterError::Stage {
                    path: to.to_path_buf(),
                    source,
                }
            })?;
        }

        Ok(())
    }

    fn target(
        &self,
        document: &Document,
        title: &str,
        path: &str,
    ) -> Result<PathBuf, SchemaImporterError> {
        Ok(match packaged(document, path)? {
            Packaged::Shot { character, file } => self
                .character_gallery
                .character_directory(title, character)
                .join(file),
            Packaged::Adapter { kind, file } => loras_dir(kind).join(file),
            Packaged::Banner { file } => self
                .adventure_gallery
                .adventure_presentation_dir(title)
                .join(file),
        })
    }
}

/// The package mirrors the engine's output dir, so an entry's folder is its kind:
/// `<adventure>/characters/<character>/<shot>`,
/// `<adventure>/characters/<character>/loras/<image|text>/<adapter>`,
/// `<adventure>/presentation/<banner>`.
#[derive(Debug, PartialEq, Eq)]
enum Packaged<'a> {
    Shot { character: &'a str, file: &'a str },
    Adapter { kind: LoraKind, file: &'a str },
    Banner { file: &'a str },
}

fn packaged<'a>(document: &Document, path: &'a str) -> Result<Packaged<'a>, SchemaImporterError> {
    let layout = |reason: &str| SchemaImporterError::Layout {
        path: path.to_string(),
        reason: reason.to_string(),
    };

    let (adventure_key, rest) = path
        .split_once('/')
        .ok_or_else(|| layout("every asset sits under the adventure folder"))?;

    if adventure_key != document.adventure.key {
        return Err(layout(&format!(
            "the adventure folder is `{adventure_key}`, the document says `{}`",
            document.adventure.key
        )));
    }

    let (folder, rest) = rest
        .split_once('/')
        .ok_or_else(|| layout("every asset sits in characters/ or presentation/"))?;

    match folder {
        PRESENTATION_DIR => Ok(Packaged::Banner { file: rest }),
        CHARACTERS_DIR => character_entry(rest)
            .ok_or_else(|| layout("a character holds shots and loras/<image|text>")),
        _ => Err(layout("only characters/ and presentation/ are staged")),
    }
}

fn character_entry(rest: &str) -> Option<Packaged<'_>> {
    let (character, file) = rest.split_once('/')?;

    let Some((folder, rest)) = file.split_once('/') else {
        return Some(Packaged::Shot { character, file });
    };

    if folder != LORAS_DIR {
        return None;
    }

    let (kind, file) = rest.split_once('/')?;

    Some(Packaged::Adapter {
        kind: lora_kind(kind)?,
        file,
    })
}

fn lora_kind(folder: &str) -> Option<LoraKind> {
    [LoraKind::Image, LoraKind::Text]
        .into_iter()
        .find(|kind| lora_folder(*kind) == folder)
}

fn loras_dir(kind: LoraKind) -> PathBuf {
    match kind {
        LoraKind::Image => ImageModel::loras_dir(),
        LoraKind::Text => TextModel::loras_dir(),
    }
}

/// Everything the package promises without touching the database: the seal holds,
/// and every entry the manifest lists still hashes to what the document recorded.
fn read_package(package_path: &Path) -> Result<Document, SchemaImporterError> {
    let mut archive = open(package_path)?;

    let encoded = bytes(package_path, &mut archive, DOCUMENT_FILE)?;
    let signature: Signature =
        serde_json::from_slice(&bytes(package_path, &mut archive, SIGNATURE_FILE)?)?;
    signature.verify(&encoded)?;

    let document: Document = serde_json::from_slice(&encoded)?;
    for file in &document.files {
        let (sha256, bytes) =
            hash_only(entry(package_path, &mut archive, &file.path)?).map_err(|source| {
                SchemaImporterError::Read {
                    path: PathBuf::from(&file.path),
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

fn open(package: &Path) -> Result<ZipArchive<BufReader<File>>, SchemaImporterError> {
    let file = File::open(package).map_err(|source| SchemaImporterError::Read {
        path: package.to_path_buf(),
        source,
    })?;

    ZipArchive::new(BufReader::new(file)).map_err(|source| SchemaImporterError::Archive {
        path: package.to_path_buf(),
        source,
    })
}

fn entry<'a>(
    package_path: &Path,
    archive: &'a mut ZipArchive<BufReader<File>>,
    name: &str,
) -> Result<ZipFile<'a, BufReader<File>>, SchemaImporterError> {
    archive
        .by_name(name)
        .map_err(|source| SchemaImporterError::Archive {
            path: package_path.to_path_buf(),
            source,
        })
}

fn bytes(
    package_path: &Path,
    archive: &mut ZipArchive<BufReader<File>>,
    name: &str,
) -> Result<Vec<u8>, SchemaImporterError> {
    let mut body = Vec::new();
    entry(package_path, archive, name)?
        .read_to_end(&mut body)
        .map_err(|source| SchemaImporterError::Read {
            path: package_path.join(name),
            source,
        })?;

    Ok(body)
}

async fn persist(
    pool: &SqlitePool,
    document: &Document,
    title: &str,
) -> Result<Uuid, SchemaImporterError> {
    let packaged = &document.adventure;
    let adventure_id = Uuid::new_v4();
    let adventure = Adventure::new(
        adventure_id,
        title.to_string(),
        packaged.headline.clone(),
        Narrator::new(
            Uuid::new_v4(),
            adventure_id,
            packaged.narrator.name.clone(),
            packaged.narrator.instructions.clone(),
        ),
        packaged.tone.clone(),
        Lore::new(Uuid::new_v4(), packaged.lore.clone()),
        AdventureStatus::Private,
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
        title,
        &packaged.headline,
        &packaged.tone,
        &packaged.provenance.author,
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
    let first_act = packaged.acts.iter().map(|act| act.ordinal).min();
    for packaged_act in &packaged.acts {
        let mut act = Act::new(
            adventure_id,
            packaged_act.ordinal,
            packaged_act.goal.clone(),
        );
        act.trigger = packaged_act.trigger.clone();
        if Some(packaged_act.ordinal) == first_act {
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
        title,
        document.files.len()
    );

    Ok(adventure_id)
}

fn cast_of(adventure_id: Uuid, cast: &DocumentCharacter) -> Character {
    let mut character = Character::new(
        Uuid::new_v4(),
        cast.name.clone(),
        cast.gender.clone(),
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
