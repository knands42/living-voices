use std::path::Path;

use living_voices::config::runtime_paths::repo_root;

// the uninstall identity: it must not change between versions or installs stack up
const INNO_APP_ID: &str = "{{8B9C1F2E-7D3A-4A6B-9E5C-0F1D2A3B4C5D}";
const PROJECT_URL: &str = "https://github.com/knands42/living-voices";

/// Branding lives in the repo, not in the payload: the installer embeds it.
struct Branding {
    icon: String,
    wizard_large: String,
    wizard_small: String,
    header: String,
}

fn branding() -> Branding {
    let assets = repo_root().join("assets");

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

/// Disk footprint of the payload, for the Add/Remove Programs size column.
fn payload_size_kb(tree: &Path) -> u64 {
    fn bytes(dir: &Path) -> u64 {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return 0;
        };

        entries
            .flatten()
            .map(|entry| match entry.metadata() {
                Ok(metadata) if metadata.is_dir() => bytes(&entry.path()),
                Ok(metadata) => metadata.len(),
                Err(_) => 0,
            })
            .sum()
    }

    bytes(tree) / 1024
}

// Inno treats `{...}` as a constant, which is why INNO_APP_ID is already `{{...}`
const INNO_TEMPLATE: &str = r#"[Setup]
AppName=Living Voices
AppVersion=@VERSION@
AppVerName=Living Voices @VERSION@
AppId=@APP_ID@
AppPublisher=Living Voices
AppPublisherURL=@PROJECT_URL@
AppSupportURL=@PROJECT_URL@/issues
DefaultDirName={localappdata}\Programs\LivingVoices
DefaultGroupName=Living Voices
DisableProgramGroupPage=yes
AllowNoIcons=yes
UninstallDisplayName=Living Voices
UninstallDisplayIcon={app}\living_voices.exe
UninstallDisplaySize=@SIZE_KB@
SetupIconFile=@ICON@
WizardStyle=modern
WizardImageFile=@WIZARD_LARGE@
WizardSmallImageFile=@WIZARD_SMALL@
WizardImageStretch=yes
WizardResizable=no
OutputDir=@OUTPUT@
OutputBaseFilename=@NAME@-setup
Compression=lzma2
SolidCompression=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
VersionInfoDescription=Living Voices installer
VersionInfoCompany=Living Voices

[Files]
Source: "@SOURCE@\living_voices.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "@SOURCE@\update.cmd"; DestDir: "{app}"; Flags: ignoreversion
Source: "@SOURCE@\engines\*"; DestDir: "{%USERPROFILE}\.living-voices\engines"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "@SOURCE@\provision\*"; DestDir: "{%USERPROFILE}\.living-voices\provision"; Flags: ignoreversion recursesubdirs createallsubdirs

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; GroupDescription: "Additional icons:"; Flags: unchecked

[Icons]
Name: "{group}\Living Voices"; Filename: "{app}\living_voices.exe"; Comment: "Local-first roleplay"
Name: "{group}\Uninstall Living Voices"; Filename: "{uninstallexe}"
Name: "{autodesktop}\Living Voices"; Filename: "{app}\living_voices.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\living_voices.exe"; Description: "Launch Living Voices"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
Type: filesandordirs; Name: "{%USERPROFILE}\.living-voices\engines"
Type: filesandordirs; Name: "{%USERPROFILE}\.living-voices\provision"

[Code]
var
  RemoveUserData: Boolean;

procedure InitializeUninstallProgressForm;
var
  Form: TSetupForm;
  Description: TNewStaticText;
  DataCheckBox: TNewCheckBox;
  ContinueButton: TNewButton;
begin
  RemoveUserData := False;

  if UninstallSilent then
    Exit;

#if VER >= EncodeVer(6, 6, 0)
  Form := CreateCustomForm(440, 190, False, True);
#else
  Form := CreateCustomForm;
  Form.ClientWidth := ScaleX(440);
  Form.ClientHeight := ScaleY(190);
#endif
  try
    Form.Caption := 'Uninstall Living Voices';

    Description := TNewStaticText.Create(Form);
    Description.Parent := Form;
    Description.Left := ScaleX(16);
    Description.Top := ScaleY(16);
    Description.Width := ScaleX(408);
    Description.Height := ScaleY(60);
    Description.WordWrap := True;
    Description.Caption := 'Living Voices keeps your stories, settings, downloaded models and generated images in ' + ExpandConstant('{userprofile}\.living-voices') + '. Delete that folder too, or keep it for a future install.';

    DataCheckBox := TNewCheckBox.Create(Form);
    DataCheckBox.Parent := Form;
    DataCheckBox.Left := ScaleX(16);
    DataCheckBox.Top := ScaleY(88);
    DataCheckBox.Width := ScaleX(408);
    DataCheckBox.Height := ScaleY(32);
    DataCheckBox.Caption := 'Also delete all Living Voices data and engines';
    DataCheckBox.Checked := False;

    ContinueButton := TNewButton.Create(Form);
    ContinueButton.Parent := Form;
    ContinueButton.Caption := 'Continue';
    ContinueButton.ModalResult := mrOk;
    ContinueButton.Default := True;
    ContinueButton.Width := Form.CalculateButtonWidth([ContinueButton.Caption]);
    ContinueButton.Height := ScaleY(23);
    ContinueButton.Left := Form.ClientWidth - ContinueButton.Width - ScaleX(16);
    ContinueButton.Top := Form.ClientHeight - ScaleY(23 + 16);

    Form.ShowModal();
    RemoveUserData := DataCheckBox.Checked;
  finally
    Form.Free();
  end;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if (CurUninstallStep = usUninstall) and RemoveUserData then
    DelTree(ExpandConstant('{userprofile}\.living-voices'), True, True, True);
