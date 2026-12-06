use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::cmd;
use crate::release::{
    Staged, checksum_path, clean_staging, copy_file, dist_dir, file_name, sha256, stage, version,
};

// the uninstall identity: it must not change between versions or installs stack up
const INNO_APP_ID: &str = "{{8B9C1F2E-7D3A-4A6B-9E5C-0F1D2A3B4C5D}";

pub async fn build() -> Result<(), String> {
    let staged = stage()?;
    let tree = assemble(&staged)?;
    let setup = installer(&tree)?;
    write_checksum(&setup)?;

    remove_dir_all(&tree)?;
    clean_staging()
}

/// The installer compilers embed files, not archives, so the payload has to exist
/// as a directory until the .exe is written.
fn assemble(staged: &Staged) -> Result<PathBuf, String> {
    let dir = dist_dir().join(release_name());
    if dir.exists() {
        remove_dir_all(&dir)?;
    }

    create_dir_all(&dir.join("llama"))?;
    create_dir_all(&dir.join("provision"))?;

    copy_file(&staged.binary, &dir.join(file_name(&staged.binary)?))?;
    copy_file(
        &staged.llama,
        &dir.join("llama").join(file_name(&staged.llama)?),
    )?;

    let bundle = file_name(&staged.bundle)?;
    copy_file(&staged.bundle, &dir.join("provision").join(&bundle))?;
    copy_file(
        &checksum_path(&staged.bundle),
        &dir.join("provision").join(format!("{bundle}.sha256")),
    )?;

    println!("payload: {}", dir.display());
    Ok(dir)
}

fn installer(dir: &Path) -> Result<PathBuf, String> {
    let setup = setup_path();

    if let Some(iscc) = on_path(&["iscc.exe", "iscc"]) {
        inno(&iscc, dir)?;
    } else if let Some(makensis) = on_path(&["makensis.exe", "makensis"]) {
        nsis(&makensis, dir)?;
    } else {
        return Err(
            "no installer compiler on PATH: `winget install JRSoftware.InnoSetup` or `scoop install nsis`"
                .to_string(),
        );
    }

    if !setup.is_file() {
        return Err(format!(
            "the installer compiler wrote no {}; the script it was given is in {}",
            setup.display(),
            dist_dir().display()
        ));
    }

    Ok(setup)
}

fn inno(iscc: &Path, dir: &Path) -> Result<(), String> {
    let script = dist_dir().join("livingvoices.iss");
    write_file(&script, &inno_script(dir))?;
    cmd::run(Command::new(iscc).arg(&script), "iscc")
}

fn nsis(makensis: &Path, dir: &Path) -> Result<(), String> {
    let script = dist_dir().join("livingvoices.nsi");
    write_file(&script, &nsis_script(dir))?;
    cmd::run(Command::new(makensis).arg(&script), "makensis")
}

fn write_checksum(setup: &Path) -> Result<(), String> {
    let digest = sha256(setup)?;
    let name = file_name(setup)?;

    println!("installer: {}", setup.display());
    write_file(&checksum_path(setup), &format!("{digest}  {name}\n"))
}

fn inno_script(dir: &Path) -> String {
    INNO_TEMPLATE
        .replace("@VERSION@", &version())
        .replace("@SOURCE@", &dir.display().to_string())
        .replace("@OUTPUT@", &dist_dir().display().to_string())
        .replace("@NAME@", &release_name())
        .replace("@APP_ID@", INNO_APP_ID)
}

fn nsis_script(dir: &Path) -> String {
    NSIS_TEMPLATE
        .replace("@VERSION@", &version())
        .replace("@SOURCE@", &dir.display().to_string())
        .replace("@OUTPUT@", &setup_path().display().to_string())
}

fn release_name() -> String {
    format!("LivingVoices-{}-windows-x86_64", version())
}

fn setup_path() -> PathBuf {
    dist_dir().join(format!("{}-setup.exe", release_name()))
}

fn on_path(names: &[&str]) -> Option<PathBuf> {
    let paths = std::env::var_os("PATH")?;

    std::env::split_paths(&paths)
        .flat_map(|directory| names.iter().map(move |name| directory.join(name)))
        .find(|candidate| candidate.is_file())
}

fn create_dir_all(dir: &Path) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|err| format!("could not create {}: {err}", dir.display()))
}

fn remove_dir_all(dir: &Path) -> Result<(), String> {
    fs::remove_dir_all(dir).map_err(|err| format!("could not remove {}: {err}", dir.display()))
}

