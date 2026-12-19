use sqlx::{SqliteConnection, sqlite::SqlitePool};

use crate::backend::application::helper::{setup_db, start_adventure_with_default_cast};
use living_voices::backend::application::context::{ContextBuilder, ContextData};
use living_voices::backend::application::director::Director;
use living_voices::backend::application::port::chat_port::Role;
use living_voices::backend::application::state::SharedState;
use living_voices::backend::domain::adventure::Adventure;
use living_voices::backend::domain::character::{Character, CharacterStatus};
use living_voices::backend::domain::memory::Fact;
use living_voices::backend::domain::message::Message;
use living_voices::backend::persistence::session_persistence::upsert_session_facts;
use living_voices::config::DirectorSettings;
use uuid::Uuid;

mod autonomous_prompt {
    use super::fixtures::*;
    use super::*;

    #[tokio::test]
    async fn autonomous_prompt_opens_with_system_turns_and_the_full_cast() {
        let (pool, _db) = setup_db().await;
        let state = SharedState::new();
        let adventure_manager = start_adventure_with_default_cast(&pool, &state).await;
        let adventure = adventure_manager
            .current_adventure()
            .expect("adventure to exist on the snapshot");
        let mut conn = pool.acquire().await.expect("acquire");
        let data = context_data(&mut conn, &adventure).await;

        let turns = ContextBuilder::build_autonomous_chat_prompt(
            &adventure,
            &low_closure_director(),
            &data,
            &[],
        );

        // First turn is the system head, listing the whole cast under one heading each.
        assert_eq!(turns[0].role, Role::System);
        assert!(turns[0].text.contains("## CHARACTERS CAST"));
        assert!(turns[0].text.contains("### Mira"), "{}", turns[0].text);
        assert!(turns[0].text.contains("### Kael"), "{}", turns[0].text);
    }

    #[tokio::test]
    async fn system_head_renders_the_adventure_settings() {
        let (pool, _db) = setup_db().await;
        let state = SharedState::new();
        let adventure_manager = start_adventure_with_default_cast(&pool, &state).await;
        let mut adventure = adventure_manager
            .current_adventure()
            .expect("adventure to exist on the snapshot");
        adventure.title = "Tides of Glass".into();
        adventure.headline = "A drowned city".into();
        adventure.tone = "tense".into();
        adventure.lore = adventure.lore.with_text("The sea remembers.".into());
        let mut conn = pool.acquire().await.expect("acquire");
        let data = context_data(&mut conn, &adventure).await;

        let turns = ContextBuilder::build_autonomous_chat_prompt(
            &adventure,
            &low_closure_director(),
            &data,
            &[],
        );

        let head = &turns[0].text;
        assert!(head.contains("## SETTINGS"));
        assert!(head.contains("Title: Tides of Glass"));
        assert!(head.contains("Premise: A drowned city"));
        assert!(head.contains("Tone: tense"));
        assert!(head.contains("Lore: The sea remembers."));
    }

    #[tokio::test]
    async fn pacing_prompt_appears_with_counts_once_the_gate_opens() {
        let (pool, _db) = setup_db().await;
        let state = SharedState::new();
        let adventure_manager = start_adventure_with_default_cast(&pool, &state).await;
        let adventure = adventure_manager
            .current_adventure()
            .expect("adventure to exist on the snapshot");
        let player = adventure
            .characters
            .iter()
            .find(|c| c.is_player)
            .expect("Mira to exist");

        for i in 0..3 {
            seed_player_message(&pool, &adventure, &player, &format!("line {i}")).await;
        }

        let mut conn = pool.acquire().await.expect("acquire");
        let eager_director = Director::new(DirectorSettings {
            act_max_messages: 5,
            ..Default::default()
        });
        let messages = last_messages(&mut conn, &adventure).await;
        let data = context_data(&mut conn, &adventure).await;
        let turns = ContextBuilder::build_autonomous_chat_prompt(
            &adventure,
            &eager_director,
            &data,
            &messages,
        );

        let pacing = turns
            .iter()
            .find(|t| t.text.contains("## PACING"))
            .expect("a pacing turn once the gate opens");

        assert!(pacing.text.contains("message 3 of about 5"));
        assert!(pacing.text.contains("60%"));
        assert!(pacing.text.contains("Goal progress last judged: 0 of 5."));
    }

