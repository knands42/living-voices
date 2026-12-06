use std::path::Path;

use living_voices::config::base_dir;

// the uninstall identity: it must not change between versions or installs stack up
const INNO_APP_ID: &str = "{{8B9C1F2E-7D3A-4A6B-9E5C-0F1D2A3B4C5D}";

/// Branding lives in the repo, not in the payload: the installer embeds it.
struct Branding {
    icon: String,
    wizard_large: String,
    wizard_small: String,
    header: String,
}

fn branding() -> Branding {
    let assets = base_dir().join("assets");

    Branding {
        icon: assets.join("living-voices.ico").display().to_string(),
        wizard_large: assets
            .join("installer")
            .join("wizard-large.bmp")
            .display()
            .to_string(),
        wizard_small: assets
            .join("installer")
            .join("wizard-small.bmp")
            .display()
            .to_string(),
        header: assets
            .join("installer")
            .join("header.bmp")
            .display()
            .to_string(),
    }
}

// Inno treats `{...}` as a constant, which is why INNO_APP_ID is already `{{...}`
const INNO_TEMPLATE: &str = "\
[Setup]\n\
AppName=Living Voices\n\
AppVersion=@VERSION@\n\
AppVerName=Living Voices @VERSION@\n\
AppId=@APP_ID@\n\
AppPublisher=Living Voices\n\
AppPublisherURL=https://github.com/knands42/living-voices\n\
AppSupportURL=https://github.com/knands42/living-voices/issues\n\
DefaultDirName={localappdata}\\Programs\\LivingVoices\n\
DefaultGroupName=Living Voices\n\
DisableProgramGroupPage=yes\n\
AllowNoIcons=yes\n\
UninstallDisplayName=Living Voices\n\
UninstallDisplayIcon={app}\\living_voices.exe\n\
SetupIconFile=@ICON@\n\
WizardStyle=modern\n\
WizardImageFile=@WIZARD_LARGE@\n\
WizardSmallImageFile=@WIZARD_SMALL@\n\
WizardImageStretch=yes\n\
WizardResizable=no\n\
OutputDir=@OUTPUT@\n\
OutputBaseFilename=@NAME@-setup\n\
Compression=lzma2\n\
SolidCompression=yes\n\
PrivilegesRequired=lowest\n\
ArchitecturesAllowed=x64compatible\n\
ArchitecturesInstallIn64BitMode=x64compatible\n\
VersionInfoDescription=Living Voices installer\n\
VersionInfoCompany=Living Voices\n\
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
Name: \"{group}\\Living Voices\"; Filename: \"{app}\\living_voices.exe\"; Comment: \"Local-first roleplay\"\n\
Name: \"{group}\\Uninstall Living Voices\"; Filename: \"{uninstallexe}\"\n\
Name: \"{autodesktop}\\Living Voices\"; Filename: \"{app}\\living_voices.exe\"; Tasks: desktopicon\n\
\n\
[Run]\n\
Filename: \"{app}\\living_voices.exe\"; Description: \"Launch Living Voices\"; Flags: nowait postinstall skipifsilent\n";

