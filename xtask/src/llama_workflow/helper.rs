use std::path::PathBuf;
use living_voices::config::base_dir;

pub fn provision_dir() -> PathBuf {
    base_dir().join("provision")
}

pub fn source_dir() -> PathBuf {
    provision_dir().join("llama")
}

pub fn build_dir() -> PathBuf {
    source_dir().join("build")
}