    #[tokio::test]
    async fn previous_messages_classify_player_and_cast_turns() {
        let (pool, _db) = setup_db().await;
        let state = SharedState::new();
        let adventure_manager = start_adventure_with_default_cast(&pool, &state).await;
        let adventure = adventure_manager
            .current_adventure()
            .expect("adventure to exist on the snapshot");

        let player = adventure.characters[0].clone();
        let npc = adventure.characters[1].clone();
        seed_player_message(&pool, &adventure, &player, "I open the door.").await;
        seed_cast_message(&pool, &adventure, &npc, "It creaks.").await;

        let mut conn = pool.acquire().await.expect("acquire");
        let messages = last_messages(&mut conn, &adventure).await;
        let data = context_data(&mut conn, &adventure).await;
        let turns = ContextBuilder::build_autonomous_chat_prompt(
            &adventure,
            &low_closure_director(),
            &data,
            &messages,
        );

        let player_turn = turns
            .iter()
            .find(|t| t.role == Role::User)
            .expect("a player turn");
        assert_eq!(
            player_turn.text,
            r#"{"act_closure":null,"replier":"You","reply":"I open the door."}"#
        );

        let cast_turn = turns
            .iter()
            .find(|t| t.role == Role::Assistant)
            .expect("a cast turn");
        assert_eq!(
            cast_turn.text,
            r#"{"act_closure":null,"replier":"Mira","reply":"It creaks."}"#
        );
    }

    #[tokio::test]
    async fn narrator_history_uses_the_json_reply_shape() {
        // given a player line and a cast line in the history
        let (pool, _db) = setup_db().await;
        let state = SharedState::new();
        let adventure_manager = start_adventure_with_default_cast(&pool, &state).await;
        let adventure = adventure_manager
            .current_adventure()
            .expect("adventure to exist on the snapshot");

        let player = adventure.characters[0].clone();
        let npc = adventure.characters[1].clone();
        seed_player_message(&pool, &adventure, &player, "I open the door.").await;
        seed_cast_message(&pool, &adventure, &npc, "It creaks.").await;

        let mut conn = pool.acquire().await.expect("acquire");
        let messages = last_messages(&mut conn, &adventure).await;
        let data = context_data(&mut conn, &adventure).await;

        // when the narrator prompt is built
        let turns = ContextBuilder::build_narrator_chat_prompt(
            &adventure,
            &low_closure_director(),
            &data,
            &messages,
        );

        let player_turn = turns
            .iter()
            .find(|t| t.role == Role::User)
            .expect("a player turn");
        let cast_turn = turns
            .iter()
            .find(|t| t.role == Role::Assistant)
            .expect("a cast turn");

        // then both history turns use the same JSON shape as the expected reply
        assert_eq!(
            player_turn.text,
            r#"{"act_closure":null,"replier":"You","reply":"I open the door."}"#
        );
        assert_eq!(
            cast_turn.text,
            r#"{"act_closure":null,"replier":"Mira","reply":"It creaks."}"#
        );
    }

    #[tokio::test]
    async fn the_player_characters_line_is_a_player_turn() {
        // A message authored by the is_player character classifies as a player (user) turn.
        let (pool, _db) = setup_db().await;
        let state = SharedState::new();
        let adventure_manager = start_adventure_with_default_cast(&pool, &state).await;
        let adventure = adventure_manager
            .current_adventure()
            .expect("adventure to exist on the snapshot");

        let player = adventure.characters[0].clone();
        seed_player_message(&pool, &adventure, &player, "I stare at the sky.").await;

        let mut conn = pool.acquire().await.expect("acquire");
        let messages = last_messages(&mut conn, &adventure).await;
        let data = context_data(&mut conn, &adventure).await;
        let turns = ContextBuilder::build_autonomous_chat_prompt(
            &adventure,
            &low_closure_director(),
            &data,
            &messages,
        );

        let player_turn = turns
            .iter()
            .find(|t| t.role == Role::User)
            .expect("the player character's line must be a player turn");
        assert_eq!(
            player_turn.text,
            r#"{"act_closure":null,"replier":"You","reply":"I stare at the sky."}"#
        );
    }

