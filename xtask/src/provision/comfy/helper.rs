use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

use living_voices::config::runtime_paths::repo_root;
use sha2::{Digest, Sha256};

pub fn archive_dir() -> PathBuf {
    repo_root()
        .join("provision")
        .join("archive")
        .join("comfy_archive")
}

pub fn create_dir_all(dir: &Path) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|err| format!("could not create {}: {err}", dir.display()))
}

pub fn remove_dir_all(dir: &Path) -> Result<(), String> {
    match fs::remove_dir_all(dir) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(format!("could not remove {}: {err}", dir.display())),
    }
}

pub fn extract_tar_gz(archive: &Path, destination: &Path) -> Result<(), String> {
    let file = File::open(archive)
        .map_err(|err| format!("could not open {}: {err}", archive.display()))?;
    create_dir_all(destination)?;

    tar::Archive::new(flate2::read::GzDecoder::new(file))
        .unpack(destination)
        .map_err(|err| format!("could not unpack {}: {err}", archive.display()))
}

pub fn sha256(path: &Path) -> Result<String, String> {
    let mut file =
        File::open(path).map_err(|err| format!("could not open {}: {err}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];

    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|err| format!("could not read {}: {err}", path.display()))?;

        if read == 0 {
            break;
        }

        hasher.update(&buffer[..read]);
    }

    Ok(format!("{:x}", hasher.finalize()))
}