end;
"#;

const NSIS_TEMPLATE: &str = r#"Unicode true
SetCompressor /SOLID lzma
Name "Living Voices"
OutFile "@OUTPUT@"
InstallDir "$LOCALAPPDATA\Programs\LivingVoices"
RequestExecutionLevel user
BrandingText "Living Voices @VERSION@"
ShowInstDetails show
ShowUninstDetails show
@VERSION_KEYS@

!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\LivingVoices"

!define MUI_ICON "@ICON@"
!define MUI_UNICON "@ICON@"
!define MUI_ABORTWARNING
!define MUI_WELCOMEFINISHPAGE_BITMAP "@WIZARD_LARGE@"
!define MUI_UNWELCOMEFINISHPAGE_BITMAP "@WIZARD_LARGE@"
!define MUI_HEADERIMAGE
!define MUI_HEADERIMAGE_RIGHT
!define MUI_HEADERIMAGE_BITMAP "@HEADER@"
!define MUI_WELCOMEPAGE_TITLE "Living Voices"
!define MUI_WELCOMEPAGE_TEXT "Roleplay with characters that remember, running entirely on this machine.$\r$\n$\r$\nThe app goes in your user folder; the engines and your stories stay under your profile, so nothing here needs an administrator.$\r$\n$\r$\nClick Next to continue."
!define MUI_FINISHPAGE_RUN "$INSTDIR\living_voices.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Start Living Voices"
!define MUI_FINISHPAGE_TEXT "Living Voices is installed.$\r$\n$\r$\nThe language models download on first run, so leave room for a few GB.$\r$\n$\r$\nYour stories and engines live in $PROFILE\.living-voices."

!include "MUI2.nsh"
!include "WinMessages.nsh"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_COMPONENTS
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Section "Living Voices" SecApp
  FindWindow $0 "" "Living Voices"
  IfErrors app_not_running
  SendMessage $0 ${WM_CLOSE} 0 0
  Sleep 1500
  app_not_running:

  SetOutPath "$INSTDIR"
  File "@SOURCE@\living_voices.exe"
  File "@SOURCE@\update.cmd"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  CreateDirectory "$SMPROGRAMS\Living Voices"
  CreateShortcut "$SMPROGRAMS\Living Voices\Living Voices.lnk" "$INSTDIR\living_voices.exe"

  WriteRegStr HKCU "Software\Living Voices" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "Living Voices"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\living_voices.exe"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "@VERSION@"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "Publisher" "Living Voices"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "URLInfoAbout" "@PROJECT_URL@"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "HelpLink" "@PROJECT_URL@/issues"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" "$INSTDIR\uninstall.exe"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "QuietUninstallString" "$INSTDIR\uninstall.exe /S"
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "EstimatedSize" @SIZE_KB@
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1
SectionEnd

Section "Engines" SecEngines
  SetOutPath "$PROFILE\.living-voices\engines"
  File /r "@SOURCE@\engines\*"
  SetOutPath "$PROFILE\.living-voices\provision"
  File /r "@SOURCE@\provision\*"
SectionEnd

Section "-Uninstall"
  ; the app keeps its own exe and the engine files open, so close it first
  FindWindow $0 "" "Living Voices"
  IfErrors app_closed
  SendMessage $0 ${WM_CLOSE} 0 0
  Sleep 1500
  app_closed:

  Delete /REBOOTOK "$INSTDIR\living_voices.exe"
  Delete "$INSTDIR\update.cmd"
  Delete "$INSTDIR\uninstall.exe"
  RMDir /REBOOTOK "$INSTDIR"
  Delete "$SMPROGRAMS\Living Voices\Living Voices.lnk"
  RMDir "$SMPROGRAMS\Living Voices"
  DeleteRegKey HKCU "Software\Living Voices"
  DeleteRegKey HKCU "${UNINSTALL_KEY}"

  ; the database, config and stored models are the user's; the engines come back with the installer
  RMDir /r /REBOOTOK "$PROFILE\.living-voices\engines"
  RMDir /r /REBOOTOK "$PROFILE\.living-voices\provision"
SectionEnd

Section /o "un.Also delete all Living Voices data and engines"
  RMDir /r /REBOOTOK "$PROFILE\.living-voices"
SectionEnd
"#;

pub fn inno_script(tree: &Path) -> String {
    let branding = branding();

    INNO_TEMPLATE
        .replace("@VERSION@", &super::version())
        .replace("@SOURCE@", &tree.display().to_string())
        .replace("@OUTPUT@", &super::dist_dir().display().to_string())
        .replace("@NAME@", &super::release_name())
        .replace("@APP_ID@", INNO_APP_ID)
        .replace("@PROJECT_URL@", PROJECT_URL)
        .replace("@SIZE_KB@", &payload_size_kb(tree).to_string())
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
        .replace("@PROJECT_URL@", PROJECT_URL)
        .replace("@SIZE_KB@", &payload_size_kb(tree).to_string())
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
        "VIProductVersion \"{numeric}\"\nVIAddVersionKey \"ProductName\" \"Living Voices\"\nVIAddVersionKey \"FileDescription\" \"Living Voices installer\"\nVIAddVersionKey \"FileVersion\" \"{numeric}\"\nVIAddVersionKey \"ProductVersion\" \"{version}\"\nVIAddVersionKey \"LegalCopyright\" \"Living Voices\""
    )
}
