// the uninstall identity: it must not change between versions or installs stack up
const INNO_APP_ID: &str = "{{8B9C1F2E-7D3A-4A6B-9E5C-0F1D2A3B4C5D}";

// Inno treats `{...}` as a constant, which is why INNO_APP_ID is already `{{...}`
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

pub fn inno_script(tree: &std::path::Path) -> String {
    INNO_TEMPLATE
        .replace("@VERSION@", &super::version())
        .replace("@SOURCE@", &tree.display().to_string())
        .replace("@OUTPUT@", &super::dist_dir().display().to_string())
        .replace("@NAME@", &super::release_name())
        .replace("@APP_ID@", INNO_APP_ID)
}

pub fn nsis_script(tree: &std::path::Path) -> String {
    NSIS_TEMPLATE
        .replace("@VERSION@", &super::version())
        .replace("@SOURCE@", &tree.display().to_string())
        .replace("@OUTPUT@", &super::setup_path().display().to_string())
}
