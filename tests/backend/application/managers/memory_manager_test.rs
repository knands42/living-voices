use sqlx::query_scalar;
use sqlx::sqlite::SqlitePool;
use uuid::Uuid;

use crate::backend::application::helper::{
    CONVERSATION, seed_conversation, setup_db, start_adventure_with_default_cast,
};
use living_voices::ai::{ActClose, MemoryHandler};
use living_voices::backend::application::memory_manager::MemoryManager;
use living_voices::backend::application::state::SharedState;
use living_voices::backend::domain::memory::{Act, ActStatus};
use living_voices::backend::persistence::act_persistence::get_active_act;
use living_voices::backend::persistence::state_persistence::get_state;
use living_voices::config::{Config, MemorySettings, TextModel};

mod compress_and_distill_path {
    use super::fixtures::*;
    use super::*;

    #[tokio::test]
    async fn compress_is_a_noop_without_a_current_adventure() {
        // given: a migrated database with no adventure loaded
        let (pool, _db) = setup_db().await;
        let manager = setup_memory_manager(&SharedState::new(), &pool);
        let act = Act::new(Uuid::new_v4(), 1, "reach the surface");
        let facts_before = fact_count(&pool).await;

        // when: compressing
        let result = manager
            .compress_and_update(Uuid::new_v4(), Uuid::new_v4(), &act, &[])
            .await;

        // then: it succeeds without touching the database
        assert!(result.is_ok());
        assert_eq!(fact_count(&pool).await, facts_before);
    }

    #[tokio::test]
    async fn compress_is_a_noop_without_uncovered_messages() {
        // given: a loaded adventure but nothing uncovered to compress
        let (pool, _db) = setup_db().await;
        let state = SharedState::new();
        let mgr = start_adventure_with_default_cast(&pool, &state).await;
        let adventure = mgr.current_adventure().expect("current adventure");

        let mut conn = pool.acquire().await.expect("acquire");
        let active_act = get_active_act(&mut conn, adventure.id)
            .await
            .expect("get active act")
            .expect("has active act");
        drop(conn);

        let session_id = state
            .read()
            .expect("state lock")
            .current_session_id
            .expect("a session is loaded");
        let manager = setup_memory_manager(&state, &pool);

        // when: compressing with an empty uncovered tail
        let result = manager
            .compress_and_update(adventure.id, session_id, &active_act, &[])
            .await;

        // then: it succeeds without writing memory
        assert!(result.is_ok());
        assert!(fact_snapshot(&pool, adventure.id).await.is_empty());
    }
}

mod close_current_act {
    use super::fixtures::*;
    use super::*;

    #[tokio::test]
    async fn close_current_act_is_a_noop_without_a_current_adventure() {
        // given: a manager with no adventure loaded and a detached act
        let (pool, _db) = setup_db().await;
        let memory_manager = setup_memory_manager(&SharedState::new(), &pool);
        let act = Act::new(Uuid::new_v4(), 1, "reach the surface");
        let facts_before = fact_count(&pool).await;

        // when: closing the act
        let result = memory_manager
            .close_current_act(Uuid::new_v4(), Uuid::new_v4(), &act, &[])
            .await;

        // then: it succeeds without writing memory
        assert!(result.is_ok());
        assert_eq!(fact_count(&pool).await, facts_before);
    }

