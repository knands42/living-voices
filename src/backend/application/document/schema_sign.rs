use std::fs::File;
use std::io::{self, BufReader, Write};
use std::path::Path;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::backend::application::document::adventure_document::SCHEMA_VERSION;

pub const DOCUMENT_FILE: &str = "adventure.json";
pub const SIGNATURE_FILE: &str = "signature.json";

/// The package seal: a hash of `adventure.json` as it sits on disk, so a package
/// edited by hand is rejected before a single field is read back.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Signature {
    pub schema_version: u32,
    pub adventure_key: String,
    pub signed_at: DateTime<Utc>,
    pub document_sha256: String,
}

impl Signature {
    pub fn seal(document: &[u8], adventure_key: &str) -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            adventure_key: adventure_key.to_string(),
            signed_at: Utc::now(),
            document_sha256: sha256_hex(document),
        }
    }

    pub fn verify(&self, document: &[u8]) -> Result<(), SchemaSignError> {
        if self.schema_version != SCHEMA_VERSION {
            return Err(SchemaSignError::SchemaVersion {
                found: self.schema_version,
            });
        }

        if self.document_sha256 != sha256_hex(document) {
            return Err(SchemaSignError::BrokenSeal);
        }

        Ok(())
    }
}

#[derive(thiserror::Error, Debug)]
pub enum SchemaSignError {
    #[error("the package was signed for schema {found}, this build reads schema {SCHEMA_VERSION}")]
    SchemaVersion { found: u32 },
    #[error("adventure.json does not match the seal in signature.json")]
    BrokenSeal,
}

pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    hex(Sha256::digest(bytes).as_slice())
}

pub(crate) fn hash_file(path: &Path) -> io::Result<(String, u64)> {
    let mut hasher = DigestWriter::new(io::sink());
    io::copy(&mut BufReader::new(File::open(path)?), &mut hasher)?;

    Ok(hasher.finish())
}

/// Copies `from` into `to` and hashes the bytes that land there in one pass.
// TODO: Make this more clear, no traits implementation
pub(crate) fn copy_and_hash(from: &Path, to: &Path) -> io::Result<(String, u64)> {
    let mut source = BufReader::new(File::open(from)?);
    let mut target = DigestWriter::new(File::create(to)?);
    io::copy(&mut source, &mut target)?;

    Ok(target.finish())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

struct DigestWriter<W: Write> {
    inner: W,
    hasher: Sha256,
    bytes: u64,
}

impl<W: Write> DigestWriter<W> {
    fn new(inner: W) -> Self {
        Self {
            inner,
            hasher: Sha256::new(),
            bytes: 0,
        }
    }

    fn finish(self) -> (String, u64) {
        (hex(self.hasher.finalize().as_slice()), self.bytes)
    }
}

impl<W: Write> Write for DigestWriter<W> {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        let written = self.inner.write(buffer)?;
        self.hasher.update(&buffer[..written]);
        self.bytes += written as u64;

        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}
