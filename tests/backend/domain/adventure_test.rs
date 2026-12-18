use chrono::Utc;
use living_voices::backend::domain::adventure::{Adventure, AdventureStatus};
use living_voices::backend::domain::character::{Character, CharacterStatus};
use living_voices::backend::domain::lora::Lora;
use living_voices::backend::domain::lore::Lore;
use living_voices::backend::domain::narrator::Narrator;
use uuid::Uuid;

fn new_adventure() -> Adventure {
    let now = Utc::now();
    Adventure::new(
        Uuid::new_v4(),
        "Tides of Glass",
        "A drowned city",
        Narrator::new(Uuid::new_v4(), Uuid::new_v4(), "NARRATOR", ""),
        "",
        Lore::new(Uuid::new_v4(), ""),
        AdventureStatus::Draft,
        now,
        now,
    )
}

fn adventure_with_character(name: &str) -> (Adventure, Character) {
    let mut adventure = new_adventure();
    let character = Character::new(
        Uuid::new_v4(),
        name.to_string(),
        "female".to_string(),
        adventure.id,
        "A diver",
        "",
        CharacterStatus::Present,
        false,
    );
    adventure.add_character(character.clone());
    (adventure, character)
}

#[test]
fn new_sets_title_description_and_empty_collections() {
    let adventure = new_adventure();

    assert_eq!(adventure.title, "Tides of Glass");
    assert_eq!(adventure.headline, "A drowned city");
    assert!(adventure.characters.is_empty());
    assert!(adventure.tags.is_empty());
    assert_eq!(adventure.lore.text, "");
}

#[test]
fn new_defaults_tone_to_empty() {
    let adventure = new_adventure();

    assert!(adventure.tone.is_empty());
}

#[test]
fn loras_collects_one_adapter_per_path_from_the_cast() {
    let mut adventure = new_adventure();

    let mut wren = Character::draft(adventure.id);
    wren.loras = vec![Lora::text("wren.gguf", 0.8)];
    let mut kael = Character::draft(adventure.id);
    kael.loras = vec![
        Lora::text("wren.gguf", 0.5),
        Lora::text("kael.gguf", 1.0),
        Lora::image("kael-image.safetensors", 1.0),
    ];

    adventure.add_character(wren);
    adventure.add_character(kael);

    let loras = adventure.loras();

    // Only text adapters feed the chat spawn; image adapters belong to ComfyUI.
    assert_eq!(loras.len(), 2);
    assert_eq!(loras[0].name, "wren.gguf");
    assert_eq!(loras[1].name, "kael.gguf");
}

#[test]
fn a_solo_adventure_feeds_its_companion_adapter_and_leaves_the_image_one_home() {
    // Given the player beside one companion who carries both kinds of adapter
    let mut adventure = new_adventure();
    let mut mira = Character::draft(adventure.id);
    mira.name = "Mira".to_string();
    mira.loras = vec![
        Lora::text("sarcasm.gguf", 0.4),
        Lora::image("mira-look.safetensors", 1.0),
    ];
    adventure.add_character(mira);
    adventure.add_character(Character::new(
        Uuid::new_v4(),
        "You".to_string(),
        "female".to_string(),
        adventure.id,
        "A diver",
        "",
        CharacterStatus::Present,
        true,
    ));

    // When the 1:1 adventure is read for what the chat engine must load
    let solo = adventure.solo_companion().is_some();
    let loras = adventure.loras();

    // Then the companion's text adapter comes at its saved scale, image stays with ComfyUI
    assert!(solo, "one companion is a solo adventure");
    assert_eq!(loras.len(), 1);
    assert_eq!(loras[0].name, "sarcasm.gguf");
    assert_eq!(loras[0].scale, 0.4);
}

#[test]
fn status_round_trips_through_its_string_form() {
    for status in [
        AdventureStatus::Draft,
        AdventureStatus::Private,
        AdventureStatus::Public,
    ] {
        assert_eq!(AdventureStatus::from_str(status.as_str()), status);
    }
}

