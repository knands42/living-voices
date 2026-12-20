use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::thread::JoinHandle;

use living_voices::config::runtime_paths::RuntimePaths;
use living_voices::provision::manifest::engine_store::Component;
use living_voices::provision::manifest::release_manifest::ReleaseManifest;
use living_voices::provision::manifest::{Change, UpdateCoordinator};

fn serve(manifest: &ReleaseManifest) -> (String, JoinHandle<()>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind local server");
    let addr = listener.local_addr().expect("local address");
    let body = serde_json::to_vec(manifest).expect("encode manifest");

    let handle = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept request");
        let mut request = [0u8; 2048];
        let _ = stream.read(&mut request);
        let head = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        stream.write_all(head.as_bytes()).expect("write head");
        stream.write_all(&body).expect("write body");
        stream.flush().expect("flush response");
    });

    (format!("http://{addr}/release-manifest.json"), handle)
}

fn setup(remote: &ReleaseManifest) -> (UpdateCoordinator, RuntimePaths, PathBuf, JoinHandle<()>) {
    let root = std::env::temp_dir().join(format!("living_voices_update_{}", uuid::Uuid::new_v4()));
    let paths = RuntimePaths::at(&root);
    let (url, server) = serve(remote);
    (
        UpdateCoordinator::with_manifest_url(paths.clone(), url),
        paths,
        root,
        server,
    )
}

fn finish(root: PathBuf, server: JoinHandle<()>) {
    server.join().expect("server thread");
    std::fs::remove_dir_all(root).ok();
}

#[tokio::test]
async fn current_manifest_reports_no_update() {
    let remote = ReleaseManifest::current();
    let (coordinator, _paths, root, server) = setup(&remote);

    let result = coordinator
        .check_for_update()
        .await
        .expect("check for update");

    assert_eq!(result, None);
    finish(root, server);
}

#[tokio::test]
async fn differing_app_schema_and_engines_are_classified_separately() {
    let mut app_only = ReleaseManifest::current();
    app_only.app.version = "0.2.0".to_string();
    let (coordinator, _paths, root, server) = setup(&app_only);
    let update = coordinator
        .check_for_update()
        .await
        .expect("check")
        .expect("app update");
    assert_eq!(update.changes(), vec![Change::App]);
    assert!(!update.needs_backup());
    finish(root, server);

    let mut schema = ReleaseManifest::current();
    schema.app.schema_version += 1;
    let (coordinator, _paths, root, server) = setup(&schema);
    let update = coordinator
        .check_for_update()
        .await
        .expect("check")
        .expect("schema update");
    assert_eq!(update.changes(), vec![Change::Schema]);
    assert!(update.needs_backup());
    finish(root, server);

    let mut engines = ReleaseManifest::current();
    engines.engines.text.id = "llama-next".to_string();
    engines.engines.media.id = "comfyui-next".to_string();
    let (coordinator, _paths, root, server) = setup(&engines);
    let update = coordinator
        .check_for_update()
        .await
        .expect("check")
        .expect("engine update");
    assert_eq!(
        update.changes(),
        vec![Change::TextEngine, Change::MediaEngine]
    );
    assert!(!update.needs_backup());
    finish(root, server);
}

#[tokio::test]
async fn active_engine_record_is_compared_not_the_build_target() {
    let mut remote = ReleaseManifest::current();
    remote.engines.text.id = "llama-next".to_string();
    let (coordinator, paths, root, server) = setup(&remote);
    paths
        .engine_store()
        .activate(Component::Text, "llama-next")
        .expect("activate");

    assert!(
        coordinator
            .check_for_update()
            .await
            .expect("check")
            .is_none(),
        "a newer installed engine matches the remote id"
    );
    finish(root, server);

    remote.engines.text.id = "llama-newer".to_string();
    let (coordinator, paths, root, server) = setup(&remote);
    paths
        .engine_store()
        .activate(Component::Text, "llama-next")
        .expect("activate");
    let update = coordinator
        .check_for_update()
        .await
        .expect("check")
        .expect("remote newer");
    assert!(update.text_engine_changed);
    finish(root, server);
}
