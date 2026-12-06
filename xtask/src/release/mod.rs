use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use living_voices::config::base_dir;
use living_voices::provision::llama::layout::llama_server_binary;
use sha2::{Digest, Sha256};

use crate::cmd;

#[cfg(unix)]
pub mod appimage;
pub mod prepare;
#[cfg(windows)]
pub mod windows;

pub const PACKAGE_DIR: &str = "living-voices";

/// What every packer needs, staged once: the app binary, the text engine and the
/// image-engine bundle, all under one throwaway directory in `dist/`.
pub struct Staged {
    pub binary: PathBuf,
    pub llama: PathBuf,
    pub bundle: PathBuf,
}

static STAGED: OnceLock<Staged> = OnceLock::new();
static VERSION: OnceLock<String> = OnceLock::new();

pub fn stage() -> Result<&'static Staged, String> {
    if let Some(staged) = STAGED.get() {
        return Ok(staged);
    }

    let staged = build_and_copy()?;
    Ok(STAGED.get_or_init(|| staged))
}

/// Each packer copies out of the staging directory; once its container is written
/// nothing reads it again.
pub fn clean_staging() -> Result<(), String> {
    let package = dist_dir().join(PACKAGE_DIR);

    if package.exists() {
        remove_dir_all(&package)?;
    }

    Ok(())
}

/// Resolved once per run: every stage names its artifacts from it, so a commit
/// landing mid-build must not rename the payload under the later steps.
pub fn version() -> String {
    VERSION
        .get_or_init(|| {
            cmd::output(
                Command::new("git").args(["describe", "--tags", "--always", "--dirty"]),
                "git describe",
            )
            .map(|version| version.trim().replace('/', "-"))
            .unwrap_or_else(|_| "dev".to_string())
        })
        .clone()
}

pub fn dist_dir() -> PathBuf {
    base_dir().join("dist")
}

pub fn binary_name() -> String {
    format!("living_voices{}", std::env::consts::EXE_SUFFIX)
}

pub fn copy_file(from: &Path, to: &Path) -> Result<(), String> {
    fs::copy(from, to).map(|_| ()).map_err(|err| {
        format!(
            "could not copy {} to {}: {err}",
            from.display(),
            to.display()
        )
    })
}

pub fn file_name(path: &Path) -> Result<String, String> {
    path.file_name()
        .and_then(|name| name.to_str())
        .map(str::to_string)
        .ok_or_else(|| format!("{} has no file name", path.display()))
}

pub fn checksum_path(archive: &Path) -> PathBuf {
    PathBuf::from(format!("{}.sha256", archive.display()))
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

pub(crate) fn create_dir_all(dir: &Path) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|err| format!("could not create {}: {err}", dir.display()))
}

pub(crate) fn remove_dir_all(dir: &Path) -> Result<(), String> {
    fs::remove_dir_all(dir).map_err(|err| format!("could not remove {}: {err}", dir.display()))
}

pub(crate) fn write_file(path: &Path, body: &str) -> Result<(), String> {
    fs::write(path, body).map_err(|err| format!("could not write {}: {err}", path.display()))
}

fn build_and_copy() -> Result<Staged, String> {
    cmd::run(
        Command::new("cargo").current_dir(base_dir()).args([
            "build",
            "--release",
            "--locked",
            "-p",
            "living-voices-gui",
        ]),
        "cargo build --release",
    )?;

    let package = dist_dir().join(PACKAGE_DIR);
    if package.exists() {
        remove_dir_all(&package)?;
    }

    create_dir_all(&package.join("llama"))?;
    create_dir_all(&package.join("provision"))?;

    let binary = package.join(binary_name());
    copy_file(&release_binary(), &binary)?;

    let llama = package.join("llama").join(file_name(&llama_server())?);
    copy_file(&llama_server(), &llama)?;

    let bundle = comfy_bundle()?;
    let name = file_name(&bundle)?;
    let bundled = package.join("provision").join(&name);
    copy_file(&bundle, &bundled)?;
    copy_file(
        &checksum_path(&bundle),
        &package.join("provision").join(format!("{name}.sha256")),
    )?;

    Ok(Staged {
        binary,
        llama,
        bundle: bundled,
    })
}

fn release_binary() -> PathBuf {
    base_dir()
        .join("target")
        .join("release")
        .join(binary_name())
}

fn llama_server() -> PathBuf {
    llama_server_binary()
}

fn comfy_bundle() -> Result<PathBuf, String> {
    let provision = base_dir().join("provision");
    let mut newest: Option<(std::time::SystemTime, PathBuf)> = None;

    let entries = fs::read_dir(&provision)
        .map_err(|err| format!("could not read {}: {err}", provision.display()))?;

    for entry in entries {
        let path = entry
            .map_err(|err| format!("could not read {}: {err}", provision.display()))?
            .path();
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if !name.starts_with("comfyui-") || !name.ends_with(".tar.zst") {
            continue;
        }

        let modified = path
            .metadata()
            .and_then(|metadata| metadata.modified())
            .unwrap_or(std::time::SystemTime::UNIX_EPOCH);

        if newest.as_ref().is_none_or(|(seen, _)| modified > *seen) {
            newest = Some((modified, path));
        }
    }

    newest.map(|(_, path)| path).ok_or_else(|| {
        "no ComfyUI bundle in provision/; run `cargo xtask comfy bundle`".to_string()
    })
}
