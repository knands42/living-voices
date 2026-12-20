use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::backend::application::document::adventure_document::{
    Document, DocumentAct, DocumentAdventure, DocumentCharacter, DocumentFile, DocumentMessage,
    DocumentNarrator, DocumentProvenance, DocumentSpeaker, DocumentState, SCHEMA_VERSION,
};
use crate::backend::application::document::schema_sign::{
    DOCUMENT_FILE, SIGNATURE_FILE, Signature, hash_and_copy,
};
use crate::backend::application::gallery::adventure_gallery::{AdventureGallery, PRESENTATION_DIR};
use crate::backend::application::gallery::character_gallery::CharacterGallery;
use crate::backend::application::gallery::slug;
use crate::backend::application::managers::adventure_manager::{
    AdventureManager, AdventureManagerError,
};
use crate::backend::domain::adventure::Adventure;
use crate::backend::domain::character::Character;
use crate::backend::domain::lora::LoraKind;
use crate::backend::domain::memory::{Act, Fact, State};
use crate::backend::domain::message::Message;
use crate::config::runtime_paths::RuntimePaths;
use uuid::Uuid;

pub const CHARACTERS_DIR: &str = "characters";
pub const LORAS_DIR: &str = "loras";

/// The package folder an adapter of `kind` is written to, and the importer reads
/// back.
pub fn lora_folder(kind: LoraKind) -> &'static str {
    match kind {
        LoraKind::Image => "image",
        LoraKind::Text => "text",
    }
}

