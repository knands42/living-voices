use std::fs::{self, File};
use std::io::{BufReader, BufWriter, Seek, Write};
use std::path::{Path, PathBuf};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::backend::application::document::adventure_document::{
    Document, DocumentAct, DocumentAdventure, DocumentCharacter, DocumentFile, DocumentNarrator,
    DocumentProvenance, DocumentState, SCHEMA_VERSION,
};
use crate::backend::application::document::schema_sign::{
    DOCUMENT_FILE, DigestWriter, SIGNATURE_FILE, Signature,
};
use crate::backend::application::gallery::adventure_gallery::{AdventureGallery, PRESENTATION_DIR};
use crate::backend::application::gallery::character_gallery::CharacterGallery;
use crate::backend::application::gallery::slug;
use crate::backend::domain::adventure::Adventure;
use crate::backend::domain::character::Character;
use crate::backend::domain::lora::LoraKind;
use crate::backend::domain::memory::{Act, Fact, State};
use crate::config::{ImageModel, TextModel, base_dir};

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
}

pub struct SchemaExporter {
    pub character_gallery: CharacterGallery,
    pub adventure_gallery: AdventureGallery,
    export_dir: PathBuf,
}

impl SchemaExporter {
    pub fn new(character_gallery: CharacterGallery, adventure_gallery: AdventureGallery) -> Self {
        Self {
            character_gallery,
            adventure_gallery,
            export_dir: export_path(),
        }
    }

    pub fn with_export_dir(mut self, export_dir: impl Into<PathBuf>) -> Self {
        self.export_dir = export_dir.into();
        self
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

    /// Writes the whole adventure into `<export_dir>/<adventure_key>.zip`: the cast's
    /// shots and adapters, the showcase banner, then the document and its seal at the
    /// root of the archive. Nothing is staged on disk first.
    pub fn write_package(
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

        let package = self.package_path(&document.adventure.key);
        let file = File::create(&package).map_err(|source| SchemaExporterError::Open {
            path: package.clone(),
            source,
        })?;
        let mut zip = ZipWriter::new(BufWriter::new(file));

        let mut manifest: Vec<DocumentFile> = Vec::new();
        let adventure_key = document.adventure.key.clone();

        for character in &adventure.characters {
            let key = slug(&character.name);

            for shot in self
                .character_gallery
                .expose_all_gallery(&adventure.title, character)
            {
                let entry = format!(
                    "{adventure_key}/{CHARACTERS_DIR}/{key}/{}",
                    file_name(&shot)
                );
                record(&mut zip, &package, &entry, &shot, &mut manifest)?;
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

                let entry = format!(
                    "{adventure_key}/{CHARACTERS_DIR}/{key}/{LORAS_DIR}/{}/{}",
                    lora_folder(LoraKind::Image),
                    adapter.name
                );
                record(&mut zip, &package, &entry, &from, &mut manifest)?;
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

                let entry = format!(
                    "{adventure_key}/{CHARACTERS_DIR}/{key}/{LORAS_DIR}/{}/{}",
                    lora_folder(LoraKind::Text),
                    adapter.name
                );
                record(&mut zip, &package, &entry, &from, &mut manifest)?;
            }
        }

        for banner in self
            .adventure_gallery
            .all_presentation_images(&adventure.title)
        {
            let entry = format!("{adventure_key}/{PRESENTATION_DIR}/{}", file_name(&banner));
            record(&mut zip, &package, &entry, &banner, &mut manifest)?;
        }

        manifest.sort_by(|left, right| left.path.cmp(&right.path));
        document.files = manifest;

        let encoded = serde_json::to_vec_pretty(&document)?;
        let signature = Signature::seal(&encoded, &document.adventure.key);

        entry(&mut zip, &package, DOCUMENT_FILE, &encoded)?;
        entry(
            &mut zip,
            &package,
            SIGNATURE_FILE,
            &serde_json::to_vec_pretty(&signature)?,
        )?;

        zip.finish()
            .map_err(|source| SchemaExporterError::Archive {
                path: package,
                source,
            })?;

        Ok(document)
    }

    pub fn package_path(&self, adventure_key: &str) -> PathBuf {
        self.export_dir.join(format!("{adventure_key}.zip"))
    }
}

/// Streams one asset into the archive and records the hash of the bytes that went in,
/// which is the whole manifest: `path` is relative to the archive root and always uses
/// forward slashes. Assets are stored, not deflated, because PNG and safetensors are
/// already compressed.
fn record<W: Write + Seek>(
    zip: &mut ZipWriter<W>,
    package: &Path,
    path: &str,
    from: &Path,
    manifest: &mut Vec<DocumentFile>,
) -> Result<(), SchemaExporterError> {
    let source = File::open(from).map_err(|source| SchemaExporterError::Copy {
        path: from.to_path_buf(),
        source,
    })?;

    zip.start_file(
        path,
        SimpleFileOptions::default().compression_method(CompressionMethod::Stored),
    )
    .map_err(|source| SchemaExporterError::Archive {
        path: package.to_path_buf(),
        source,
    })?;

    let mut hashed = DigestWriter::new(zip.by_ref());
    std::io::copy(&mut BufReader::new(source), &mut hashed).map_err(|source| {
        SchemaExporterError::Copy {
            path: from.to_path_buf(),
            source,
        }
    })?;
    let (sha256, bytes) = hashed.finish();

    manifest.push(DocumentFile {
        path: path.to_string(),
        sha256,
        bytes,
        media_type: media_type(from).to_string(),
    });

    Ok(())
}

/// The document and its seal are the only deflated entries: they are text.
fn entry<W: Write + Seek>(
    zip: &mut ZipWriter<W>,
    package: &Path,
    name: &str,
    body: &[u8],
) -> Result<(), SchemaExporterError> {
    let archive = |source| SchemaExporterError::Archive {
        path: package.to_path_buf(),
        source,
    };

    zip.start_file(
        name,
        SimpleFileOptions::default().compression_method(CompressionMethod::Deflated),
    )
    .map_err(archive)?;
    zip.write_all(body)
        .map_err(|source| SchemaExporterError::Copy {
            path: package.to_path_buf(),
            source,
        })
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