    #[tokio::test]
    async fn static_context_renders_the_fact_snapshot() {
        let (pool, _db) = setup_db().await;
        let state = SharedState::new();
        let adventure_manager = start_adventure_with_default_cast(&pool, &state).await;
        let adventure = adventure_manager
            .current_adventure()
            .expect("adventure to exist on the snapshot");

        let mut conn = pool.acquire().await.expect("acquire");
        let fact = Fact::new("mira", "fears deep water");
        let session_id = session_id_for(&mut conn, adventure.id).await;
        upsert_session_facts(&mut conn, session_id, adventure.id, &[fact])
            .await
            .expect("upsert fact");

        let data = context_data(&mut conn, &adventure).await;
        let turns = ContextBuilder::build_narrator_chat_prompt(
            &adventure,
            &low_closure_director(),
            &data,
            &[],
        );

        let joined = turns
            .iter()
            .map(|t| t.text.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(joined.contains("### FACTS"));
        assert!(joined.contains("mira: fears deep water"));
    }

    #[tokio::test]
    async fn closure_prompt_appears_only_once_the_gate_opens() {
        let (pool, _db) = setup_db().await;
        let state = SharedState::new();
        let adventure_manager = start_adventure_with_default_cast(&pool, &state).await;
        let adventure = adventure_manager
            .current_adventure()
            .expect("adventure to exist on the snapshot");
        let player = adventure
            .characters
            .iter()
            .find(|c| c.is_player)
            .expect("player character to exist");

        // Three messages in the act.
        for i in 0..3 {
            seed_player_message(&pool, &adventure, &player, &format!("line {i}")).await;
        }

        let mut conn = pool.acquire().await.expect("acquire");

        // A tiny cap (max 2 => gate at >= 1) opens the closure gate.
        let eager = Director::new(DirectorSettings {
            act_max_messages: 2,
            ..Default::default()
        });
        let messages = last_messages(&mut conn, &adventure).await;
        let data = context_data(&mut conn, &adventure).await;
        let turns =
            ContextBuilder::build_autonomous_chat_prompt(&adventure, &eager, &data, &messages);
        let has_closure = turns
            .iter()
            .any(|t| t.text.contains("## CLOSURE INFORMATION"));

        assert!(
            has_closure,
            "closure prompt should be present once the gate opens"
        );
        // The closure instruction asks the model to set the act_closure field.
        let closure = turns
            .iter()
            .find(|t| t.text.contains("## CLOSURE INFORMATION"))
            .expect("a closure turn");
        assert!(closure.text.contains("\"act_closure\""));

        // A huge cap keeps the gate shut.
        let turns = ContextBuilder::build_autonomous_chat_prompt(
            &adventure,
            &low_closure_director(),
            &data,
            &messages,
        );
        let has_closure = turns
            .iter()
            .any(|t| t.text.contains("## CLOSURE INFORMATION"));
        assert!(
            !has_closure,
            "closure prompt should be absent while the gate is shut"
        );
    }
}

mod character_prompt {
    use super::fixtures::*;
    use super::*;

