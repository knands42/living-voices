use std::fs;
use std::path::PathBuf;

use living_voices::config::runtime_paths::RuntimePaths;
use living_voices::provision::comfy::layout::{
    COMFY_VERSION, comfy_bundle, comfy_bundle_name, media_engine_id,
};
use living_voices::provision::llama::layout::{
    llama_server_binary, llama_server_file_name, text_engine_id,
};
use living_voices::provision::manifest::{Component, ReleaseManifest};

fn scratch(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "living_voices_layout_{name}_{}",
        uuid::Uuid::new_v4()
    ))
}

#[test]
fn media_engine_id_is_pinned_without_the_host_os() {
    // given the release manifest every platform compares its engines against
    let manifest = ReleaseManifest::current();

    // when this build names its media engine
    let id = media_engine_id();

    // then it carries only the ComfyUI pin, so the manifest generator and every
    // platform agree on one id
    assert_eq!(id, format!("comfyui-{COMFY_VERSION}"));
    assert_eq!(manifest.engines.media.id, id);
}

#[test]
fn shipped_payload_is_read_until_an_installed_copy_wins() {
    // given a read-only payload laid out like the engine store and an empty home
    let root = scratch("root");
    let payload = scratch("payload");
    let paths = RuntimePaths::with_engine_payload(&root, &payload);

    let shipped_engine = payload
        .join("engines")
        .join("text")
        .join(text_engine_id())
        .join(llama_server_file_name());
    let shipped_bundle = payload.join("provision").join(comfy_bundle_name());
    fs::create_dir_all(shipped_engine.parent().expect("engine dir")).expect("engine dirs");
    fs::create_dir_all(shipped_bundle.parent().expect("bundle dir")).expect("bundle dirs");
    fs::write(&shipped_engine, b"engine").expect("shipped engine");
    fs::write(&shipped_bundle, b"bundle").expect("shipped bundle");

    // when nothing is installed in the home yet
    // then the text engine and media bundle resolve from the payload
    assert_eq!(llama_server_binary(&paths), shipped_engine);
    assert_eq!(comfy_bundle(&paths), shipped_bundle);

    // when an update installs a newer text engine into the home
    let installed_engine = root
        .join("engines")
        .join("text")
        .join("llama-next")
        .join(llama_server_file_name());
    fs::create_dir_all(installed_engine.parent().expect("install dir")).expect("install dirs");
    fs::write(&installed_engine, b"newer engine").expect("installed engine");
    paths
        .engine_store()
        .activate(Component::Text, "llama-next")
        .expect("activate");

    // then the installed copy wins over the shipped payload
    assert_eq!(llama_server_binary(&paths), installed_engine);

    fs::remove_dir_all(&root).ok();
    fs::remove_dir_all(&payload).ok();
}