    #[tokio::test]
    #[ignore = "requires a running Ollama server"]
    async fn full_pipeline_close_current_act_and_activates_the_next_one() {
        // given: an active act with messages and an unstarted act waiting next
        let (pool, _db) = setup_db().await;
        let state = SharedState::new();
        let adventure_manager = start_adventure_with_default_cast(&pool, &state).await;
        let adventure = adventure_manager
            .current_adventure()
            .expect("current adventure");
        let memory_manager = setup_memory_manager(&state, &pool);
        let session_id = state
            .read()
            .expect("state lock")
            .current_session_id
            .expect("a session is loaded");
        let seqs = seed_conversation(&pool, &adventure, CONVERSATION, 3).await;

        let mut conn = pool.acquire().await.expect("acquire");
        let first_act = get_active_act(&mut conn, adventure.id)
            .await
            .expect("read act")
            .expect("an active act");
        let uncovered = {
            use living_voices::backend::persistence::message_persistence::fetch_since;
            fetch_since(&mut conn, adventure.id, 0)
                .await
                .expect("uncovered")
        };

        // when: closing the act through the real memory model
        memory_manager
            .close_current_act(adventure.id, session_id, &first_act, &uncovered)
            .await
            .expect("close succeeds");

        let new_active_act = get_active_act(&mut conn, adventure.id)
            .await
            .expect("to query for an active act")
            .expect("an active act");

        drop(conn);

        assert_ne!(new_active_act.id, first_act.id);

        // then: the act reaches a terminal status with its span at the last seq
        assert_ne!(
            act_status(&pool, first_act.id).await,
            ActStatus::Active.to_string()
        );
        assert_eq!(
            act_to_seq(&pool, first_act.id).await,
            *seqs.last().expect("last seq") as i64
        );

        // and: the next act becomes active
        assert_eq!(act_status(&pool, new_active_act.id).await, "active");

        // and: the close distills at least one fact
        assert!(
            !fact_snapshot(&pool, adventure.id).await.is_empty(),
            "expected at least one fact"
        );

        // and: the shared state is also updated
        assert_eq!(
            adventure_manager
                .current_snapshot()
                .current_act
                .expect("current act")
                .id,
            new_active_act.id
        );

        // and: character_present should not list the player
        let player_name = adventure_manager.current_snapshot().player.unwrap().name;
        assert!(
            state_characters_present(&pool, adventure.id)
                .await
                .iter()
                .find(|c| *c == player_name.as_str())
                .is_none(),
            "expected character_present to be empty"
        )
    }
}

mod thresholds {
    use super::fixtures::*;
    use super::*;

    #[tokio::test]
    async fn compression_is_needed_only_at_the_configured_threshold() {
        // given: a manager told to compress after four messages and keep seven recent ones
        let (pool, _db) = setup_db().await;
        let manager = MemoryManager::new(
            SharedState::new(),
            pool,
            distiller(),
            closer(),
            MemorySettings {
                compress_after_threshold: 4,
                compress_last_messages: 7,
            },
        );

        // when: asking about a tail below and at the threshold
        // then: the threshold is inclusive, and the window is what the prompt carries
        assert!(!manager.needs_compression(3));
        assert!(manager.needs_compression(4));
        assert_eq!(manager.recent_messages_window(), 7);
    }
}

mod fixtures {
    use super::*;

    pub(super) fn memory_model() -> TextModel {
        let config = Config::new().expect("load config");
        config.settings.models.memory
    }

    pub(super) fn distiller() -> MemoryHandler {
        MemoryHandler::new(crate::support::memory_config(memory_model()))
    }

    pub(super) fn closer() -> ActClose {
        ActClose::new(crate::support::memory_config(memory_model()))
    }

    pub(super) fn setup_memory_manager(
        state: &SharedState,
        pool: &SqlitePool,
    ) -> MemoryManager<MemoryHandler, ActClose> {
        MemoryManager::new(
            state.clone(),
            pool.clone(),
            distiller(),
            closer(),
            MemorySettings::default(),
        )
    }

    pub(super) async fn fact_count(pool: &SqlitePool) -> u16 {
        let mut conn = pool.acquire().await.expect("acquire");
        query_scalar("SELECT COUNT(*) FROM fact")
            .fetch_one(&mut *conn)
            .await
            .expect("count facts")
    }

    pub(super) async fn fact_snapshot(
        pool: &SqlitePool,
        adventure_id: Uuid,
    ) -> Vec<living_voices::backend::domain::memory::Fact> {
        let mut conn = pool.acquire().await.expect("acquire");
        living_voices::backend::persistence::fact_persistence::get_facts(&mut conn, adventure_id)
            .await
            .expect("get facts")
    }

    pub(super) async fn act_to_seq(pool: &SqlitePool, act_id: Uuid) -> i64 {
        let mut conn = pool.acquire().await.expect("acquire");
        query_scalar("SELECT to_seq FROM act WHERE id = ?1")
            .bind(act_id.to_string())
            .fetch_one(&mut *conn)
            .await
            .expect("read to_seq")
    }

    pub(super) async fn act_status(pool: &SqlitePool, act_id: Uuid) -> String {
        let mut conn = pool.acquire().await.expect("acquire");
        query_scalar("SELECT status FROM act WHERE id = ?1")
            .bind(act_id.to_string())
            .fetch_one(&mut *conn)
            .await
            .expect("read status")
    }

    pub(super) async fn state_characters_present(
        pool: &SqlitePool,
        adventure_id: Uuid,
    ) -> Vec<String> {
        let mut conn = pool.acquire().await.expect("acquire");
        get_state(&mut *conn, adventure_id)
            .await
            .expect("retrieve a state")
            .expect("to have one state")
            .characters_present
    }
}
