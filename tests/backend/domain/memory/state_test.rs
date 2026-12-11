use uuid::Uuid;

use living_voices::backend::domain::memory::{CharacterCondition, State};

#[test]
fn state_new_starts_empty() {
    let adv = Uuid::new_v4();
    let state = State::new(Uuid::new_v4(), adv);
    assert_ne!(state.id, Uuid::nil());
    assert_eq!(state.adventure_id, adv);
    assert_eq!(state.day, String::from("unknown"));
    assert_eq!(state.place, String::from("unknown"));
    assert_eq!(state.place_description, String::from("unknown"));
    assert!(state.characters_present.is_empty());
    assert!(state.open_threads.is_empty());
    assert!(state.character_conditions.is_empty());
    assert!(State::new(Uuid::new_v4(), adv).render().is_some());
}

#[test]
fn state_builders_set_every_field() {
    let state = State::new(Uuid::new_v4(), Uuid::new_v4())
        .with_day("Day 3".to_string())
        .with_place("the vault".to_string())
        .with_place_description("damp stone and a burnt-out lamp".to_string())
        .with_characters_present(vec!["Mira".to_string()])
        .with_open_threads(vec!["the sealed door".to_string()])
        .with_character_conditions(vec![CharacterCondition::new("Mira", "exhausted")]);

    assert_eq!(state.day, "Day 3");
    assert_eq!(state.place, "the vault");
    assert_eq!(state.place_description, "damp stone and a burnt-out lamp");
    assert_eq!(state.characters_present, vec!["Mira".to_string()]);
    assert_eq!(state.open_threads, vec!["the sealed door".to_string()]);
    assert_eq!(
        state.character_conditions,
        vec![CharacterCondition::new("Mira", "exhausted")]
    );
}

#[test]
fn state_render_lists_set_fields() {
    let mut state = State::new(Uuid::new_v4(), Uuid::new_v4());
    state.day = "Day 2, dusk".to_string();
    state.place = "cave mouth".to_string();
    state.place_description = "dark inside, the entrance only a smear of daylight".to_string();
    state.characters_present = vec!["kaelen".to_string(), "elara".to_string()];
    state.open_threads = vec!["crown trail".to_string()];
    state.character_conditions = vec![CharacterCondition::new("kaelen", "left arm, minor")];
    let rendered = state.render().expect("some output");
    assert!(rendered.starts_with("Current state:\n- "));
    assert!(rendered.contains("Day: Day 2, dusk"));
    assert!(rendered.contains("Place: cave mouth"));
    assert!(rendered.contains("Place detail: dark inside, the entrance only a smear of daylight"));
    assert!(rendered.contains("Present: kaelen, elara"));
    assert!(rendered.contains("Open threads: crown trail"));
    assert!(rendered.contains("Conditions: kaelen: left arm, minor"));
}
