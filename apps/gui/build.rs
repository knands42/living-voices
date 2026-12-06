// The exe icon and version info are Windows resources, so this is the only
// build step in the workspace. Off Windows it does nothing.
#[cfg(windows)]
fn main() {
    let mut resource = winresource::WindowsResource::new();

    resource.set_icon("../../assets/living-voices.ico");
    resource.set("ProductName", "Living Voices");
    resource.set("FileDescription", "Living Voices");
    resource.set("CompanyName", "Living Voices");
    resource.set("LegalCopyright", "Living Voices");
    resource.set("OriginalFilename", "living_voices.exe");

    resource
        .compile()
        .expect("could not embed the windows resources");
}

#[cfg(not(windows))]
fn main() {}