const NSIS_TEMPLATE: &str = "\
Unicode true\n\
SetCompressor /SOLID lzma\n\
Name \"Living Voices\"\n\
OutFile \"@OUTPUT@\"\n\
InstallDir \"$LOCALAPPDATA\\Programs\\LivingVoices\"\n\
RequestExecutionLevel user\n\
BrandingText \"Living Voices @VERSION@\"\n\
ShowInstDetails show\n\
ShowUninstDetails show\n\
@VERSION_KEYS@\n\
!define MUI_ICON \"@ICON@\"\n\
!define MUI_UNICON \"@ICON@\"\n\
!define MUI_ABORTWARNING\n\
!define MUI_WELCOMEFINISHPAGE_BITMAP \"@WIZARD_LARGE@\"\n\
!define MUI_UNWELCOMEFINISHPAGE_BITMAP \"@WIZARD_LARGE@\"\n\
!define MUI_HEADERIMAGE\n\
!define MUI_HEADERIMAGE_RIGHT\n\
!define MUI_HEADERIMAGE_BITMAP \"@HEADER@\"\n\
!define MUI_WELCOMEPAGE_TITLE \"Living Voices\"\n\
!define MUI_WELCOMEPAGE_TEXT \"Roleplay with characters that remember, running entirely on this machine.$\\r$\\n$\\r$\\nThe app goes in your user folder; the engines and your stories stay under your profile, so nothing here needs an administrator.$\\r$\\n$\\r$\\nClick Next to continue.\"\n\
!define MUI_FINISHPAGE_RUN \"$INSTDIR\\living_voices.exe\"\n\
!define MUI_FINISHPAGE_RUN_TEXT \"Start Living Voices\"\n\
!define MUI_FINISHPAGE_TEXT \"Living Voices is installed.$\\r$\\n$\\r$\\nThe language models download on first run, so leave room for a few GB.$\\r$\\n$\\r$\\nYour stories and engines live in $PROFILE\\.living-voices.\"\n\
\n\
!include \"MUI2.nsh\"\n\
!insertmacro MUI_PAGE_WELCOME\n\
!insertmacro MUI_PAGE_DIRECTORY\n\
!insertmacro MUI_PAGE_INSTFILES\n\
!insertmacro MUI_PAGE_FINISH\n\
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
  WriteRegStr HKCU \"Software\\Living Voices\" \"InstallDir\" \"$INSTDIR\"\n\
  WriteRegStr HKCU \"Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\LivingVoices\" \"DisplayName\" \"Living Voices\"\n\
  WriteRegStr HKCU \"Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\LivingVoices\" \"DisplayIcon\" \"$INSTDIR\\living_voices.exe\"\n\
  WriteRegStr HKCU \"Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\LivingVoices\" \"DisplayVersion\" \"@VERSION@\"\n\
  WriteRegStr HKCU \"Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\LivingVoices\" \"Publisher\" \"Living Voices\"\n\
  WriteRegStr HKCU \"Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\LivingVoices\" \"UninstallString\" \"$INSTDIR\\uninstall.exe\"\n\
  WriteRegDWORD HKCU \"Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\LivingVoices\" \"NoModify\" 1\n\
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
  DeleteRegKey HKCU \"Software\\Living Voices\"\n\
  DeleteRegKey HKCU \"Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\LivingVoices\"\n\
  ; $PROFILE\\.living-voices holds the adventures database, so it stays\n\
SectionEnd\n";

pub fn inno_script(tree: &Path) -> String {
    let branding = branding();

    INNO_TEMPLATE
        .replace("@VERSION@", &super::version())
        .replace("@SOURCE@", &tree.display().to_string())
        .replace("@OUTPUT@", &super::dist_dir().display().to_string())
        .replace("@NAME@", &super::release_name())
        .replace("@APP_ID@", INNO_APP_ID)
        .replace("@ICON@", &branding.icon)
        .replace("@WIZARD_LARGE@", &branding.wizard_large)
        .replace("@WIZARD_SMALL@", &branding.wizard_small)
        .replace("@HEADER@", &branding.header)
}

pub fn nsis_script(tree: &Path) -> String {
    let branding = branding();

    NSIS_TEMPLATE
        .replace("@VERSION@", &super::version())
        .replace("@VERSION_KEYS@", &version_keys(&super::version()))
        .replace("@SOURCE@", &tree.display().to_string())
        .replace("@OUTPUT@", &super::setup_path().display().to_string())
        .replace("@ICON@", &branding.icon)
        .replace("@WIZARD_LARGE@", &branding.wizard_large)
        .replace("@WIZARD_SMALL@", &branding.wizard_small)
        .replace("@HEADER@", &branding.header)
}

/// NSIS wants `x.x.x.x` digits for VIProductVersion, and an untagged `git describe`
/// is a bare hash, so an untagged build ships without version info.
fn version_keys(version: &str) -> String {
    let dotted = version.trim_start_matches('v');

    if !dotted.contains('.') {
        return String::new();
    }

    let mut parts: Vec<String> = dotted
        .split('.')
        .map(|part| part.chars().take_while(char::is_ascii_digit).collect())
        .collect();

    if parts.iter().any(String::is_empty) {
        return String::new();
    }

    while parts.len() < 4 {
        parts.push("0".to_string());
    }

    let numeric = parts[..4].join(".");

    format!(
        "VIProductVersion \"{numeric}\"\nVIAddVersionKey \"ProductName\" \"Living Voices\"\nVIAddVersionKey \"FileDescription\" \"Living Voices installer\"\nVIAddVersionKey \"FileVersion\" \"{numeric}\"\nVIAddVersionKey \"ProductVersion\" \"{version}\"\nVIAddVersionKey \"LegalCopyright\" \"Living Voices\"\n"
    )
}
