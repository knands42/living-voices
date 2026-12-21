use std::fs;
use std::path::PathBuf;

use living_voices::provision::manifest::engine_store::{Component, EngineStore};
use serde_json::json;

fn scratch(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "living_voices_store_{name}_{}",
        uuid::Uuid::new_v4()
    ))
}

#[test]
fn missing_manifest_falls_back_to_build_targets_and_is_written_once() {
    // given an empty root
    let root = scratch("initialise");
    let store = EngineStore::new(&root);

    // when resolving before any manifest exists
    assert_eq!(
        store.active_id(Component::Text),
        Component::Text.target_id()
    );
    assert_eq!(
        store.component_dir(Component::Text),
        root.join("engines")
            .join("text")
            .join(Component::Text.target_id())
    );

    // when initialized
    store.ensure_initialized().expect("write manifest");

    // then both components are recorded and the file parses
    let manifest = store.manifest_path();
    assert!(manifest.is_file());
    let installed: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&manifest).expect("read manifest"))
            .expect("parse manifest");
    assert_eq!(
        installed["components"]
            .as_object()
            .expect("components")
            .len(),
        2
    );
    assert_eq!(
        installed["components"]["text"]["id"],
        json!(Component::Text.target_id())
    );
    assert_eq!(
        installed["components"]["media"]["id"],
        json!(Component::Media.target_id())
    );

    // when a manifest left by an older build pins stale engine ids
    let stale = json!({
        "components": {
            "text": { "id": "llama-old" },
            "media": { "id": "comfyui-old" }
        }
    });
    fs::write(
        &store.manifest_path(),
        serde_json::to_string_pretty(&stale).expect("encode stale"),
    )
    .expect("write stale manifest");
    store.ensure_initialized().expect("reconcile manifest");

    // then both components move to this build's targets
    assert_eq!(
        store.active_id(Component::Text),
        Component::Text.target_id()
    );
    assert_eq!(
        store.active_id(Component::Media),
        Component::Media.target_id()
    );

    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn activating_a_component_switches_the_resolved_directory() {
    // given a store with the target active
    let root = scratch("activate");
    let store = EngineStore::new(&root);
    store
        .activate(Component::Text, "llama-next")
        .expect("activate");

    // then the manifest points at the new id and paths follow it
    assert_eq!(store.active_id(Component::Text), "llama-next");
    assert_eq!(
        store.component_dir(Component::Text),
        root.join("engines/text/llama-next")
    );

    std::fs::remove_dir_all(&root).ok();
}
