use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use living_voices::config::runtime_paths::{RuntimePaths, repo_root};
use living_voices::provision::comfy::layout::comfy_bundle;
use living_voices::provision::llama::layout::{
    llama_server_binary, llama_server_file_name, text_engine_id,
};
use sha2::{Digest, Sha256};

use crate::build_paths;
use crate::cmd;

#[cfg(unix)]
pub mod appimage;
pub mod prepare;
#[cfg(windows)]
pub mod windows;

pub const PACKAGE_DIR: &str = "living-voices";

/// What every packer needs, staged once: the app binary plus the engine store
/// payload (`engines/text/<id>/llama-server` and `provision/<comfy bundle>`).
pub struct Staged {
    pub binary: PathBuf,
    pub engines: PathBuf,
    pub provision: PathBuf,
}

static STAGED: OnceLock<Staged> = OnceLock::new();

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

pub fn dist_dir() -> PathBuf {
    repo_root().join("dist")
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

pub fn copy_dir_all(from: &Path, to: &Path) -> Result<(), String> {
    create_dir_all(to)?;

    let entries = fs::read_dir(from)
        .map_err(|err| format!("could not read {}: {err}", from.display()))?;

    for entry in entries {
        let entry = entry.map_err(|err| format!("could not read {}: {err}", from.display()))?;
        let source = entry.path();
        let target = to.join(entry.file_name());

        if source.is_dir() {
            copy_dir_all(&source, &target)?;
        } else {
            copy_file(&source, &target)?;
        }
    }

    Ok(())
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

pub fn variant_suffix() -> String {
    std::env::var("LIVING_VOICES_VARIANT")
        .ok()
        .filter(|variant| !variant.is_empty())
        .map(|variant| format!("-{}", variant.replace('/', "-")))
        .unwrap_or_default()
}

fn build_and_copy() -> Result<Staged, String> {
    cmd::run(
        Command::new("cargo").current_dir(repo_root()).args([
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
    create_dir_all(&package)?;

    let binary = package.join(binary_name());
    copy_file(&release_binary(), &binary)?;

    let paths = build_paths();
    let engines = package.join("engines");
    let engine = engines
        .join("text")
        .join(text_engine_id())
        .join(llama_server_file_name());
    if let Some(parent) = engine.parent() {
        create_dir_all(parent)?;
    }
    copy_file(&llama_server_source(&paths)?, &engine)?;

    let provision = package.join("provision");
    create_dir_all(&provision)?;
    let bundle = comfy_bundle_source(&paths)?;
    let name = file_name(&bundle)?;
    copy_file(&bundle, &provision.join(&name))?;
    let checksum = checksum_path(&bundle);
    if checksum.is_file() {
        copy_file(&checksum, &provision.join(format!("{name}.sha256")))?;
    }

    Ok(Staged {
        binary,
        engines,
        provision,
    })
}

fn llama_server_source(paths: &RuntimePaths) -> Result<PathBuf, String> {
    let source = std::env::var_os("LIVING_VOICES_LLAMA_SERVER")
        .map(PathBuf::from)
        .unwrap_or_else(|| llama_server_binary(paths));

    if !source.is_file() {
        return Err(format!(
            "missing {}; run `cargo xtask llama install` or set LIVING_VOICES_LLAMA_SERVER",
            source.display()
        ));
    }

    Ok(source)
}

fn comfy_bundle_source(paths: &RuntimePaths) -> Result<PathBuf, String> {
    let bundle = comfy_bundle(paths);
    if !bundle.is_file() {
        return Err(format!(
            "missing {}; run `cargo xtask comfy bundle`",
            bundle.display()
        ));
    }

    Ok(bundle)
}

fn release_binary() -> PathBuf {
    repo_root()
        .join("target")
        .join("release")
        .join(binary_name())
}
