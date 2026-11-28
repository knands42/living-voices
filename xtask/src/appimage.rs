use std::fs::{self, File};
use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use living_voices::config::base_dir;
use living_voices::provision::fetch;
use sha2::{Digest, Sha256};

use crate::cmd;
use crate::progress::Progress;

const APP_DIR: &str = "LivingVoices.AppDir";
const PACKAGE_DIR: &str = "living-voices";
const ICON: &str = "assets/living-voices.png";
const APPIMAGETOOL_URL: &str = "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage";

pub async fn build() -> Result<(), String> {
    build_release().await?;
    copy_deps_to_release().await?;
    assemble_appdir().await?;
    build_appimage().await?;
    pack_release().await
}

async fn build_release() -> Result<(), String> {
    cmd::run(
        Command::new("cargo")
            .current_dir(base_dir())
            .args(["build", "--release", "--locked"]),
        "cargo build --release",
    )
}

async fn copy_deps_to_release() -> Result<(), String> {
    let package = dist_dir().join(PACKAGE_DIR);

    if package.exists() {
        fs::remove_dir_all(&package)
            .map_err(|err| format!("could not remove {}: {err}", package.display()))?;
    }

    fs::create_dir_all(package.join("llama"))
        .map_err(|err| format!("could not create {}: {err}", package.display()))?;
    fs::create_dir_all(package.join("provision"))
        .map_err(|err| format!("could not create {}: {err}", package.display()))?;

    copy_file(&release_binary(), &package.join("living_voices"))?;
    copy_file(&llama_server(), &package.join("llama/llama-server"))?;

    let bundle = comfy_bundle()?;
    copy_file(
        &bundle,
        &package.join("provision").join(file_name(&bundle)?),
    )?;
    copy_file(
        &checksum_path(&bundle),
        &package
            .join("provision")
            .join(format!("{}.sha256", file_name(&bundle)?)),
    )?;

    Ok(())
}

async fn assemble_appdir() -> Result<(), String> {
    let appdir = dist_dir().join(APP_DIR);
    let icon = base_dir().join(ICON);

    if !icon.is_file() {
        return Err(format!(
            "missing {}; add a 256x256 icon before building the AppImage",
            icon.display()
        ));
    }

    if appdir.exists() {
        fs::remove_dir_all(&appdir)
            .map_err(|err| format!("could not remove {}: {err}", appdir.display()))?;
    }

    for directory in [
        "usr/bin",
        "usr/share/applications",
        "usr/share/icons/hicolor/256x256/apps",
    ] {
        let path = appdir.join(directory);
        fs::create_dir_all(&path)
            .map_err(|err| format!("could not create {}: {err}", path.display()))?;
    }

    copy_file(
        &dist_dir().join(PACKAGE_DIR).join("living_voices"),
        &appdir.join("usr/bin/living_voices"),
    )?;
    copy_file(&icon, &appdir.join("living-voices.png"))?;
    copy_file(
        &icon,
        &appdir.join("usr/share/icons/hicolor/256x256/apps/living-voices.png"),
    )?;

    let desktop = appdir.join("living-voices.desktop");
    fs::write(&desktop, DESKTOP_ENTRY)
        .map_err(|err| format!("could not write {}: {err}", desktop.display()))?;
    copy_file(
        &desktop,
        &appdir.join("usr/share/applications/living-voices.desktop"),
    )?;

    let run = appdir.join("AppRun");
    fs::write(&run, APP_RUN).map_err(|err| format!("could not write {}: {err}", run.display()))?;
    make_executable(&run)?;

    println!("appdir: {}", appdir.display());
    Ok(())
}

async fn build_appimage() -> Result<(), String> {
    let appdir = dist_dir().join(APP_DIR);
    let image = dist_dir().join(appimage_name());

    if !appdir.is_dir() {
        return Err(format!(
            "missing {}; run the appdir step first",
            appdir.display()
        ));
    }

    let tool = appimagetool().await?;
    let mut command = Command::new(&tool);
    command
        .arg(&appdir)
        .arg(&image)
        .env("ARCH", "x86_64")
        // A downloaded appimagetool is itself an AppImage; extraction avoids needing FUSE.
        .env("APPIMAGE_EXTRACT_AND_RUN", "1");

    cmd::run(&mut command, "appimagetool")?;
    println!("appimage: {}", image.display());

    Ok(())
}

