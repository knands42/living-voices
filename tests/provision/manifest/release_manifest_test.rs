use std::fs;
use std::path::PathBuf;

use living_voices::provision::manifest::engine_store::Component;
use living_voices::provision::manifest::{MANIFEST_VERSION, ReleaseManifest};

fn scratch(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "living_voices_manifest_{name}_{}",
        uuid::Uuid::new_v4()
    ))
}

#[test]
fn scans_app_text_and_media_assets_into_one_manifest() {
    // given a release directory with one artifact of each kind
    let dir = scratch("scan");
    fs::create_dir_all(&dir).expect("create dir");
    for file in [
        "LivingVoices-linux-x86_64-default-vulkan.AppImage",
        "LivingVoices-windows-x86_64-vulkan-setup.exe",
        "llama-server-linux-x86_64-default-vulkan",
        "comfyui-v0.44.1-linux.tar.zst",
    ] {
        fs::write(dir.join(file), b"artifact").expect("write artifact");
    }

    // when collected
    let mut manifest = ReleaseManifest::current();
    manifest.collect_dir(&dir).expect("collect");

    // then app, text and media assets are all classified by filename
    assert_eq!(manifest.app.version, env!("CARGO_PKG_VERSION"));
    assert!(
        manifest
            .app
            .assets
            .contains_key("linux-x86_64-default-vulkan")
    );
    assert!(manifest.app.assets.contains_key("windows-x86_64-vulkan"));
    assert!(
        manifest
            .engines
            .text
            .assets
            .contains_key("linux-x86_64-default-vulkan")
    );
    assert_eq!(manifest.engines.media.id, Component::Media.target_id());
    assert!(manifest.engines.media.assets.contains_key("linux"));
    assert_eq!(manifest.manifest_version, MANIFEST_VERSION);

    // and the written manifest round-trips
    let path = manifest.write(&dir).expect("write manifest");
    let decoded: ReleaseManifest =
        serde_json::from_str(&fs::read_to_string(path).expect("read")).expect("parse");
    assert_eq!(decoded, manifest);

    fs::remove_dir_all(&dir).ok();
}

#[test]
fn ignores_checksums_and_unknown_files() {
    let dir = scratch("ignore");
    fs::create_dir_all(&dir).expect("create dir");
    fs::write(
        dir.join("LivingVoices-linux-x86_64.AppImage.sha256"),
        b"digest",
    )
    .expect("write");
    fs::write(dir.join("notes.txt"), b"hello").expect("write");

    let mut manifest = ReleaseManifest::current();
    manifest.collect_dir(&dir).expect("collect");

    assert!(manifest.app.assets.is_empty());
    assert!(manifest.engines.text.assets.is_empty());
    assert!(manifest.engines.media.assets.is_empty());

    fs::remove_dir_all(&dir).ok();
}
