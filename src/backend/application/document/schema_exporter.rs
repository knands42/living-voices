use std::fs;
use std::path::{Path, PathBuf};

use crate::backend::application::document::adventure_document::{
    Document, DocumentAct, DocumentAdventure, DocumentCharacter, DocumentFile, DocumentNarrator,
    DocumentProvenance, DocumentState, SCHEMA_VERSION,
};
use crate::backend::application::document::schema_sign::{
    self, DOCUMENT_FILE, SIGNATURE_FILE, Signature,
};
use crate::backend::application::gallery::adventure_gallery::{AdventureGallery, PRESENTATION_DIR};
use crate::backend::application::gallery::character_gallery::CharacterGallery;
use crate::backend::application::gallery::slug;
use crate::backend::domain::adventure::Adventure;
use crate::backend::domain::character::Character;
use crate::backend::domain::lora::LoraKind;
use crate::backend::domain::memory::{Act, Fact, State};
use crate::config::{base_dir, ImageModel, TextModel};

pub const CHARACTERS_DIR: &'static str = "characters";

#[derive(thiserror::Error, Debug)]
pub enum SchemaExporterError {
    #[error("could not create {path}: {source}")]
    CreateDirectory {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("could not copy {from} to {to}: {source}")]
    Copy {
        from: PathBuf,
        to: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("could not write {path}: {source}")]
    Write {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("could not encode the adventure document: {0}")]
    Encode(#[from] serde_json::Error),
}

pub struct SchemaExporter {
    pub character_gallery: CharacterGallery,
    pub adventure_gallery: AdventureGallery,
}

impl SchemaExporter {
    pub fn new(character_gallery: CharacterGallery, adventure_gallery: AdventureGallery) -> Self {
        Self {
            character_gallery,
            adventure_gallery
        }
    }

    pub fn export_adventure(
        &self,
        adventure: &Adventure,
        acts: Vec<&Act>,
        state: &State,
        facts: Vec<&Fact>,
    ) -> Document {
        let mut acts: Vec<DocumentAct> = acts
            .into_iter()
            .filter(|act| act.is_valid_act())
            .map(|act| DocumentAct {
                ordinal: act.ordinal,
                goal: act.goal.clone(),
                trigger: act.trigger.clone(),
            })
            .collect();
        acts.sort_by_key(|act| act.ordinal);

        Document {
            schema_version: SCHEMA_VERSION,
            adventure: DocumentAdventure {
                key: slug(&adventure.title),
                title: adventure.title.clone(),
                headline: adventure.headline.clone(),
                tone: adventure.tone.clone(),
                provenance: DocumentProvenance {
                    author: adventure.provenance.author.clone(),
                    license: adventure.provenance.license.clone(),
                },
                authored_at: adventure.created_at,
                tags: adventure.tags.clone(),
                lore: adventure.lore.text.clone(),
                narrator: DocumentNarrator {
                    name: adventure.narrator.name.clone(),
                    instructions: adventure.narrator.instructions.clone(),
                },
                cast: adventure.characters.iter().map(cast).collect(),
                acts,
                facts: facts.into_iter().cloned().collect(),
                state: DocumentState {
                    day: state.day.clone(),
                    place: state.place.clone(),
                    place_description: state.place_description.clone(),
                    characters_present: state.characters_present.clone(),
                    open_threads: state.open_threads.clone(),
                    conditions: state.character_conditions.clone(),
                },
                initial_messages: Vec::new(),
            },
            files: Vec::new(),
        }
    }

