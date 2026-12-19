use std::fs::{self, File};
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};

use uuid::Uuid;
use zip::ZipArchive;
use zip::read::ZipFile;

use crate::backend::application::document::adventure_document::Document;
use crate::backend::application::document::schema_exporter::{
    CHARACTERS_DIR, LORAS_DIR, lora_folder,
};
use crate::backend::application::document::schema_sign::{
    DOCUMENT_FILE, SIGNATURE_FILE, SchemaSignError, Signature, hash_only,
};
use crate::backend::application::gallery::adventure_gallery::{AdventureGallery, PRESENTATION_DIR};
use crate::backend::application::gallery::character_gallery::CharacterGallery;
use crate::backend::application::managers::adventure_manager::{
    AdventureManager, AdventureManagerError,
};
use crate::backend::domain::lora::LoraKind;
use crate::workspace::RuntimePaths;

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
    Adventure(#[from] AdventureManagerError),
}

#[derive(Clone, Debug)]
pub struct SchemaImporter {
    pub character_gallery: CharacterGallery,
    pub adventure_gallery: AdventureGallery,
    paths: RuntimePaths,
    adventure_manager: AdventureManager,
}

impl SchemaImporter {
    pub fn new(
        paths: RuntimePaths,
        character_gallery: CharacterGallery,
        adventure_gallery: AdventureGallery,
        adventure_manager: AdventureManager,
    ) -> Self {
        Self {
            character_gallery,
            adventure_gallery,
            paths,
            adventure_manager,
        }
    }

    pub fn get_adventure_name(&self, package_path: &Path) -> Result<String, SchemaImporterError> {
        let document = read_package(package_path)?;
        Ok(document.adventure.title)
    }

    /// Reads a package, checks its seal and every asset, then writes it back as a new adventure.
    pub async fn import_adventure(
        &self,
        package_path: &Path,
        title_override: Option<&str>,
    ) -> Result<Uuid, SchemaImporterError> {
        let document = read_package(package_path)?;
        let requested_title = title_override
            .map(str::trim)
            .filter(|title| !title.is_empty())
            .unwrap_or(&document.adventure.title)
            .to_string();

        let title = self
            .adventure_manager
            .get_adventure_title_variant_if_taken(&requested_title)
            .await?;

        self.stage_assets(package_path, &document, &title)?;

        Ok(self
            .adventure_manager
            .persist_imported_adventure(&document, &title)
            .await?)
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
            Packaged::Adapter { kind, file } => loras_dir(&self.paths, kind).join(file),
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

fn loras_dir(paths: &RuntimePaths, kind: LoraKind) -> PathBuf {
    match kind {
        LoraKind::Image => paths.comfy_loras_dir(),
        LoraKind::Text => paths.llama_loras_dir(),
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

fn read(path: PathBuf) -> Result<Vec<u8>, SchemaImporterError> {
    fs::read(&path).map_err(|source| SchemaImporterError::Read { path, source })
}
