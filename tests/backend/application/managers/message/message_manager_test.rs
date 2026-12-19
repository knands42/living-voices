use sqlx::query_scalar;
use sqlx::sqlite::SqlitePool;
use uuid::Uuid;

use crate::backend::application::helper::{
    CONVERSATION, StubChat, seed_conversation, setup_db, start_adventure_with_default_cast,
};
use living_voices::ai::{ActClose, ChatHandler, MemoryHandler, NarratorHandler};
use living_voices::backend::application::director::Director;
use living_voices::backend::application::managers::message::message_manager::{
    MessageManager, MessageManagerError,
};
use living_voices::backend::application::memory_manager::MemoryManager;
use living_voices::backend::application::port::chat_port::ChatPort;
use living_voices::backend::application::state::SharedState;
use living_voices::backend::domain::adventure::Adventure;
use living_voices::backend::domain::character::Character;
use living_voices::backend::domain::message::Message;
use living_voices::backend::persistence::session_persistence::get_session_facts;
use living_voices::config::{
    Config, DirectorSettings, MemorySettings, MessageThresholdRange, TextModel,
};

mod act_closure {
    use super::fixtures::*;
    use super::*;

    #[tokio::test]
    #[ignore = "requires a running Ollama server"]
    async fn full_pipeline_sends_a_turn_and_triggers_an_act_closure() {
        // given: an act sat at its message cap and a voice that scores the turn as resolving it
        let (pool, _db) = setup_db().await;
        let state = SharedState::new();
        let adventure_manager = start_adventure_with_default_cast(&pool, &state).await;
        let memory_settings = memory_high_distiller_trigger();
        let memory_manager = setup_memory_manager(state.clone(), &pool, memory_settings);
        let manager = MessageManager::new(
            state.clone(),
            pool.clone(),
            StubChat {
                act_closure: Some(5),
                ..Default::default()
            },
            narrator_handler(),
            director_transition_act(),
            memory_manager,
        );

        let adventure = adventure_manager.current_adventure().unwrap();
        seed_conversation(&pool, &adventure, CONVERSATION, CONVERSATION.len()).await;
        let first_act_id = adventure_manager
            .current_snapshot()
            .current_act
            .expect("first act should be active")
            .id;

        // when: the player sends the turn that crosses the act cap
        let message_to_send = player_line(&adventure, "What now?");
        let reply = manager
            .send_message(
                adventure.id,
                session_id_of(&state),
                message_to_send,
                &|_| {},
            )
            .await
            .expect("send succeeds");

        // then: the reply is persisted
        assert!(reply.seq.is_some());

        // and: the first act closed with a written digest over a real span starting at 0
        assert_ne!(act_status(&pool, first_act_id).await, "active");
        assert!(!act_digest(&pool, first_act_id).await.is_empty());
        assert_eq!(act_from_seq(&pool, first_act_id).await, 0);
        let closed_to_seq = act_to_seq(&pool, first_act_id).await;
        assert!(closed_to_seq > 0);

        // and: the next act is active, empty, and pinned at the boundary seq
        let second_act_id = adventure_manager
            .current_snapshot()
            .current_act
            .expect("second act should be active")
            .id;
        assert_eq!(act_status(&pool, second_act_id).await, "active");
        assert!(act_digest(&pool, second_act_id).await.is_empty());
        assert!(act_from_seq(&pool, second_act_id).await > 0);
        assert_eq!(
            act_from_seq(&pool, second_act_id).await,
            act_to_seq(&pool, second_act_id).await
        );

        // and: the closing narration is persisted at the act boundary
        assert!(
            message_is_narrator(&pool, session_id_of(&state), closed_to_seq).await,
            "the act boundary message should be narration"
        );

        // TODO: and: the next act should fetch the last x messages from previous acts for the prompt
    }

