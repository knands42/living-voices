use chrono::Utc;
use fixtures::*;
use living_voices::backend::application::gallery::character_gallery::CharacterGallery;
use living_voices::backend::domain::adventure::{Adventure, AdventureStatus};
use living_voices::backend::domain::character::{Character, CharacterStatus, ImageFraming};
use living_voices::backend::domain::lore::Lore;
use living_voices::backend::domain::narrator::Narrator;
use uuid::Uuid;

#[test]
fn prefix_numbers_the_first_shot_zero_and_counts_up_from_there() {
    // given a character directory with nothing in it yet
    let root = std::env::temp_dir().join(format!("living_voices_gallery_{}", Uuid::new_v4()));
    let adventure = adventure(Uuid::new_v4());
    let character = character(adventure.id);
    let gallery = CharacterGallery::new(&root);
    let dir = root.join("adventures/salt_ash/characters/mara_venn");
    std::fs::create_dir_all(&dir).expect("create gallery dir");

    // when the first portrait has not been made yet
    let first = gallery.prefix(&adventure.title, &character, ImageFraming::Portrait);

    // then it is shot zero, the next one counts up, and other framings start over
    assert_eq!(
        first,
        "adventures/salt_ash/characters/mara_venn/mara_venn_portrait_0"
    );

    std::fs::write(dir.join("mara_venn_portrait_0_00001_.png"), b"original").expect("write shot");

    assert_eq!(
        gallery.prefix(&adventure.title, &character, ImageFraming::Portrait),
        "adventures/salt_ash/characters/mara_venn/mara_venn_portrait_1"
    );
    assert_eq!(
        gallery.prefix(&adventure.title, &character, ImageFraming::FullBody),
        "adventures/salt_ash/characters/mara_venn/mara_venn_full_body_0"
    );

    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn latest_takes_the_highest_shot_number_the_prefix_produced() {
    // given two portraits and a pose, numbered past nine so text order would mislead
    let root = std::env::temp_dir().join(format!("living_voices_gallery_{}", Uuid::new_v4()));
    let adventure = adventure(Uuid::new_v4());
    let character = character(adventure.id);
    let gallery = CharacterGallery::new(&root);
    let dir = root.join("adventures/salt_ash/characters/mara_venn");
    std::fs::create_dir_all(&dir).expect("create gallery dir");
    std::fs::write(dir.join("mara_venn_portrait_2_00001_.png"), b"older").expect("write older");
    std::fs::write(dir.join("mara_venn_portrait_10_00001_.png"), b"newer").expect("write newer");
    std::fs::write(dir.join("mara_venn_pose_1_00001_.png"), b"pose").expect("write pose");

    // when
    let latest = gallery.latest(&adventure.title, &character, ImageFraming::Portrait);

    // then
    assert_eq!(latest, Some(dir.join("mara_venn_portrait_10_00001_.png")));

    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn latest_is_empty_until_the_shot_was_queued() {
    // given
    let root = std::env::temp_dir().join(format!("living_voices_gallery_{}", Uuid::new_v4()));
    let adventure = adventure(Uuid::new_v4());
    let character = character(adventure.id);
    let gallery = CharacterGallery::new(&root);

    // when
    let latest = gallery.latest(&adventure.title, &character, ImageFraming::Portrait);

    // then
    assert_eq!(latest, None);
}

#[test]
fn each_framing_is_its_own_ordered_list_and_the_full_gallery_opens_with_portraits() {
    // given a character drawn in every framing, numbered past nine, plus a stray file
    let root = std::env::temp_dir().join(format!("living_voices_gallery_{}", Uuid::new_v4()));
    let adventure = adventure(Uuid::new_v4());
    let character = character(adventure.id);
    let gallery = CharacterGallery::new(&root);
    let dir = root.join("adventures/salt_ash/characters/mara_venn");
    std::fs::create_dir_all(&dir).expect("create gallery dir");
    std::fs::write(dir.join("mara_venn_portrait_2_00001_.png"), b"later").expect("write portrait");
    std::fs::write(dir.join("mara_venn_portrait_10_00001_.png"), b"last").expect("write portrait");
    std::fs::write(dir.join("mara_venn_full_body_0_00001_.png"), b"body").expect("write body");
    std::fs::write(dir.join("mara_venn_pose_0_00001_.png"), b"pose").expect("write pose");
    std::fs::write(dir.join("mara_venn_pose_3_00001_.png"), b"later pose").expect("write pose");
    std::fs::write(dir.join("notes.txt"), b"ignored").expect("write notes");

    // when
    let portraits = gallery.all_portrait_images(&adventure.title, &character);
    let bodies = gallery.all_full_body_images(&adventure.title, &character);
    let poses = gallery.all_pose_images(&adventure.title, &character);
    let cast = gallery.gallery(&adventure.title, &character);
    let everything = gallery.expose_all_gallery(&adventure.title, &character);

    // then every framing lists only its own shots, in shot order
    assert_eq!(
        portraits,
        vec![
            dir.join("mara_venn_portrait_2_00001_.png"),
            dir.join("mara_venn_portrait_10_00001_.png"),
        ]
    );
    assert_eq!(bodies, vec![dir.join("mara_venn_full_body_0_00001_.png")]);
    assert_eq!(
        poses,
        vec![
            dir.join("mara_venn_pose_0_00001_.png"),
            dir.join("mara_venn_pose_3_00001_.png"),
        ]
    );

    // then the cast gallery is bodies then poses, and the full gallery puts the portraits first
    let mut expected_cast = bodies.clone();
    expected_cast.extend(poses.clone());
    assert_eq!(cast, expected_cast);

    let mut expected_everything = portraits.clone();
    expected_everything.extend(expected_cast);
    assert_eq!(everything, expected_everything);

    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_character_without_shots_lists_nothing() {
    // given a character that has never been drawn
    let root = std::env::temp_dir().join(format!("living_voices_gallery_{}", Uuid::new_v4()));
    let adventure = adventure(Uuid::new_v4());
    let character = character(adventure.id);
    let gallery = CharacterGallery::new(&root);

    // when
    let everything = gallery.expose_all_gallery(&adventure.title, &character);

    // then
    assert!(
        gallery
            .all_portrait_images(&adventure.title, &character)
            .is_empty()
    );
    assert!(
        gallery
            .all_full_body_images(&adventure.title, &character)
            .is_empty()
    );
    assert!(
        gallery
            .all_pose_images(&adventure.title, &character)
            .is_empty()
    );
    assert!(gallery.gallery(&adventure.title, &character).is_empty());
    assert!(everything.is_empty());
}

mod fixtures {
    use super::*;

    pub(super) fn adventure(id: Uuid) -> Adventure {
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

    pub(super) fn character(adventure_id: Uuid) -> Character {
        Character::new(
            Uuid::new_v4(),
            "Mara Venn".to_string(),
            "female".to_string(),
            adventure_id,
            "A tide-singer",
            "",
            CharacterStatus::Present,
            false,
        )
    }
}