fn write_file(path: &Path, body: &str) -> Result<(), String> {
    fs::write(path, body).map_err(|err| format!("could not write {}: {err}", path.display()))
}

// Inno treats `{...}` as a constant, which is why @APP_ID@ is already `{{...}`
const INNO_TEMPLATE: &str = "\
[Setup]\n\
AppName=Living Voices\n\
AppVersion=@VERSION@\n\
AppId=@APP_ID@\n\
DefaultDirName={localappdata}\\Programs\\LivingVoices\n\
DefaultGroupName=Living Voices\n\
UninstallDisplayIcon={app}\\living_voices.exe\n\
OutputDir=@OUTPUT@\n\
OutputBaseFilename=@NAME@-setup\n\
Compression=lzma2\n\
SolidCompression=yes\n\
PrivilegesRequired=lowest\n\
WizardStyle=modern\n\
ArchitecturesAllowed=x64compatible\n\
ArchitecturesInstallIn64BitMode=x64compatible\n\
\n\
[Files]\n\
Source: \"@SOURCE@\\living_voices.exe\"; DestDir: \"{app}\"; Flags: ignoreversion\n\
Source: \"@SOURCE@\\llama\\*\"; DestDir: \"{userprofile}\\.living-voices\\llama\"; Flags: ignoreversion recursesubdirs createallsubdirs\n\
Source: \"@SOURCE@\\provision\\*\"; DestDir: \"{userprofile}\\.living-voices\\provision\"; Flags: ignoreversion recursesubdirs createallsubdirs\n\
\n\
[Tasks]\n\
Name: \"desktopicon\"; Description: \"Create a desktop shortcut\"; GroupDescription: \"Additional icons:\"; Flags: unchecked\n\
\n\
[Icons]\n\
Name: \"{group}\\Living Voices\"; Filename: \"{app}\\living_voices.exe\"\n\
Name: \"{group}\\Uninstall Living Voices\"; Filename: \"{uninstallexe}\"\n\
Name: \"{autodesktop}\\Living Voices\"; Filename: \"{app}\\living_voices.exe\"; Tasks: desktopicon\n\
\n\
[Run]\n\
Filename: \"{app}\\living_voices.exe\"; Description: \"Launch Living Voices\"; Flags: nowait postinstall skipifsilent\n";

const NSIS_TEMPLATE: &str = "\
Unicode true\n\
SetCompressor /SOLID lzma\n\
Name \"Living Voices @VERSION@\"\n\
OutFile \"@OUTPUT@\"\n\
InstallDir \"$LOCALAPPDATA\\Programs\\LivingVoices\"\n\
RequestExecutionLevel user\n\
\n\
!include \"MUI2.nsh\"\n\
!insertmacro MUI_PAGE_DIRECTORY\n\
!insertmacro MUI_PAGE_INSTFILES\n\
!insertmacro MUI_UNPAGE_CONFIRM\n\
!insertmacro MUI_UNPAGE_INSTFILES\n\
!insertmacro MUI_LANGUAGE \"English\"\n\
\n\
Section \"Living Voices\" SecApp\n\
  SetOutPath \"$INSTDIR\"\n\
  File \"@SOURCE@\\living_voices.exe\"\n\
  WriteUninstaller \"$INSTDIR\\uninstall.exe\"\n\
  CreateDirectory \"$SMPROGRAMS\\Living Voices\"\n\
  CreateShortcut \"$SMPROGRAMS\\Living Voices\\Living Voices.lnk\" \"$INSTDIR\\living_voices.exe\"\n\
SectionEnd\n\
\n\
Section \"Engines\" SecEngines\n\
  SetOutPath \"$PROFILE\\.living-voices\\llama\"\n\
  File /r \"@SOURCE@\\llama\\*\"\n\
  SetOutPath \"$PROFILE\\.living-voices\\provision\"\n\
  File /r \"@SOURCE@\\provision\\*\"\n\
SectionEnd\n\
\n\
Section \"Uninstall\"\n\
  Delete \"$INSTDIR\\living_voices.exe\"\n\
  Delete \"$INSTDIR\\uninstall.exe\"\n\
  RMDir \"$INSTDIR\"\n\
  Delete \"$SMPROGRAMS\\Living Voices\\Living Voices.lnk\"\n\
  RMDir \"$SMPROGRAMS\\Living Voices\"\n\
  ; $PROFILE\\.living-voices holds the adventures database, so it stays\n\
SectionEnd\n";
