use uuid::Uuid;

use crate::backend::application::helper::{setup_db, start_adventure_with_default_cast};
use living_voices::backend::application::context::ContextBuilder;
use living_voices::backend::application::port::chat_port::{PromptTurn, Role};
use living_voices::backend::application::state::SharedState;
use living_voices::backend::domain::character::{Character, CharacterStatus, ImageFraming};
use living_voices::backend::domain::lora::Lora;
use living_voices::backend::domain::message::Message;

mod composition {
    use super::fixtures::*;
    use super::*;

    #[tokio::test]
    async fn body_prompt_hands_over_the_author_identity() {
        let (pool, _db) = setup_db().await;
        let state = SharedState::new();
        let adventure_manager = start_adventure_with_default_cast(&pool, &state).await;
        let adventure = adventure_manager
            .current_adventure()
            .expect("adventure to exist on the snapshot");
        let character = mara(adventure.id);

        let turns = ContextBuilder::build_current_body_prompt(&adventure, &character, vec![], &[])
            .expect("body prompt");
        let prompt = joined(&turns);

        assert!(turns[0].text.contains("## CHARACTER CURRENT BODY"));
        assert!(prompt.contains("Mara Venn"));
        assert!(prompt.contains("### Character Gender. female"));
        assert!(prompt.contains("Copper hair, grey eyes, a salt-stained coat"));
        // Identity never frames the shot: framing is decided when the image is asked for.
        assert!(!prompt.to_lowercase().contains("head-and-shoulders"));
    }

    #[tokio::test]
    async fn outfit_prompt_carries_the_scene_messages() {
        let (pool, _db) = setup_db().await;
        let state = SharedState::new();
        let adventure_manager = start_adventure_with_default_cast(&pool, &state).await;
        let adventure = adventure_manager
            .current_adventure()
            .expect("adventure to exist on the snapshot");
        let character = mara(adventure.id);
        let messages = vec![Message::new(
            adventure.id,
            Some(character.id),
            None,
            "*throws the soaked coat onto the fire*".to_string(),
            false,
        )];

        let turns =
            ContextBuilder::build_outfit_char_prompt(&adventure, &character, vec![], &messages)
                .expect("outfit prompt");
        let prompt = joined(&turns);

        assert!(turns[0].text.contains("## CHARACTER CURRENT OUTFIT"));
        assert!(prompt.contains("### Character Gender. female"));
        assert!(prompt.contains("*throws the soaked coat onto the fire*"));
        assert!(turns.iter().all(|turn| turn.role != Role::Assistant));
    }

    #[test]
    fn composed_prompt_stacks_the_layers_each_framing_carries() {
        let character = mara(Uuid::new_v4())
            .with_appearance_current_body("copper hair, grey eyes, a fresh scar over one eye")
            .with_appearance_current_outfit("oilskin coat two sizes too big");

        let pose =
            ContextBuilder::compose_character_image_prompt(&character, ImageFraming::FullBodyPose)
                .expect("composed prompt");

        // A pose has no framing clause: the pose itself decides the frame.
        assert!(!pose.starts_with("full body"));
        assert!(pose.contains("copper hair, grey eyes, a fresh scar over one eye"));
        assert!(pose.contains("oilskin coat two sizes too big"));

        // The original is drawn from the authored identity, never from the changed body.
        let full_body =
            ContextBuilder::compose_character_image_prompt(&character, ImageFraming::FullBody)
                .expect("composed prompt");

        assert!(full_body.starts_with("full body"));
        assert!(full_body.contains("Copper hair, grey eyes, a salt-stained coat"));
        assert!(!full_body.contains("a fresh scar over one eye"));

        let portrait =
            ContextBuilder::compose_character_image_prompt(&character, ImageFraming::Portrait)
                .expect("composed prompt");

        assert!(portrait.starts_with("head and shoulders portrait"));
        assert!(portrait.contains("a fresh scar over one eye"));
    }

    #[test]
    fn composed_prompt_falls_back_to_the_author_identity_when_the_body_is_unchanged() {
        let character = mara(Uuid::new_v4());

        let prompt =
            ContextBuilder::compose_character_image_prompt(&character, ImageFraming::Portrait)
                .expect("composed prompt");

        assert!(prompt.contains("Copper hair, grey eyes, a salt-stained coat"));
    }

    #[test]
    fn composed_prompt_skips_the_identity_when_the_character_ships_a_lora() {
        let mut character = mara(Uuid::new_v4());
        character.loras = vec![Lora::image("mara.gguf", 0.8)];

        let prompt =
            ContextBuilder::compose_character_image_prompt(&character, ImageFraming::FullBody)
                .expect("composed prompt");

        assert!(prompt.starts_with("full body"));
        assert!(!prompt.contains("Copper hair"));
        assert!(prompt.contains("grease-stained apron over a linen shirt"));
    }

    #[test]
    fn composed_prompt_is_none_without_any_visual_source() {
        let character = Character::new(
            Uuid::new_v4(),
            "Nameless".to_string(),
            "female".to_string(),
            Uuid::new_v4(),
            "",
            "",
            CharacterStatus::Present,
            false,
        );

        assert!(
            ContextBuilder::compose_character_image_prompt(&character, ImageFraming::FullBody)
                .is_none()
        );
    }
}

mod fixtures {
    use super::*;

    pub(super) fn mara(adventure_id: Uuid) -> Character {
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
        .with_appearance("Copper hair, grey eyes, a salt-stained coat")
        .with_appearance_current_outfit("grease-stained apron over a linen shirt")
    }

    pub(super) fn joined(turns: &[PromptTurn]) -> String {
        turns
            .iter()
            .map(|turn| turn.text.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    }
}