    #[tokio::test]
    #[ignore = "requires a running Ollama server"]
    async fn full_pipeline_sends_a_turn_and_triggers_background_distillation() {
        // given: an act preloaded to the compression threshold, one more turn away
        let (pool, _db) = setup_db().await;
        let state = SharedState::new();
        let adventure_manager = start_adventure_with_default_cast(&pool, &state).await;
        let memory_settings = memory_low_distiller_trigger();
        let memory_manager = setup_memory_manager(state.clone(), &pool, memory_settings.clone());
        let manager = setup_message_manager(
            &state,
            &pool,
            chat_handler(),
            &director_pick_autonomous(),
            &memory_manager,
        );

        let adventure = adventure_manager.current_adventure().unwrap();
        let threshold = memory_settings.compress_after_threshold as usize;

        // seed a real exchange up to the compression threshold
        seed_conversation(&pool, &adventure, CONVERSATION, threshold).await;

        // when: the player sends the turn that crosses the threshold
        let incoming = player_line(&adventure, "What now?");
        let reply = manager
            .send_message(adventure.id, session_id_of(&state), incoming, &|_| {})
            .await
            .expect("send succeeds");

        // then: the reply is persisted
        assert!(reply.seq.is_some());
        assert!(!reply.text.trim().is_empty());

        // and: it writes at least one fact
        assert!(
            fact_count(&pool, session_id_of(&state)).await >= 1,
            "distillation should write at least one fact"
        );
    }

    #[tokio::test]
    async fn a_turn_below_the_closure_score_keeps_the_act_open() {
        // given: an active act far from its cap and a voice that scores the turn a 3
        let (pool, _db) = setup_db().await;
        let state = SharedState::new();
        let adventure_manager = start_adventure_with_default_cast(&pool, &state).await;
        let memory_manager = setup_memory_manager(state.clone(), &pool, memory_never_compresses());
        let manager = MessageManager::new(
            state.clone(),
            pool.clone(),
            StubChat {
                act_closure: Some(3),
                ..Default::default()
            },
            narrator_handler(),
            director_pick_autonomous(),
            memory_manager,
        );
        let adventure = adventure_manager.current_adventure().unwrap();
        let act_id = adventure_manager
            .current_snapshot()
            .current_act
            .expect("an active act")
            .id;
        seed_conversation(&pool, &adventure, CONVERSATION, 3).await;

        // when: the player sends a turn that does not resolve the act
        let reply = manager
            .send_message(
                adventure.id,
                session_id_of(&state),
                player_line(&adventure, "What now?"),
                &|_| {},
            )
            .await
            .expect("send succeeds");

        // then: the reply is stored and the act stays active
        assert!(reply.seq.is_some());
        assert_eq!(act_status(&pool, act_id).await, "active");

        // and: shared state carries the refreshed act
        assert_eq!(
            adventure_manager
                .current_snapshot()
                .current_act
                .expect("current act")
                .id,
            act_id
        );
    }
}

mod routing {
    use super::fixtures::*;
    use super::*;

    #[tokio::test]
    #[ignore = "requires a running Ollama server"]
    async fn send_message_routes_to_the_narrator() {
        // given: an active act and a director that always narrates
        let (pool, _db) = setup_db().await;
        let state = SharedState::new();
        let adventure_manager = start_adventure_with_default_cast(&pool, &state).await;
        let memory_settings = memory_high_distiller_trigger();
        let memory_manager = setup_memory_manager(state.clone(), &pool, memory_settings.clone());
        let manager = setup_message_manager(
            &state,
            &pool,
            chat_handler(),
            &director_pick_narrator(),
            &memory_manager,
        );
        let adventure = adventure_manager.current_adventure().unwrap();

        seed_conversation(&pool, &adventure, CONVERSATION, 3).await;

        // when: the player speaks
        let reply = manager
            .send_message(
                adventure.id,
                session_id_of(&state),
                player_line(&adventure, "Is anyone there?"),
                &|_| {},
            )
            .await
            .expect("send succeeds");

        // then: the narrator answers (narrator id, no character id)
        assert_eq!(reply.narrator_id, Some(adventure.narrator.id));
        assert!(reply.character_id.is_none());
        assert_eq!(
            adventure.speaker_name(&reply),
            Message::NARRATOR_SPEAKER_NAME
        );
    }

