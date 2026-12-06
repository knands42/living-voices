use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use living_voices::config::base_dir;
use living_voices::provision::fetch;

use crate::cmd;
use crate::progress::Progress;
use crate::release::{
    Staged, checksum_path, clean_staging, copy_file, dist_dir, file_name, sha256, stage, version,
};

const APP_DIR: &str = "LivingVoices.AppDir";
const ICON: &str = "assets/living-voices.png";
const APPIMAGETOOL_URL: &str = "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage";

pub async fn build() -> Result<(), String> {
    let staged = stage()?;
    assemble_appdir(&staged)?;
    build_appimage().await?;
    pack_release(&staged)?;
    clean_staging()
}

fn assemble_appdir(staged: &Staged) -> Result<(), String> {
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

    copy_file(&staged.binary, &appdir.join("usr/bin/living_voices"))?;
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

fn pack_release(staged: &Staged) -> Result<(), String> {
    let name = release_name();
    let release = dist_dir().join(&name);

    if release.exists() {
        fs::remove_dir_all(&release)
            .map_err(|err| format!("could not remove {}: {err}", release.display()))?;
    }

    for directory in ["llama", "provision"] {
        let path = release.join(directory);
        fs::create_dir_all(&path)
            .map_err(|err| format!("could not create {}: {err}", path.display()))?;
    }

    copy_file(
        &dist_dir().join(appimage_name()),
        &release.join(appimage_name()),
    )?;
    copy_file(
        &staged.llama,
        &release.join("llama").join(file_name(&staged.llama)?),
    )?;

    let bundle = file_name(&staged.bundle)?;
    copy_file(&staged.bundle, &release.join("provision").join(&bundle))?;
    copy_file(
        &checksum_path(&staged.bundle),
        &release.join("provision").join(format!("{bundle}.sha256")),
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
    let checksum = checksum_path(&archive);
    fs::write(&checksum, format!("{digest}  {name}.tar.zst\n"))
        .map_err(|err| format!("could not write {}: {err}", checksum.display()))?;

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

fn appimage_name() -> String {
    format!("LivingVoices-{}-x86_64.AppImage", version())
}

fn release_name() -> String {
    format!("LivingVoices-{}-linux-x86_64", version())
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
Terminal=false;\n";

const APP_RUN: &str = "#!/bin/sh\n\
export LIVING_VOICES_HOME=\"${LIVING_VOICES_HOME:-$HOME/.living-voices}\"\n\
exec \"$APPDIR/usr/bin/living_voices\" \"$@\"\n";