#[test]
fn status_defaults_to_draft_for_unknown_values() {
    assert_eq!(
        AdventureStatus::from_str("nonsense"),
        AdventureStatus::Draft
    );
    assert_eq!(AdventureStatus::default(), AdventureStatus::Draft);
}

#[test]
fn new_stamps_matching_timestamps() {
    let adventure = new_adventure();

    assert_eq!(adventure.created_at, adventure.updated_at);
}

#[test]
fn new_generates_unique_ids() {
    let first = new_adventure();
    let second = new_adventure();

    assert_ne!(first.id, second.id);
}

#[test]
fn add_tags_appends_to_existing_tags() {
    let mut adventure = new_adventure();
    adventure.add_tags(vec!["coastal".to_string()]);
    adventure.add_tags(vec!["mystery".to_string(), "tragedy".to_string()]);

    assert_eq!(adventure.tags, vec!["coastal", "mystery", "tragedy"]);
}

#[test]
fn find_character_returns_matching_character() {
    // Given an adventure holding a character named "Mira"
    let (adventure, mira) = adventure_with_character("Mira");

    // When looking the character up by name
    let found = adventure.find_character(mira.id);

    // Then the stored character is returned
    assert!(found.is_some());
    assert_eq!(found.expect("found").id, mira.id);
}

#[test]
fn find_character_returns_none_for_unknown_name() {
    // Given an adventure holding a character named "Mira"
    let (adventure, _mira) = adventure_with_character("Mira");

    // When looking up a name that is not in the cast
    // Then nothing is returned
    assert!(adventure.find_character(Uuid::new_v4()).is_none());
}

#[test]
fn active_characters_returns_only_present_names() {
    // Given an adventure with three cast members and the player
    let mut adventure = new_adventure();
    for (name, is_player) in [
        ("Mira", false),
        ("Kael", false),
        ("Otho", false),
        ("You", true),
    ] {
        let character = Character::new(
            Uuid::new_v4(),
            name.to_string(),
            "female".to_string(),
            adventure.id,
            "A diver",
            "",
            CharacterStatus::Present,
            is_player,
        );
        adventure.add_character(character);
    }

    // When filtering to three present names, the player's own among them
    let present = vec!["Mira".to_string(), "Otho".to_string(), "You".to_string()];
    let active = adventure.active_characters(&present);

    // Then only the present cast members come back, never the player
    let names: Vec<&str> = active.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, vec!["Mira", "Otho"]);
}

#[test]
fn active_characters_ignores_names_not_in_the_cast() {
    // Given an adventure with one cast member
    let (adventure, _mira) = adventure_with_character("Mira");

    // When a present name is not in the cast
    let active = adventure.active_characters(&["Ghost".to_string()]);

    // Then no character is returned
    assert!(active.is_empty());
}

#[test]
fn solo_companion_counts_neither_the_player_nor_an_unfilled_draft() {
    // Given an adventure whose only cast member sits beside the player
    let (mut adventure, mira) = adventure_with_character("Mira");
    adventure.add_character(Character::new(
        Uuid::new_v4(),
        "You".to_string(),
        "female".to_string(),
        adventure.id,
        "A diver",
        "",
        CharacterStatus::Present,
        true,
    ));

    // When the cast is read for a second voice
    let companion = adventure.solo_companion();

    // Then the player is not one, and the one companion is
    assert_eq!(companion.map(|only| only.id), Some(mira.id));

    // And a draft whose name was never typed in does not count
    let mut draft = new_adventure();
    draft.add_character(Character::draft(draft.id));
    assert!(draft.solo_companion().is_none());

    // And a second companion ends solo mode
    let mut pair = adventure.clone();
    pair.add_character(Character::new(
        Uuid::new_v4(),
        "Kael".to_string(),
        "male".to_string(),
        pair.id,
        "A ferryman",
        "",
        CharacterStatus::Present,
        false,
    ));
    assert!(pair.solo_companion().is_none());
}