    #[tokio::test]
    async fn send_message_routes_to_the_cast_when_no_one_is_targeted() {
        // given: two present characters and a director that defers the voice to the model
        let (pool, _db) = setup_db().await;
        let state = SharedState::new();
        let adventure_manager = start_adventure_with_default_cast(&pool, &state).await;
        let adventure = adventure_manager.current_adventure().unwrap();
        let memory_settings = memory_high_distiller_trigger();
        let memory_manager = setup_memory_manager(state.clone(), &pool, memory_settings);
        let manager = setup_message_manager(
            &state,
            &pool,
            StubChat::default(),
            &director_pick_autonomous(),
            &memory_manager,
        );

        seed_conversation(&pool, &adventure, CONVERSATION, 3).await;

        // when: the player invites anyone to speak
        let reply = manager
            .send_message(
                adventure.id,
                session_id_of(&state),
                player_line(&adventure, "Someone say something."),
                &|_| {},
            )
            .await
            .expect("send succeeds");

        // then: a present cast member answers, not the narrator
        let present = ["Mira", "Kael"];
        let speaker_name = adventure.speaker_name(&reply);
        assert!(
            reply.narrator_id.is_none() && present.contains(&speaker_name),
            "the reply should come from the cast, not the narrator: got `{speaker_name}`"
        );
    }

    #[tokio::test]
    #[ignore = "requires a running Ollama server"]
    async fn send_message_routes_to_a_specific_targeted_character() {
        // given: two present characters and a director that honours an explicit target
        let (pool, _db) = setup_db().await;
        let state = SharedState::new();
        let adventure_manager = start_adventure_with_default_cast(&pool, &state).await;
        let adventure = adventure_manager.current_adventure().unwrap();
        let memory_settings = memory_high_distiller_trigger();
        let memory_manager = setup_memory_manager(state.clone(), &pool, memory_settings);
        let manager = setup_message_manager(
            &state,
            &pool,
            chat_handler(),
            &director_pick_character(),
            &memory_manager,
        );

        seed_conversation(&pool, &adventure, CONVERSATION, 3).await;

        // when: the player aims the line at Kael
        let reply = manager
            .send_message(
                adventure.id,
                session_id_of(&state),
                player_line(&adventure, "Kael, what do you see?"),
                &|_| {},
            )
            .await
            .expect("send succeeds");

        // then: Kael answers, not the narrator
        assert!(reply.narrator_id.is_none());
    }
}

mod request_new_message {
    use super::fixtures::*;
    use super::*;

    #[tokio::test]
    #[ignore = "requires a running Ollama server"]
    async fn request_new_message_answers_the_pending_line_without_storing_another() {
        // given: a seeded trail that ends on the player's line, left without a reply
        let (pool, _db) = setup_db().await;
        let state = SharedState::new();
        let adventure_manager = start_adventure_with_default_cast(&pool, &state).await;
        let memory_settings = memory_high_distiller_trigger();
        let memory_manager = setup_memory_manager(state.clone(), &pool, memory_settings);
        let manager = setup_message_manager(
            &state,
            &pool,
            chat_handler(),
            &director_pick_character(),
            &memory_manager,
        );
        let adventure = adventure_manager.current_adventure().unwrap();

        seed_conversation(&pool, &adventure, CONVERSATION, 4).await;
        let seeded = message_count(&pool, session_id_of(&state)).await;

        // when: the player asks for the reply again
        let reply = manager
            .request_new_message(adventure.id, session_id_of(&state), &|_| {})
            .await
            .expect("request succeeds");

        // then: the reply is stored as the next row and a cast member speaks
        assert_eq!(reply.seq, Some(seeded + 1));
        assert!(reply.character_id.is_some());

        // and: the pending player line was not written a second time
        assert_eq!(
            message_count(&pool, session_id_of(&state)).await,
            seeded + 1
        );
    }
}