    #[tokio::test]
    async fn single_character_history_renders_cast_turns_as_the_envelope() {
        // given a prior cast line in the transcript (the shape that used to teach the
        // model a bare "Name:"/"NARRATOR:" prefix it then leaked into the stored body)
        let (pool, _db) = setup_db().await;
        let state = SharedState::new();
        let adventure_manager = start_adventure_with_default_cast(&pool, &state).await;
        let adventure = adventure_manager
            .current_adventure()
            .expect("adventure to exist on the snapshot");

        let player = adventure.characters[0].clone();
        let npc = adventure.characters[1].clone();
        seed_player_message(&pool, &adventure, &player, "I open the door.").await;
        seed_cast_message(&pool, &adventure, &npc, "It creaks.").await;

        let mut conn = pool.acquire().await.expect("acquire");
        let messages = last_messages(&mut conn, &adventure).await;
        let data = context_data(&mut conn, &adventure).await;

        // when the single-character prompt is built
        let turns =
            ContextBuilder::build_single_character_chat_prompt(&adventure, &data, &npc, &messages);

        // then the cast turn is the {replier, reply} envelope, with no act_closure and
        // no bare "Name:" prefix carried in the body
        let cast_turn = turns
            .iter()
            .find(|t| t.role == Role::Assistant)
            .expect("a cast turn");
        assert_eq!(cast_turn.text, r#"{"replier":"Mira","reply":"It creaks."}"#);
        assert!(
            !cast_turn.text.contains("act_closure"),
            "the character envelope must not carry act_closure: {}",
            cast_turn.text
        );
    }

    #[tokio::test]
    async fn single_character_instructions_forbid_a_name_prefix_and_show_the_envelope() {
        // given the single-character prompt head
        let (pool, _db) = setup_db().await;
        let state = SharedState::new();
        let adventure_manager = start_adventure_with_default_cast(&pool, &state).await;
        let adventure = adventure_manager
            .current_adventure()
            .expect("adventure to exist on the snapshot");
        let npc = adventure.characters[1].clone();
        let mut conn = pool.acquire().await.expect("acquire");
        let data = context_data(&mut conn, &adventure).await;

        // when
        let turns =
            ContextBuilder::build_single_character_chat_prompt(&adventure, &data, &npc, &[]);
        let head = &turns[0].text;

        // then the contract is spelled out: one JSON envelope, the prefix is banned,
        // and two worked examples ride along — both the named character, never the narrator
        assert!(head.contains("## REPLY FORMAT"), "{head}");
        assert!(head.contains("\"replier\""), "{head}");
        assert!(head.contains("\"reply\""), "{head}");
        assert!(
            head.contains("never start it with \"NARRATOR:\""),
            "the prefix ban must be explicit: {head}"
        );
        assert!(
            !head.contains("\"replier\": \"NARRATOR\""),
            "the single-character prompt never offers NARRATOR as a replier: {head}"
        );
        assert_eq!(
            head.matches("{\"replier\":").count(),
            2,
            "two envelope examples, like the autonomous prompt: {head}"
        );
    }

    #[test]
    fn single_character_prompt_carries_the_voice_examples() {
        // given a character with voice samples, and no database involved
        let adventure = bare_adventure();
        let character = Character::new(
            Uuid::new_v4(),
            "Maren".into(),
            "female".to_string(),
            adventure.id,
            "A lighthouse keeper",
            "",
            CharacterStatus::Present,
            false,
        )
        .with_message_example("Maren: \"The lamp stays lit.\"\nYou: \"Even tonight?\"");

        // when
        let turns = ContextBuilder::build_single_character_chat_prompt(
            &adventure,
            &empty_context(),
            &character,
            &[],
        );

        // then the samples ride at the end of the system head, under their own heading
        let head = &turns[0].text;
        assert!(head.contains("## VOICE"), "{head}");
        assert!(head.contains("Maren: \"The lamp stays lit.\""), "{head}");
        assert!(
            head.find("## CHARACTER").unwrap() < head.find("## VOICE").unwrap(),
            "examples belong after the character block: {head}"
        );
    }

    #[test]
    fn a_character_without_examples_gets_no_heading() {
        // given a character the author never wrote samples for
        let adventure = bare_adventure();
        let character = Character::new(
            Uuid::new_v4(),
            "Kael".into(),
            "female".to_string(),
            adventure.id,
            "A ferryman",
            "",
            CharacterStatus::Present,
            false,
        );

        // when
        let turns = ContextBuilder::build_single_character_chat_prompt(
            &adventure,
            &empty_context(),
            &character,
            &[],
        );

        // then
        assert!(!turns[0].text.contains("## VOICE"), "{}", turns[0].text);
    }

    #[test]
    fn the_cast_roster_never_renders_voice_examples() {
        // given an adventure whose cast all carry samples
        let mut adventure = bare_adventure();
        adventure.add_character(
            Character::new(
                Uuid::new_v4(),
                "Maren".into(),
                "female".to_string(),
                adventure.id,
                "A lighthouse keeper",
                "",
                CharacterStatus::Present,
                false,
            )
            .with_message_example("Maren: \"The lamp stays lit.\""),
        );

        // when
        let turns = ContextBuilder::build_autonomous_chat_prompt(
            &adventure,
            &low_closure_director(),
            &empty_context(),
            &[],
        );

        // then one copy per cast member would flood the prompt, so it stays out
        assert!(turns[0].text.contains("## CHARACTERS CAST"));
        assert!(
            !turns[0].text.contains("The lamp stays lit."),
            "{}",
            turns[0].text
        );
        assert!(!turns[0].text.contains("## VOICE"), "{}", turns[0].text);
    }

    #[test]
    fn only_the_last_two_closed_acts_keep_their_digest() {
        // given four closed acts, each with an index line and a digest
        let adventure = bare_adventure();
        let acts = (1..=4)
            .map(|ordinal| closed_act(adventure.id, ordinal, "a goal", "the long digest of it"))
            .collect();

        let mut data = empty_context();
        data.acts = acts;

        let character = Character::new(
            Uuid::new_v4(),
            "Maren".into(),
            "female".to_string(),
            adventure.id,
            "A lighthouse keeper",
            "",
            CharacterStatus::Present,
            false,
        );

        // when
        let turns =
            ContextBuilder::build_single_character_chat_prompt(&adventure, &data, &character, &[]);

        // then the two older acts collapse to their single index line
        let context = turns
            .iter()
            .find(|t| t.text.contains("### PAST ACTS"))
            .expect("a PAST ACTS block")
            .text
            .clone();
        let past_acts = context
            .split("### PAST ACTS")
            .nth(1)
            .expect("the block body");

        for ordinal in 1..=2 {
            assert!(
                past_acts.contains(&format!("Act {ordinal} — a goal.")),
                "act {ordinal} should keep its index line: {past_acts}"
            );
        }
        let older = past_acts.split("Act 3").next().expect("the older acts");
        assert!(!older.contains("the long digest of it"), "{older}");

        // and only the two most recent ones still carry their digest
        for ordinal in 3..=4 {
            assert!(
                past_acts.contains(&format!("Act {ordinal}\ngoal:")),
                "act {ordinal} should keep its digest entry: {past_acts}"
            );
        }
        assert_eq!(
            past_acts.matches("the long digest of it").count(),
            2,
            "{past_acts}"
        );
    }
}

mod distill_prompt {
    use super::fixtures::*;
    use super::*;