#[test]
fn message_from_reply_builds_a_character_say_when_replier_is_in_the_cast() {
    // Given an adventure whose cast includes "Mira"
    let (adventure, mira) = adventure_with_character("Mira");

    // When building a reply message attributed to "Mira"
    let message = adventure
        .message_from_reply("Mira", "The tide is turning.")
        .expect("reply has a body");

    // Then it is attributed to that character, carrying the character id and no narrator id
    assert_eq!(message.adventure_id, adventure.id);
    assert_eq!(message.character_id, Some(mira.id));
    assert!(message.narrator_id.is_none());
    assert_eq!(adventure.speaker_name(&message), "Mira");
    assert_eq!(message.text, "The tide is turning.");
    assert!(!message.ooc);
}

#[test]
fn speaker_name_follows_a_character_rename() {
    // Given a message spoken by "Mira"
    let (mut adventure, mira) = adventure_with_character("Mira");
    let message = adventure
        .message_from_reply("Mira", "The tide is turning.")
        .expect("reply has a body");

    // When the character is renamed after the message was written
    if let Some(character) = adventure.characters.iter_mut().find(|c| c.id == mira.id) {
        character.name = "Mira Vale".to_string();
    }

    // Then the stored message speaks under the new name
    assert_eq!(adventure.speaker_name(&message), "Mira Vale");
}

#[test]
fn message_from_reply_falls_through_to_the_narrator_for_an_unknown_replier() {
    // Given an adventure whose cast does not include "Ghost"
    let (adventure, _mira) = adventure_with_character("Mira");

    // When building a reply message attributed to a name outside the cast
    let message = adventure
        .message_from_reply("Ghost", "The city holds its breath.")
        .expect("reply has a body");

    // Then it is spoken by the narrator, carrying the narrator id and no character id
    assert!(message.character_id.is_none());
    assert_eq!(message.narrator_id, Some(adventure.narrator.id));
    assert_eq!(adventure.speaker_name(&message), "NARRATOR");
    assert_eq!(message.text, "The city holds its breath.");
}

#[test]
fn message_from_reply_strips_a_character_header_before_matching() {
    // Given an adventure whose cast includes "Mira"
    let (adventure, mira) = adventure_with_character("Mira");

    // When the replier arrives wrapped in the model's header noise
    let message = adventure
        .message_from_reply("[CHARACTER] Mira", "The tide is turning.")
        .expect("reply has a body");

    // Then it still resolves to the character rather than collapsing to the narrator
    assert_eq!(message.character_id, Some(mira.id));
    assert!(message.narrator_id.is_none());
    assert_eq!(adventure.speaker_name(&message), "Mira");
}

#[test]
fn message_from_reply_drops_the_speaker_name_echoed_into_the_body() {
    // Given a cast with "Mira"
    let (adventure, _mira) = adventure_with_character("Mira");

    // When the model echoes the speaker into the reply body
    let message = adventure
        .message_from_reply("Mira", "Mira: The tide is turning.")
        .expect("reply has a body");

    // Then only the body survives; the speaker is resolved from the character id
    assert_eq!(message.text, "The tide is turning.");
    assert_eq!(adventure.speaker_name(&message), "Mira");
}

#[test]
fn message_from_reply_rejects_a_reply_that_has_no_body() {
    // Given a cast with "Mira"
    let (adventure, _mira) = adventure_with_character("Mira");

    // When the model answers with whitespace or only the speaker echo
    let whitespace = adventure.message_from_reply("Mira", "   ");
    let speaker_echo = adventure.message_from_reply("Mira", "Mira:");
    let empty_narration = adventure.message_from_reply("NARRATOR", "");

    // Then no message is produced for any of them
    assert!(whitespace.is_none());
    assert!(speaker_echo.is_none());
    assert!(empty_narration.is_none());
}

