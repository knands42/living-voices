use chrono::Utc;
use fixtures::*;
use living_voices::backend::application::gallery::adventure_gallery::AdventureGallery;
use living_voices::backend::domain::adventure::{Adventure, AdventureStatus};
use living_voices::backend::domain::lore::Lore;
use living_voices::backend::domain::narrator::Narrator;
use uuid::Uuid;

#[test]
fn the_gallery_lists_presentation_then_scenes_in_shot_order() {
    // given an adventure with shots numbered past nine, two scenes, and a non-image
    let root = root();
    let adventure = adventure();
    let gallery = AdventureGallery::new(&root);
    let adventure_dir = root.join("adventures/salt_ash");
    let presentation_dir = adventure_dir.join("presentation");
    let cellar_dir = adventure_dir.join("locations/cellar");
    let attic_dir = adventure_dir.join("locations/attic");
    for dir in [&presentation_dir, &cellar_dir, &attic_dir] {
        std::fs::create_dir_all(dir).expect("create gallery dir");
    }
    std::fs::write(presentation_dir.join("presentation_10.png"), b"cover").expect("write cover");
    std::fs::write(presentation_dir.join("presentation_2.png"), b"later").expect("write later");
    std::fs::write(presentation_dir.join("presentation_0.png"), b"first").expect("write first");
    std::fs::write(presentation_dir.join("notes.txt"), b"ignored").expect("write notes");
    std::fs::write(cellar_dir.join("cellar_2.png"), b"cellar later").expect("write cellar");
    std::fs::write(cellar_dir.join("cellar_0.png"), b"cellar first").expect("write cellar");
    std::fs::write(attic_dir.join("attic_0.png"), b"attic").expect("write attic");

    // when
    let presentation = gallery.all_presentation_images(&adventure.title);
    let locations = gallery.all_location_images(&adventure);
    let everything = gallery.expose_all_gallery(&adventure);

    // then presentation is numeric, the cover is shot zero, and scenes come name-ordered
    assert_eq!(
        presentation,
        vec![
            presentation_dir.join("presentation_0.png"),
            presentation_dir.join("presentation_2.png"),
            presentation_dir.join("presentation_10.png"),
        ]
    );
    assert_eq!(
        gallery.presentation_image(&adventure.title),
        Some(presentation_dir.join("presentation_0.png"))
    );
    assert_eq!(
        locations,
        vec![
            attic_dir.join("attic_0.png"),
            cellar_dir.join("cellar_0.png"),
            cellar_dir.join("cellar_2.png"),
        ]
    );

    let mut expected = presentation.clone();
    expected.extend(locations);
    assert_eq!(everything, expected);

    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn an_adventure_without_images_lists_nothing() {
    // given an adventure that has never been drawn
    let root = root();
    let adventure = adventure();
    let gallery = AdventureGallery::new(&root);

    // when
    let presentation = gallery.all_presentation_images(&adventure.title);
    let locations = gallery.all_location_images(&adventure);
    let cover = gallery.presentation_image(&adventure.title);

    // then
    assert!(presentation.is_empty());
    assert!(locations.is_empty());
    assert_eq!(cover, None);

    let _ = std::fs::remove_dir_all(root);
}

mod fixtures {
    use super::*;

    pub(super) fn adventure() -> Adventure {
        let id = Uuid::new_v4();

        Adventure::new(
            id,
            "Salt & Ash",
            "A drowned city",
            Narrator::new(Uuid::new_v4(), id, "The Keeper", "hushed"),
            "tense",
            Lore::new(Uuid::new_v4(), ""),
            AdventureStatus::Draft,
            Utc::now(),
            Utc::now(),
        )
    }

    pub(super) fn root() -> std::path::PathBuf {
        std::env::temp_dir().join(format!("living_voices_gallery_{}", Uuid::new_v4()))
    }
}
