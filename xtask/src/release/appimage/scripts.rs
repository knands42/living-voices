use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

pub const APP_DIR: &str = "LivingVoices.AppDir";
/// The engine payload rides inside the image, so the AppImage alone can boot:
/// `LIVING_VOICES_ENGINES` below is where the app looks for it.
pub const PAYLOAD_DIR: &str = "usr/lib/living-voices";
pub const INSTALL_SCRIPT: &str = "install.sh";

pub fn appimage_name() -> String {
    format!("{}.AppImage", release_name())
}

pub fn release_name() -> String {
    format!(
        "LivingVoices-linux-x86_64{}",
        crate::release::variant_suffix()
    )
}

pub fn make_executable(path: &Path) -> Result<(), String> {
    let mut permissions = fs::metadata(path)
        .map_err(|err| format!("could not stat {}: {err}", path.display()))?
        .permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(path, permissions)
        .map_err(|err| format!("could not chmod {}: {err}", path.display()))
}

pub fn on_path(name: &str) -> Option<std::path::PathBuf> {
    std::env::var_os("PATH").and_then(|paths| {
        std::env::split_paths(&paths)
            .map(|directory| directory.join(name))
            .find(|candidate| candidate.is_file())
    })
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
export LIVING_VOICES_ENGINES=\"${LIVING_VOICES_ENGINES:-$APPDIR/usr/lib/living-voices}\"\n\
exec \"$APPDIR/usr/bin/living_voices\" \"$@\"\n";

pub fn desktop_entry() -> &'static str {
    DESKTOP_ENTRY
}

pub fn app_run() -> &'static str {
    APP_RUN
}

pub fn install_script() -> String {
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
