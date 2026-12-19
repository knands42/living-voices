use crate::build_paths;
use std::fs::{self, File};
use std::path::{Path, PathBuf};

use living_voices::provision::comfy::layout::{
    COMFY_COMMIT, COMFY_REPO, COMFY_VERSION, comfy_bundle, comfy_dir, comfy_lock,
};
use living_voices::provision::human_bytes;

use super::helper::{create_dir_all, sha256};
use crate::chain::{Base, Link, Step, StepFuture};

const COMPRESSION_LEVEL: i32 = 3;
const EXCLUDED_DIRS: &[&str] = &[".git", "input", "models", "output", "user", "venv"];
const EXCLUDED_ANY_LEVEL: &[&str] = &["__pycache__"];
const EXCLUDED_FILES: &[&str] = &["comfy_ui.log"];

pub struct PackStep {
    base: Base,
}

impl PackStep {
    pub fn new(next: Option<Link>) -> Self {
        Self {
            base: Base::new(next),
        }
    }
}

impl Step for PackStep {
    fn base(&self) -> &Base {
        &self.base
    }

    fn base_mut(&mut self) -> &mut Base {
        &mut self.base
    }

    fn name(&self) -> &'static str {
        "pack"
    }

    fn exec(&mut self) -> StepFuture<'_> {
        Box::pin(async move { Self::pack() })
    }
}

impl PackStep {
    fn pack() -> Result<(), String> {
        let source = comfy_dir(&build_paths());
        write_stamp(&source)?;

        let bundle = comfy_bundle(&build_paths());
        if let Some(parent) = bundle.parent() {
            create_dir_all(parent)?;
        }

        if let Err(err) = write_archive(&source, &bundle) {
            let _ = fs::remove_file(&bundle);
            return Err(err);
        }

        let label = label(&bundle);
        write_sha256(&bundle, &label)?;

        let size = fs::metadata(&bundle)
            .map_err(|err| format!("could not read {}: {err}", bundle.display()))?
            .len();

        println!(
            "bundle: {label} ({}), lock: {}",
            human_bytes(size),
            comfy_lock(&build_paths()).display()
        );
        Ok(())
    }
}

fn write_stamp(source: &Path) -> Result<(), String> {
    let stamp = source.join(".comfy-source");
    let body = format!(
        "{} {} ({})\n",
        crate::env_or("COMFY_REPO", COMFY_REPO),
        crate::env_or("COMFY_COMMIT", COMFY_COMMIT),
        COMFY_VERSION
    );

    fs::write(&stamp, body).map_err(|err| format!("could not write {}: {err}", stamp.display()))
}

fn write_archive(source: &Path, bundle: &Path) -> Result<(), String> {
    let file = File::create(bundle)
        .map_err(|err| format!("could not create {}: {err}", bundle.display()))?;
    let encoder = zstd::Encoder::new(file, COMPRESSION_LEVEL)
        .map_err(|err| format!("could not compress {}: {err}", bundle.display()))?;

    let mut builder = tar::Builder::new(encoder);
    builder.follow_symlinks(false);

    append_tree(&mut builder, source, Path::new("."))?;

    builder
        .into_inner()
        .map_err(|err| format!("could not finish {}: {err}", bundle.display()))?
        .finish()
        .map_err(|err| format!("could not finish {}: {err}", bundle.display()))?;

    Ok(())
}

fn append_tree<W: std::io::Write>(
    builder: &mut tar::Builder<W>,
    root: &Path,
    relative: &Path,
) -> Result<(), String> {
    let path = root.join(relative);
    let is_dir = fs::symlink_metadata(&path)
        .map_err(|err| format!("could not read {}: {err}", path.display()))?
        .is_dir();

    builder
        .append_path_with_name(&path, relative)
        .map_err(|err| format!("could not pack {}: {err}", path.display()))?;

    if !is_dir {
        return Ok(());
    }

    let entries =
        fs::read_dir(&path).map_err(|err| format!("could not read {}: {err}", path.display()))?;

    for entry in entries {
        let name = entry
            .map_err(|err| format!("could not read {}: {err}", path.display()))?
            .file_name();
        let child = relative.join(&name);

        if excluded(&child) {
            continue;
        }

        append_tree(builder, root, &child)?;
    }

    Ok(())
}

fn excluded(relative: &Path) -> bool {
    let name = relative
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();

    if EXCLUDED_ANY_LEVEL.contains(&name.as_str()) {
        return true;
    }

    let top_level = relative.components().count() == 2;
    top_level && (EXCLUDED_DIRS.contains(&name.as_str()) || EXCLUDED_FILES.contains(&name.as_str()))
}

fn write_sha256(bundle: &Path, label: &str) -> Result<(), String> {
    let digest = sha256(bundle)?;
    let checksum = PathBuf::from(format!("{}.sha256", bundle.display()));

    fs::write(&checksum, format!("{digest}  {label}\n"))
        .map_err(|err| format!("could not write {}: {err}", checksum.display()))
}

fn label(bundle: &Path) -> String {
    let shown = std::env::current_dir()
        .ok()
        .and_then(|cwd| bundle.strip_prefix(&cwd).ok().map(Path::to_path_buf))
        .unwrap_or_else(|| bundle.to_path_buf());

    shown.to_string_lossy().replace('\\', "/")
}