    pub fn write_package(
        &self,
        adventure: &Adventure,
        mut document: Document,
    ) -> Result<Document, SchemaExporterError> {
        let into_dir = export_path().as_path();
        let mut manifest: Vec<DocumentFile> = Vec::new();
        let adventure_key = document.adventure.key.clone();

        for character in &adventure.characters {
            let key = slug(&character.name);

            for shot in self
                .character_gallery
                .expose_all_gallery(&adventure.title, character)
            {
                let shot_name = file_name(&shot);
                let entry = format!("{adventure_key}/{CHARACTERS_DIR}/{key}/{shot_name}");
                record(into_dir, &entry, &shot, &mut manifest)?;
            }

            for adapter in character
                .loras
                .iter()
                .filter(|lora| lora.kind == LoraKind::Image)
            {
                let loras_dir = ImageModel::loras_dir();
                let from = loras_dir.join(&adapter.name);
                if !from.is_file() {
                    log::warn!(
                    "{} is not staged in {}, the package goes out without it",
                    adapter.name,
                    loras_dir.display()
                );
                    continue;
                }

                let entry = format!("{adventure_key}/{CHARACTERS_DIR}/{key}/loras/image/{}", adapter.name);
                record(into_dir, &entry, &from, &mut manifest)?;
            }

            for adapter in character
                .loras
                .iter()
                .filter(|lora| lora.kind == LoraKind::Text)
            {
                let loras_dir = TextModel::loras_dir();
                let from = loras_dir.join(&adapter.name);
                if !from.is_file() {
                    log::warn!(
                    "{} is not staged in {}, the package goes out without it",
                    adapter.name,
                    loras_dir.display()
                );
                    continue;
                }

                let entry = format!("{adventure_key}/{CHARACTERS_DIR}/{key}/loras/text/{}", adapter.name);
                record(into_dir, &entry, &from, &mut manifest)?;
            }
        }

        for banner in self.adventure_gallery.all_presentation_images(&adventure.title) {
            let entry = format!("{adventure_key}/{PRESENTATION_DIR}/{}", file_name(&banner));
            record(into_dir, &entry, &banner, &mut manifest)?;
        }

        manifest.sort_by(|left, right| left.path.cmp(&right.path));
        document.files = manifest;

        let encoded = serde_json::to_vec_pretty(&document)?;
        let signature = Signature::seal(&encoded, &document.adventure.key);

        write(into_dir.join(DOCUMENT_FILE), &encoded)?;
        write(
            into_dir.join(SIGNATURE_FILE),
            &serde_json::to_vec_pretty(&signature)?,
        )?;
        // TODO: Zip here

        Ok(document)
    }
}


/// Lays the package out exactly as the engine's output dir lays an adventure out
fn record(
    into: &Path,
    path: &str,
    from: &Path,
    manifest: &mut Vec<DocumentFile>,
) -> Result<(), SchemaExporterError> {
    let to = into.join(path);
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent).map_err(|source| SchemaExporterError::CreateDirectory {
            path: parent.to_path_buf(),
            source,
        })?;
    }

    let (sha256, bytes) =
        schema_sign::copy_and_hash(from, &to).map_err(|source| SchemaExporterError::Copy {
            from: from.to_path_buf(),
            to: to.clone(),
            source,
        })?;

    manifest.push(DocumentFile {
        path: path.to_string(),
        sha256,
        bytes,
        media_type: media_type(from).to_string(),
    });

    Ok(())
}

fn write(path: PathBuf, body: &[u8]) -> Result<(), SchemaExporterError> {
    fs::write(&path, body).map_err(|source| SchemaExporterError::Write { path, source })
}

fn cast(character: &Character) -> DocumentCharacter {
    DocumentCharacter {
        key: slug(&character.name),
        name: character.name.clone(),
        genre: character.genre.clone(),
        headline: character.headline.clone(),
        backstory: character.backstory.clone(),
        lore: character.lore.clone(),
        status: character.status,
        is_player: character.is_player,
        traits: character.traits.clone(),
        tags: character.tags.clone(),
        relations: character.relations.clone(),
        message_example: character.message_example.clone(),
        appearance: character.current_body_or_default().map(str::to_owned),
        outfit: character.appearance_current_outfit.clone(),
        adapters: character.loras.clone(),
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn media_type(path: &Path) -> &'static str {
    let extension = path
        .extension()
        .map(|extension| extension.to_string_lossy().to_ascii_lowercase());

    match extension.as_deref() {
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        _ => "application/octet-stream",
    }
}

fn export_path() -> PathBuf {
    base_dir().join("export")
}