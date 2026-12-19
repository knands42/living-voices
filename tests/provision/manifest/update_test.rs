use std::path::PathBuf;

use living_voices::provision::manifest::engine_store::Component;
use living_voices::provision::manifest::release_manifest::ReleaseManifest;
use living_voices::provision::manifest::{Change, UpdateCoordinator};
use living_voices::workspace::RuntimePaths;

fn coordinator() -> (UpdateCoordinator, RuntimePaths, PathBuf) {
    let root = std::env::temp_dir().join(format!("living_voices_update_{}", uuid::Uuid::new_v4()));
    let paths = RuntimePaths::at(&root);
    (
        UpdateCoordinator::with_manifest_url(paths.clone(), "http://example.invalid/manifest.json"),
        paths,
        root,
    )
}

#[test]
fn current_manifest_reports_no_update() {
    let (coordinator, _paths, root) = coordinator();
    let remote = ReleaseManifest::current();

    assert_eq!(coordinator.compare(&remote), None);

    std::fs::remove_dir_all(root).ok();
}

#[test]
fn differing_app_schema_and_engines_are_classified_separately() {
    let (coordinator, _paths, root) = coordinator();

    let mut app_only = ReleaseManifest::current();
    app_only.app.version = "0.2.0".to_string();
    let update = coordinator.compare(&app_only).expect("app update");
    assert_eq!(update.changes(), vec![Change::App]);
    assert!(!update.needs_backup());

    let mut schema = ReleaseManifest::current();
    schema.app.schema_version += 1;
    let update = coordinator.compare(&schema).expect("schema update");
    assert_eq!(update.changes(), vec![Change::Schema]);
    assert!(update.needs_backup());

    let mut engines = ReleaseManifest::current();
    engines.engines.text.id = "llama-next".to_string();
    engines.engines.media.id = "comfyui-next".to_string();
    let update = coordinator.compare(&engines).expect("engine update");
    assert_eq!(
        update.changes(),
        vec![Change::TextEngine, Change::MediaEngine]
    );
    assert!(!update.needs_backup());

    std::fs::remove_dir_all(root).ok();
}

#[test]
fn active_engine_record_is_compared_not_the_build_target() {
    let (coordinator, paths, root) = coordinator();
    paths
        .engine_store()
        .activate(Component::Text, "llama-next")
        .expect("activate");

    let mut remote = ReleaseManifest::current();
    remote.engines.text.id = "llama-next".to_string();
    assert!(
        coordinator.compare(&remote).is_none(),
        "a newer installed engine matches the remote id"
    );

    remote.engines.text.id = "llama-newer".to_string();
    let update = coordinator.compare(&remote).expect("remote newer");
    assert!(update.text_engine_changed);

    std::fs::remove_dir_all(root).ok();
}