mod follow_ups {
    use super::fixtures::*;
    use super::*;

    #[tokio::test]
    async fn a_turn_chains_one_follow_up_from_another_voice() {
        // given: two present cast members and a director that chains exactly one
        let (pool, _db) = setup_db().await;
        let state = SharedState::new();
        let adventure_manager = start_adventure_with_default_cast(&pool, &state).await;
        let memory_manager = setup_memory_manager(state.clone(), &pool, memory_never_compresses());
        let manager = MessageManager::new(
            state.clone(),
            pool.clone(),
            StubChat::default(),
            narrator_handler(),
            director_chain_one_follow_up(),
            memory_manager,
        );
        let adventure = adventure_manager.current_adventure().unwrap();
        seed_conversation(&pool, &adventure, CONVERSATION, 3).await;
        let seeded = message_count(&pool, session_id_of(&state)).await;

        // when: the player speaks
        manager
            .send_message(
                adventure.id,
                session_id_of(&state),
                player_line(&adventure, "What now?"),
                &|_| {},
            )
            .await
            .expect("send succeeds");

        // then: the reply and one follow-up are stored
        assert_eq!(
            message_count(&pool, session_id_of(&state)).await,
            seeded + 3
        );

        // and: the last two beats come from two different cast members
        let speakers = last_two_speakers(&pool, session_id_of(&state)).await;
        assert_eq!(speakers.len(), 2);
        assert!(speakers.iter().all(|speaker| speaker.is_some()));
        assert_ne!(speakers[0], speakers[1]);
    }
}

mod refusals {
    use super::fixtures::*;
    use super::*;

    #[tokio::test]
    async fn an_empty_reply_is_retried_and_then_refused() {
        // given: an adventure with seeded lines and a voice that answers with nothing
        let (pool, _db) = setup_db().await;
        let state = SharedState::new();
        let adventure_manager = start_adventure_with_default_cast(&pool, &state).await;
        let memory_manager = setup_memory_manager(state.clone(), &pool, memory_never_compresses());
        let manager = MessageManager::new(
            state.clone(),
            pool.clone(),
            StubChat {
                empty_reply: true,
                ..Default::default()
            },
            narrator_handler(),
            director_pick_autonomous(),
            memory_manager,
        );
        let adventure = adventure_manager.current_adventure().unwrap();
        seed_conversation(&pool, &adventure, CONVERSATION, 3).await;
        let seeded = message_count(&pool, session_id_of(&state)).await;

        // when: the player speaks
        let error = manager
            .send_message(
                adventure.id,
                session_id_of(&state),
                player_line(&adventure, "What now?"),
                &|_| {},
            )
            .await
            .expect_err("an empty reply must not be stored");

        // then: the turn is refused after the retries, with the player's line kept
        assert!(matches!(error, MessageManagerError::EmptyReply));
        assert_eq!(
            message_count(&pool, session_id_of(&state)).await,
            seeded + 1
        );
    }

    #[tokio::test]
    async fn requesting_a_message_without_a_loaded_adventure_is_refused() {
        // given: a migrated database and nothing loaded in shared state
        let (pool, _db) = setup_db().await;
        let state = SharedState::new();
        let memory_manager = setup_memory_manager(state.clone(), &pool, memory_never_compresses());
        let manager = MessageManager::new(
            state.clone(),
            pool.clone(),
            StubChat::default(),
            narrator_handler(),
            director_pick_autonomous(),
            memory_manager,
        );

        // when: a turn is requested
        let error = manager
            .request_new_message(Uuid::new_v4(), Uuid::new_v4(), &|_| {})
            .await
            .expect_err("no adventure means no turn");

        // then: the manager says so instead of guessing
        assert!(matches!(error, MessageManagerError::NoAdventure));
    }
}

