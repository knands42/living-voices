use uuid::Uuid;

use living_voices::backend::application::port::memory_port::DistilledState;

mod into_state {
    use super::fixtures::*;
    use super::*;

    #[test]
    fn drops_the_player_from_characters_present() {
        // given: a distilled state naming the player among the present characters
        let distilled = distilled_with_present(&["You", "Mira", "Kael"]);

        // when: it becomes the live state
        let state = distilled.into_state(Uuid::new_v4(), Some("You"));

        // then: the player is gone and everyone else stays in order
        assert_eq!(
            state.characters_present,
            vec!["Mira".to_string(), "Kael".to_string()]
        );
    }

    #[test]
    fn drops_the_player_case_insensitively() {
        // given: the model wrote the player's name in lower case
        let distilled = distilled_with_present(&["you", "Mira"]);

        // when: it becomes the live state
        let state = distilled.into_state(Uuid::new_v4(), Some("You"));

        // then: the name still matches the player and is dropped
        assert_eq!(state.characters_present, vec!["Mira".to_string()]);
    }

    #[test]
    fn keeps_everyone_when_there_is_no_player() {
        // given: a distilled state and no player name to filter on
        let distilled = distilled_with_present(&["Mira", "Kael"]);

        // when: it becomes the live state
        let state = distilled.into_state(Uuid::new_v4(), None);

        // then: every name survives
        assert_eq!(
            state.characters_present,
            vec!["Mira".to_string(), "Kael".to_string()]
        );
    }
}

mod fixtures {
    use super::*;

    pub(super) fn distilled_with_present(names: &[&str]) -> DistilledState {
        DistilledState {
            characters_present: names.iter().map(|n| n.to_string()).collect(),
            ..Default::default()
        }
    }
}
