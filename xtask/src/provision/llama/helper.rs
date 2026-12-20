use crate::build_paths;
use living_voices::config::runtime_paths::repo_root;
use living_voices::provision::llama::layout::llama_server_binary;
use std::fs;
use std::path::{Path, PathBuf};

pub fn provision_dir() -> PathBuf {
    repo_root().join("provision")
}

pub fn source_dir() -> PathBuf {
    provision_dir().join("llama")
}

pub fn build_dir() -> PathBuf {
    source_dir().join("build")
}

pub fn built_server() -> PathBuf {
    let name = llama_server_binary(&build_paths())
        .file_name()
        .map(|name| name.to_os_string())
        .unwrap_or_default();

    let bin = build_dir().join("bin");
    let [nested, flat] = [bin.join("Release").join(&name), bin.join(&name)];
    if nested.is_file() { nested } else { flat }
}

pub fn remove_dir_all(dir: &Path) -> Result<(), String> {
    match fs::remove_dir_all(dir) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(format!("could not remove {}: {err}", dir.display())),
    }
}

pub fn create_dir_all(dir: &Path) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|err| format!("could not create {}: {err}", dir.display()))
}

pub fn tarball_path() -> PathBuf {
    provision_dir()
        .join("archive")
        .join("llama_archive")
        .join("llama.tar.gz")
}
