use std::fs;
use std::path::PathBuf;

use living_voices::workspace::RuntimePaths;

fn scratch(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "living_voices_workspace_{name}_{}",
        uuid::Uuid::new_v4()
    ))
}

#[test]
fn legacy_engine_gallery_files_move_into_the_stable_output_directory() {
    // given art under an installed media engine's output, plus one colliding file already moved
    let root = scratch("gallery");
    let paths = RuntimePaths::at(&root);
    let source = paths
        .media_engine_dir()
        .join("output")
        .join("adventures")
        .join("the_ghost_light")
        .join("presentation");
    let target = paths
        .comfy_output_dir()
        .join("adventures")
        .join("the_ghost_light")
        .join("presentation");
    fs::create_dir_all(&source).expect("source dirs");
    fs::create_dir_all(&target).expect("target dirs");
    fs::write(source.join("presentation_0.png"), b"legacy art").expect("legacy art");
    fs::write(source.join("presentation_1.png"), b"legacy second").expect("legacy second");
    fs::write(target.join("presentation_0.png"), b"current art").expect("current art");

    // when the startup adoption runs
    paths.adopt_legacy_gallery().expect("adopt gallery");

    // then new files moved, the current file was kept, and rerunning is harmless
    assert_eq!(
        fs::read(target.join("presentation_0.png")).expect("read kept"),
        b"current art"
    );
    assert_eq!(
        fs::read(target.join("presentation_1.png")).expect("read moved"),
        b"legacy second"
    );
    assert!(!source.join("presentation_1.png").exists());
    paths.adopt_legacy_gallery().expect("rerun adoption");

    fs::remove_dir_all(&root).ok();
}