    #[tokio::test]
    async fn distill_prompt_leads_with_the_distill_instruction_and_the_turns() {
        let (pool, _db) = setup_db().await;
        let state = SharedState::new();
        let adventure_manager = start_adventure_with_default_cast(&pool, &state).await;
        let adventure = adventure_manager
            .current_adventure()
            .expect("adventure to exist on the snapshot");
        let mut conn = pool.acquire().await.expect("acquire");

        let messages = vec![
            adventure
                .message_from_reply("Mira", "We fled.")
                .expect("reply has a body"),
            adventure
                .message_from_reply("Kael", "They followed.")
                .expect("reply has a body"),
        ];

        let data = context_data(&mut conn, &adventure).await;
        let turns = ContextBuilder::build_distill_prompt(&adventure, &data, &messages);

        assert_eq!(turns[0].role, Role::System);
        assert!(turns[0].text.contains("## DISTILL"));
        // The conversation turns are appended as player turns.
        let joined = turns
            .iter()
            .map(|t| t.text.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(joined.contains("Mira: We fled."));
        assert!(joined.contains("Kael: They followed."));
    }
}

mod fixtures {
    use super::*;
    use living_voices::backend::domain::adventure::AdventureStatus;
    use living_voices::backend::domain::lore::Lore;
    use living_voices::backend::domain::memory::{Act, ActStatus};
    use living_voices::backend::domain::narrator::Narrator;