#[derive(thiserror::Error, Debug)]
pub enum SchemaExporterError {
    #[error("could not create {path}: {source}")]
    CreateDirectory {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("could not open {path}: {source}")]
    Open {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("could not write {path}: {source}")]
    Copy {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("could not zip {path}: {source}")]
    Archive {
        path: PathBuf,
        #[source]
        source: zip::result::ZipError,
    },
    #[error("could not encode the adventure document: {0}")]
    Encode(#[from] serde_json::Error),
    #[error(transparent)]
    Adventure(#[from] AdventureManagerError),
}

#[derive(Clone, Debug)]
pub struct SchemaExporter {
    pub character_gallery: CharacterGallery,
    pub adventure_gallery: AdventureGallery,
    paths: RuntimePaths,
    export_dir: PathBuf,
    adventure_manager: AdventureManager,
}

impl SchemaExporter {
    pub fn new(
        paths: RuntimePaths,
        character_gallery: CharacterGallery,
        adventure_gallery: AdventureGallery,
        adventure_manager: AdventureManager,
    ) -> Self {
        let export_dir = paths.export_dir();
        Self {
            character_gallery,
            adventure_gallery,
            paths,
            export_dir,
            adventure_manager,
        }
    }

    pub fn with_export_dir(mut self, export_dir: impl Into<PathBuf>) -> Self {
        self.export_dir = export_dir.into();
        self
    }

    /// Writes the authored adventure into `<export_dir>/<key>.zip` and returns
    /// the package path. Reads the original tables, never the live session.
    pub async fn export_adventure(
        &self,
        adventure_id: Uuid,
    ) -> Result<PathBuf, SchemaExporterError> {
        let adventure = self.adventure_manager.get_adventure(adventure_id).await?;
        let mut acts = self
            .adventure_manager
            .get_authored_acts(adventure_id)
            .await?;
        acts.sort_by_key(|act| act.ordinal);
        let state = self
            .adventure_manager
            .get_authored_state(adventure_id)
            .await?
            .unwrap_or_else(|| State::new(Uuid::new_v4(), adventure_id));
        let facts = self
            .adventure_manager
            .get_authored_facts(adventure_id)
            .await?;
        let messages = self
            .adventure_manager
            .get_authored_messages(adventure_id, u16::MAX as usize)
            .await?;

        let document = self.build_document(
            &adventure,
            acts.iter().collect(),
            &state,
            facts.iter().collect(),
            &messages,
        )?;

        Ok(self.package_path(&document.adventure.key))
    }

    fn build_document(
        &self,
        adventure: &Adventure,
        acts: Vec<&Act>,
        state: &State,
        facts: Vec<&Fact>,
        messages: &[Message],
    ) -> Result<Document, SchemaExporterError> {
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

        let document = Document {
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
                initial_messages: messages
                    .iter()
                    .map(|message| {
                        let speaker = message
                            .character_id
                            .and_then(|id| {
                                adventure
                                    .characters
                                    .iter()
                                    .find(|character| character.id == id)
                            })
                            .map(|character| DocumentSpeaker::Character {
                                key: slug(&character.name),
                            })
                            .unwrap_or(DocumentSpeaker::Narrator);

                        DocumentMessage {
                            speaker,
                            text: message.text.clone(),
                            ooc: message.ooc,
                        }
                    })
                    .collect(),
            },
            files: Vec::new(),
        };

        self.write_package(adventure, document)
    }

    /// Writes the whole adventure into `<export_dir>/<adventure_key>.zip`: the cast's
    /// shots and adapters, the showcase banner, then the document and its seal at the
    /// root of the archive. Nothing is staged on disk first.
    fn write_package(
        &self,
        adventure: &Adventure,
        mut document: Document,
    ) -> Result<Document, SchemaExporterError> {
        fs::create_dir_all(&self.export_dir).map_err(|source| {
            SchemaExporterError::CreateDirectory {
                path: self.export_dir.clone(),
                source,
            }
        })?;

        let package_path = self.package_path(&document.adventure.key);
        let adventure_key = document.adventure.key.clone();

        let mut package = PackageWriter::create(package_path)?;

        for character in &adventure.characters {
            let character_key = slug(&character.name);

            for shot in self
                .character_gallery
                .expose_all_gallery(&adventure.title, character)
            {
                let dest_file = format!(
                    "{adventure_key}/{CHARACTERS_DIR}/{character_key}/{}",
                    file_name(&shot)
                );
                package.asset(&shot, &dest_file)?;
            }

            for adapter in character
                .loras
                .iter()
                .filter(|lora| lora.kind == LoraKind::Image)
            {
                let loras_dir = self.paths.comfy_loras_dir();
                let from = loras_dir.join(&adapter.name);
                if !from.is_file() {
                    log::warn!(
                        "{} is not staged in {}, the package goes out without it",
                        adapter.name,
                        loras_dir.display()
                    );
                    continue;
                }

                let entry = format!(
                    "{adventure_key}/{CHARACTERS_DIR}/{character_key}/{LORAS_DIR}/{}/{}",
                    lora_folder(LoraKind::Image),
                    adapter.name
                );
                package.asset(&from, &entry)?;
            }

            for adapter in character
                .loras
                .iter()
                .filter(|lora| lora.kind == LoraKind::Text)
            {
                let loras_dir = self.paths.llama_loras_dir();
                let from = loras_dir.join(&adapter.name);
                if !from.is_file() {
                    log::warn!(
                        "{} is not staged in {}, the package goes out without it",
                        adapter.name,
                        loras_dir.display()
                    );
                    continue;
                }

                let entry = format!(
                    "{adventure_key}/{CHARACTERS_DIR}/{character_key}/{LORAS_DIR}/{}/{}",
                    lora_folder(LoraKind::Text),
                    adapter.name
                );
                package.asset(&from, &entry)?;
            }
        }

        for banner in self
            .adventure_gallery
            .all_presentation_images(&adventure.title)
        {
            let entry = format!("{adventure_key}/{PRESENTATION_DIR}/{}", file_name(&banner));
            package.asset(&banner, &entry)?;
        }

        document.files = package.take_manifest();

        let encoded_document = serde_json::to_vec_pretty(&document)?;
        let signature = Signature::seal(&encoded_document, &document.adventure.key);

        package.json(DOCUMENT_FILE, &encoded_document)?;
        package.json(SIGNATURE_FILE, &serde_json::to_vec_pretty(&signature)?)?;
        package.finish()?;

        Ok(document)
    }

    pub fn package_path(&self, adventure_key: &str) -> PathBuf {
        self.export_dir.join(format!("{adventure_key}.zip"))
    }
}

struct PackageWriter {
    zip: ZipWriter<BufWriter<File>>,
    path: PathBuf,
    manifest: Vec<DocumentFile>,
}

impl PackageWriter {
    fn create(path: PathBuf) -> Result<Self, SchemaExporterError> {
        let package_file = File::create(&path).map_err(|source| SchemaExporterError::Open {
            path: path.clone(),
            source,
        })?;

        Ok(Self {
            zip: ZipWriter::new(BufWriter::new(package_file)),
            path,
            manifest: Vec::new(),
        })
    }
    fn asset(&mut self, from: &PathBuf, to: &str) -> Result<(), SchemaExporterError> {
        let source = File::open(from).map_err(|source| SchemaExporterError::Copy {
            path: from.clone(),
            source,
        })?;

        self.zip
            .start_file(
                to,
                SimpleFileOptions::default().compression_method(CompressionMethod::Stored),
            )
            .map_err(|source| SchemaExporterError::Archive {
                path: self.path.to_path_buf(),
                source,
            })?;

        let (sha256, bytes) = hash_and_copy(source, self.zip.by_ref()).map_err(|source| {
            SchemaExporterError::Copy {
                path: from.to_path_buf(),
                source,
            }
        })?;

        self.manifest.push(DocumentFile {
            path: to.to_string(),
            sha256,
            bytes,
            media_type: media_type(from).to_string(),
        });

        Ok(())
    }
    fn json(&mut self, name: &str, body: &[u8]) -> Result<(), SchemaExporterError> {
        self.zip
            .start_file(
                name,
                SimpleFileOptions::default().compression_method(CompressionMethod::Deflated),
            )
            .map_err(|source| SchemaExporterError::Archive {
                path: self.path.clone(),
                source,
            })?;

        self.zip
            .write_all(body)
            .map_err(|source| SchemaExporterError::Copy {
                path: self.path.join(name),
                source,
            })
    }

    fn take_manifest(&mut self) -> Vec<DocumentFile> {
        self.manifest
            .sort_by(|left, right| left.path.cmp(&right.path));
        std::mem::take(&mut self.manifest)
    }

    fn finish(self) -> Result<(), SchemaExporterError> {
        self.zip
            .finish()
            .map_err(|source| SchemaExporterError::Archive {
                path: self.path,
                source,
            })?;
        Ok(())
    }
}

fn cast(character: &Character) -> DocumentCharacter {
    DocumentCharacter {
        key: slug(&character.name),
        name: character.name.clone(),
        gender: character.gender.clone(),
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