async fn pack_release() -> Result<(), String> {
    let name = release_name();
    let release = dist_dir().join(&name);
    let package = dist_dir().join(PACKAGE_DIR);

    if release.exists() {
        fs::remove_dir_all(&release)
            .map_err(|err| format!("could not remove {}: {err}", release.display()))?;
    }

    fs::create_dir_all(release.join("llama"))
        .map_err(|err| format!("could not create {}: {err}", release.display()))?;
    fs::create_dir_all(release.join("provision"))
        .map_err(|err| format!("could not create {}: {err}", release.display()))?;

    copy_file(
        &dist_dir().join(appimage_name()),
        &release.join(appimage_name()),
    )?;
    copy_file(
        &package.join("llama/llama-server"),
        &release.join("llama/llama-server"),
    )?;

    let bundle = comfy_bundle()?;
    copy_file(
        &bundle,
        &release.join("provision").join(file_name(&bundle)?),
    )?;
    copy_file(
        &checksum_path(&bundle),
        &release
            .join("provision")
            .join(format!("{}.sha256", file_name(&bundle)?)),
    )?;

    let install = release.join("install.sh");
    fs::write(&install, install_script())
        .map_err(|err| format!("could not write {}: {err}", install.display()))?;
    make_executable(&install)?;

    let archive = dist_dir().join(format!("{name}.tar.zst"));
    cmd::run(
        Command::new("tar")
            .arg("-C")
            .arg(dist_dir())
            .args(["--zstd", "-cf"])
            .arg(&archive)
            .arg(&name),
        "tar --zstd",
    )?;

    let digest = sha256(&archive)?;
    let checksum = format!("{}.sha256", archive.display());
    fs::write(&checksum, format!("{digest}  {name}.tar.zst\n"))
        .map_err(|err| format!("could not write {checksum}: {err}"))?;

    println!("release: {}", archive.display());
    Ok(())
}

async fn appimagetool() -> Result<PathBuf, String> {
    if let Some(tool) = on_path("appimagetool") {
        return Ok(tool);
    }

    let tool = base_dir().join("provision").join("appimagetool.AppImage");
    if !tool.is_file() {
        let url = crate::env_or("APPIMAGE_TOOL_URL", APPIMAGETOOL_URL);
        let mut progress = Progress::default();
        fetch::to_file(&url, &tool, |file, written, total| {
            progress.report(&file, written, total);
        })
        .await?;
        progress.finish();
        make_executable(&tool)?;
    }

    Ok(tool)
}

fn dist_dir() -> PathBuf {
    base_dir().join("dist")
}

fn release_binary() -> PathBuf {
    base_dir()
        .join("target")
        .join("release")
        .join("living_voices")
}

fn llama_server() -> PathBuf {
    base_dir().join("llama").join("llama-server")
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

fn version() -> String {
    cmd::output(
        Command::new("git").args(["describe", "--tags", "--always", "--dirty"]),
        "git describe",
    )
    .map(|version| version.trim().replace('/', "-"))
    .unwrap_or_else(|_| "dev".to_string())
}

fn appimage_name() -> String {
    format!("LivingVoices-{}-x86_64.AppImage", version())
}

fn release_name() -> String {
    format!("LivingVoices-{}-linux-x86_64", version())
}

fn copy_file(from: &Path, to: &Path) -> Result<(), String> {
    fs::copy(from, to).map(|_| ()).map_err(|err| {
        format!(
            "could not copy {} to {}: {err}",
            from.display(),
            to.display()
        )
    })
}

fn file_name(path: &Path) -> Result<String, String> {
    path.file_name()
        .and_then(|name| name.to_str())
        .map(str::to_string)
        .ok_or_else(|| format!("{} has no file name", path.display()))
}

fn checksum_path(bundle: &Path) -> PathBuf {
    PathBuf::from(format!("{}.sha256", bundle.display()))
}

fn make_executable(path: &Path) -> Result<(), String> {
    let mut permissions = fs::metadata(path)
        .map_err(|err| format!("could not stat {}: {err}", path.display()))?
        .permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(path, permissions)
        .map_err(|err| format!("could not chmod {}: {err}", path.display()))
}

fn on_path(name: &str) -> Option<PathBuf> {
    std::env::var_os("PATH").and_then(|paths| {
        std::env::split_paths(&paths)
            .map(|directory| directory.join(name))
            .find(|candidate| candidate.is_file())
    })
}

fn sha256(path: &Path) -> Result<String, String> {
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

fn install_script() -> String {
    format!(
        "#!/bin/sh\n\
         set -eu\n\
         target=\"${{LIVING_VOICES_HOME:-$HOME/.living-voices}}\"\n\
         here=$(dirname \"$(readlink -f \"$0\")\")\n\
         mkdir -p \"$target\"\n\
         cp -a \"$here/llama\" \"$target/\"\n\
         cp -a \"$here/provision\" \"$target/\"\n\
         echo \"engines installed under $target\"\n\
         echo \"run $here/{}\"\n",
        appimage_name()
    )
}

const DESKTOP_ENTRY: &str = "[Desktop Entry]\n\
Type=Application\n\
Name=Living Voices\n\
Comment=Offline roleplay with local models\n\
Exec=living_voices\n\
Icon=living-voices\n\
Categories=Game;RolePlaying;\n\
Terminal=false\n";

const APP_RUN: &str = "#!/bin/sh\n\
export LIVING_VOICES_HOME=\"${LIVING_VOICES_HOME:-$HOME/.living-voices}\"\n\
exec \"$APPDIR/usr/bin/living_voices\" \"$@\"\n";