mod fixtures {
    use super::*;

    pub(super) fn chat_model() -> TextModel {
        Config::new().expect("load config").settings.models.cast
    }

    pub(super) fn chat_handler() -> ChatHandler {
        ChatHandler::new(crate::support::cast_config(chat_model()))
    }

    pub(super) fn narrator_handler() -> NarratorHandler {
        NarratorHandler::new(crate::support::cast_config(chat_model()))
    }

    pub(super) fn memory_high_distiller_trigger() -> MemorySettings {
        Config::new().expect("load config").settings.memory
    }

    pub(super) fn memory_never_compresses() -> MemorySettings {
        MemorySettings {
            compress_after_threshold: u8::MAX,
            compress_last_messages: 50,
        }
    }

    pub(super) fn memory_low_distiller_trigger() -> MemorySettings {
        MemorySettings {
            compress_after_threshold: 10,
            compress_last_messages: 5,
        }
    }

    pub(super) fn director_pick_narrator() -> Director {
        Director::new(DirectorSettings {
            targeted_pick_chance: 1.0,
            narrator_change_if_ooc: 1.0,
            act_max_messages: 10_000,
            follow_up_chance: 0.0,
            narrator_min_gap: 0,
            narrator_pick_chance_after_message_threshold_range: MessageThresholdRange {
                min: 0,
                max: 0,
            },
            ..Default::default()
        })
    }

    pub(super) fn director_pick_character() -> Director {
        Director::new(DirectorSettings {
            targeted_pick_chance: 1.0,
            narrator_change_if_ooc: 0.0,
            act_max_messages: 10_000,
            follow_up_chance: 0.0,
            narrator_pick_chance_after_message_threshold_range: MessageThresholdRange {
                min: 255,
                max: 255,
            },
            ..Default::default()
        })
    }

    pub(super) fn director_pick_autonomous() -> Director {
        Director::new(DirectorSettings {
            targeted_pick_chance: 0.0,
            narrator_change_if_ooc: 0.0,
            act_max_messages: 10_000,
            follow_up_chance: 0.0,
            narrator_pick_chance_after_message_threshold_range: MessageThresholdRange {
                min: 255,
                max: 255,
            },
            ..Default::default()
        })
    }

    pub(super) fn director_chain_one_follow_up() -> Director {
        Director::new(DirectorSettings {
            targeted_pick_chance: 1.0,
            narrator_change_if_ooc: 0.0,
            act_max_messages: 10_000,
            follow_up_chance: 1.0,
            follow_up_max_chain: 1,
            narrator_pick_chance_after_message_threshold_range: MessageThresholdRange {
                min: 255,
                max: 255,
            },
            ..Default::default()
        })
    }

    pub(super) fn director_transition_act() -> Director {
        Director::new(DirectorSettings {
            targeted_pick_chance: 0.0,
            narrator_change_if_ooc: 0.0,
            act_max_messages: 5,
            follow_up_chance: 0.0,
            narrator_pick_chance_after_message_threshold_range: MessageThresholdRange {
                min: 255,
                max: 255,
            },
            ..Default::default()
        })
    }

    pub(super) fn player_character(adventure: &Adventure) -> &Character {
        adventure
            .characters
            .iter()
            .find(|c| c.is_player)
            .expect("fixture has a player character")
    }

    pub(super) fn setup_memory_manager(
        state: SharedState,
        pool: &SqlitePool,
        memory_settings: MemorySettings,
    ) -> MemoryManager<MemoryHandler, ActClose> {
        let memory_model = Config::new().expect("load config").settings.models.memory;
        let distiller = MemoryHandler::new(crate::support::memory_config(memory_model.clone()));
        let closer = ActClose::new(crate::support::memory_config(memory_model.clone()));
        MemoryManager::new(state, pool.clone(), distiller, closer, memory_settings)
    }