    pub(super) async fn session_id_for(conn: &mut SqliteConnection, adventure_id: Uuid) -> Uuid {
        let id: String = sqlx::query_scalar(
            "SELECT id FROM session WHERE adventure_id = ?1 ORDER BY created_at DESC LIMIT 1",
        )
        .bind(adventure_id.to_string())
        .fetch_one(&mut *conn)
        .await
        .expect("session exists");
        Uuid::parse_str(&id).expect("session uuid")
    }

    pub(super) async fn seed_player_message(
        pool: &SqlitePool,
        adventure: &Adventure,
        author: &Character,
        text: &str,
    ) {
        use living_voices::backend::persistence::session_persistence::insert_session_messages;
        let mut conn = pool.acquire().await.expect("acquire");
        let session_id = session_id_for(&mut conn, adventure.id).await;
        let message = Message::new(adventure.id, Some(author.id), None, text, false);
        insert_session_messages(&mut conn, session_id, std::slice::from_ref(&message))
            .await
            .expect("insert");
    }

    pub(super) async fn seed_cast_message(
        pool: &SqlitePool,
        adventure: &Adventure,
        author: &Character,
        text: &str,
    ) {
        use living_voices::backend::persistence::session_persistence::insert_session_messages;
        let mut conn = pool.acquire().await.expect("acquire");
        let session_id = session_id_for(&mut conn, adventure.id).await;
        let message = Message::new(adventure.id, Some(author.id), None, text, false);
        insert_session_messages(&mut conn, session_id, std::slice::from_ref(&message))
            .await
            .expect("insert");
    }

    pub(super) async fn last_messages(
        conn: &mut SqliteConnection,
        adventure: &Adventure,
    ) -> Vec<Message> {
        use living_voices::backend::persistence::session_persistence::fetch_session_last_n;
        let session_id = session_id_for(conn, adventure.id).await;
        fetch_session_last_n(conn, session_id, 50)
            .await
            .expect("fetch messages")
    }

    pub(super) async fn context_data(
        conn: &mut SqliteConnection,
        adventure: &Adventure,
    ) -> ContextData {
        let session_id = session_id_for(conn, adventure.id).await;
        ContextData::load(conn, session_id)
            .await
            .expect("load context data")
    }

    pub(super) fn low_closure_director() -> Director {
        // A huge act cap so the closure gate never fires in these fixtures.
        Director::new(DirectorSettings {
            act_max_messages: 10_000,
            ..Default::default()
        })
    }

    pub(super) fn closed_act(adventure_id: Uuid, ordinal: u16, goal: &str, digest: &str) -> Act {
        let mut act = Act::new(adventure_id, ordinal, goal);
        act.status = ActStatus::Resolved;
        act.index_line = Some(format!("Act {ordinal} — {goal}."));
        act.digest = Some(digest.to_string());
        act
    }

    pub(super) fn bare_adventure() -> Adventure {
        let id = Uuid::new_v4();
        let now = chrono::Utc::now();

        Adventure::new(
            id,
            "A drowned city",
            "The tide keeps what it takes.",
            Narrator::new(Uuid::new_v4(), id, "Narrator", "tense"),
            "tense",
            Lore::new(Uuid::new_v4(), ""),
            AdventureStatus::Draft,
            now,
            now,
        )
    }

    pub(super) fn empty_context() -> ContextData {
        ContextData {
            acts: Vec::new(),
            facts: Vec::new(),
            state: None,
            messages_in_act: 0,
        }
    }
}