#[test]
fn message_from_reply_keeps_a_colon_that_is_not_the_speaker_name() {
    let (adventure, _mira) = adventure_with_character("Mira");

    // A line that merely contains a colon is left untouched
    let message = adventure
        .message_from_reply("Mira", "Note: the map is wrong.")
        .expect("reply has a body");

    assert_eq!(message.text, "Note: the map is wrong.");
}

#[test]
fn message_from_reply_drops_the_narrator_name_echoed_into_the_body() {
    let (adventure, _mira) = adventure_with_character("Mira");

    let message = adventure
        .message_from_reply("NARRATOR", "NARRATOR: A horn sounds.")
        .expect("reply has a body");

    assert_eq!(message.text, "A horn sounds.");
    assert_eq!(adventure.speaker_name(&message), "NARRATOR");
}

#[test]
fn player_name_returns_the_is_player_characters_name() {
    let mut adventure = new_adventure();
    let player = Character::new(
        Uuid::new_v4(),
        "You".to_string(),
        "female".to_string(),
        adventure.id,
        "the player",
        "",
        CharacterStatus::Present,
        true,
    );
    adventure.add_character(player);

    assert_eq!(adventure.player_name(), Some("You"));
}

#[test]
fn spoken_by_player_tells_the_players_own_lines_from_every_other() {
    // Given a cast of one companion beside the player
    let (mut adventure, mira) = adventure_with_character("Mira");
    let player = Character::new(
        Uuid::new_v4(),
        "You".to_string(),
        "female".to_string(),
        adventure.id,
        "the player",
        "",
        CharacterStatus::Present,
        true,
    );
    adventure.add_character(player.clone());

    // When each voice is read back
    let mine = adventure
        .message_from_reply("You", "I take the lantern.")
        .expect("reply has a body");
    let theirs = adventure
        .message_from_reply("Mira", "Not that one.")
        .expect("reply has a body");
    let world = adventure
        .message_from_reply("NARRATOR", "The steps give way.")
        .expect("reply has a body");

    // Then only the player's own line is theirs
    assert!(adventure.spoken_by_player(&mine));
    assert!(!adventure.spoken_by_player(&theirs));
    assert!(!adventure.spoken_by_player(&world));
    assert_eq!(mine.character_id, Some(player.id));
    assert_eq!(theirs.character_id, Some(mira.id));
}

#[test]
fn message_from_reply_strips_a_trailing_target_qualifier() {
    let (adventure, mira) = adventure_with_character("Mira");

    let message = adventure
        .message_from_reply("[CHARACTER] Mira | target: Kael", "Over here.")
        .expect("reply has a body");

    assert_eq!(message.character_id, Some(mira.id));
    assert_eq!(adventure.speaker_name(&message), "Mira");
}

#[test]
fn message_from_reply_matches_a_character_case_insensitively() {
    let (adventure, mira) = adventure_with_character("Mira");

    let message = adventure
        .message_from_reply("  mira  ", "The gate is shut.")
        .expect("reply has a body");

    assert_eq!(message.character_id, Some(mira.id));
    assert_eq!(adventure.speaker_name(&message), "Mira");
}

#[test]
fn message_from_reply_routes_an_explicit_narrator_header_to_the_narrator() {
    // Given an adventure whose cast includes "Mira"
    let (adventure, _mira) = adventure_with_character("Mira");

    // When the reply is explicitly the narrator's
    let message = adventure
        .message_from_reply("[NARRATOR]", "Torches flare along the wall.")
        .expect("reply has a body");

    // Then it is attributed to the narrator
    assert!(message.character_id.is_none());
    assert_eq!(message.narrator_id, Some(adventure.narrator.id));
    assert_eq!(adventure.speaker_name(&message), "NARRATOR");
}

#[test]
fn message_from_reply_routes_a_bare_narrator_name_to_the_narrator() {
    let (adventure, _mira) = adventure_with_character("Mira");

    let message = adventure
        .message_from_reply("NARRATOR", "The sea keeps its own ledger.")
        .expect("reply has a body");

    assert!(message.character_id.is_none());
    assert_eq!(message.narrator_id, Some(adventure.narrator.id));
}