    pub(super) fn setup_message_manager<CHAT: ChatPort>(
        state: &SharedState,
        pool: &SqlitePool,
        chat_handler: CHAT,
        director: &Director,
        memory_manager: &MemoryManager<MemoryHandler, ActClose>,
    ) -> MessageManager<CHAT, NarratorHandler, MemoryHandler, ActClose> {
        MessageManager::new(
            state.clone(),
            pool.clone(),
            chat_handler,
            narrator_handler(),
            director.clone(),
            memory_manager.clone(),
        )
    }

    pub(super) fn player_line(adventure: &Adventure, text: &str) -> Message {
        let player = player_character(adventure);
        Message::new(adventure.id, Some(player.id), None, text, false)
    }

    pub(super) fn session_id_of(state: &SharedState) -> Uuid {
        state
            .read()
            .expect("state lock")
            .current_session_id
            .expect("a session is loaded")
    }

    pub(super) async fn act_status(pool: &SqlitePool, act_id: Uuid) -> String {
        let mut conn = pool.acquire().await.expect("acquire");
        query_scalar("SELECT status FROM act WHERE id = ?1")
            .bind(act_id.to_string())
            .fetch_one(&mut *conn)
            .await
            .expect("read status")
    }

    pub(super) async fn act_digest(pool: &SqlitePool, act_id: Uuid) -> String {
        let mut conn = pool.acquire().await.expect("acquire");
        query_scalar("SELECT digest FROM act WHERE id = ?1")
            .bind(act_id.to_string())
            .fetch_one(&mut *conn)
            .await
            .expect("read digest")
    }

    pub(super) async fn last_two_speakers(
        pool: &SqlitePool,
        session_id: Uuid,
    ) -> Vec<Option<String>> {
        let mut conn = pool.acquire().await.expect("acquire");
        query_scalar(
            "SELECT character_id FROM session_message WHERE session_id = ?1 ORDER BY seq DESC LIMIT 2",
        )
        .bind(session_id.to_string())
        .fetch_all(&mut *conn)
        .await
        .expect("read speakers")
    }

    pub(super) async fn act_from_seq(pool: &SqlitePool, act_id: Uuid) -> i64 {
        let mut conn = pool.acquire().await.expect("acquire");
        query_scalar("SELECT from_seq FROM act WHERE id = ?1")
            .bind(act_id.to_string())
            .fetch_one(&mut *conn)
            .await
            .expect("read from_seq")
    }

    pub(super) async fn act_to_seq(pool: &SqlitePool, act_id: Uuid) -> i64 {
        let mut conn = pool.acquire().await.expect("acquire");
        query_scalar("SELECT to_seq FROM act WHERE id = ?1")
            .bind(act_id.to_string())
            .fetch_one(&mut *conn)
            .await
            .expect("read to_seq")
    }

    pub(super) async fn fact_count(pool: &SqlitePool, session_id: Uuid) -> usize {
        let mut conn = pool.acquire().await.expect("acquire");
        get_session_facts(&mut *conn, session_id)
            .await
            .expect("get facts")
            .len()
    }

    pub(super) async fn message_count(pool: &SqlitePool, session_id: Uuid) -> u16 {
        let mut conn = pool.acquire().await.expect("acquire");
        query_scalar("SELECT COUNT(*) FROM session_message WHERE session_id = ?1")
            .bind(session_id.to_string())
            .fetch_one(&mut *conn)
            .await
            .expect("message count")
    }

    pub(super) async fn message_is_narrator(pool: &SqlitePool, session_id: Uuid, seq: i64) -> bool {
        let mut conn = pool.acquire().await.expect("acquire");
        let narrator_id: Option<String> = query_scalar(
            "SELECT narrator_id FROM session_message WHERE session_id = ?1 AND seq = ?2",
        )
        .bind(session_id.to_string())
        .bind(seq)
        .fetch_one(&mut *conn)
        .await
        .expect("read message");

        narrator_id.is_some()
    }
}
