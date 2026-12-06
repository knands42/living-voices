use serde::{Deserialize, Serialize};

const DEFAULT_COMPRESS_AFTER_THRESHOLD: u8 = 70;
const DEFAULT_COMPRESS_LAST_MESSAGES: u8 = 50;

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(default)]
pub struct MemorySettings {
    pub compress_after_threshold: u8,
    pub compress_last_messages: u8,
}

impl Default for MemorySettings {
    fn default() -> Self {
        Self {
            compress_after_threshold: DEFAULT_COMPRESS_AFTER_THRESHOLD,
            compress_last_messages: DEFAULT_COMPRESS_LAST_MESSAGES,
        }
    }
}
