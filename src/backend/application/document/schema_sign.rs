use std::io::{self, BufReader, Read, Write};

use crate::backend::application::document::adventure_document::SCHEMA_VERSION;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const DOCUMENT_FILE: &str = "adventure.json";
pub const SIGNATURE_FILE: &str = "signature.json";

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

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    hex(Sha256::digest(bytes).as_slice())
}

pub(crate) fn hash_only(reader: impl Read) -> io::Result<(String, u64)> {
    hash_and_copy(reader, io::sink())
}

pub(crate) fn hash_and_copy(
    reader: impl Read,
    mut writer: impl Write,
) -> io::Result<(String, u64)> {
    let mut hasher = Hasher::new(&mut writer);
    io::copy(&mut BufReader::new(reader), &mut hasher)?;
    Ok(hasher.finish())
}

struct Hasher<W: Write> {
    inner: W,
    hasher: Sha256,
    bytes: u64,
}

impl<W: Write> Hasher<W> {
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

impl<W: Write> Write for Hasher<W> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let written = self.inner.write(buf)?;
        self.hasher.update(&buf[..written]);
        self.bytes += written as u64;
        Ok(written)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}
