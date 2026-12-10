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
use living_voices::backend::persistence::act_persistence::{
    get_active_act, update_act_running_digest,
};
use living_voices::backend::persistence::message_persistence::fetch_since;
use living_voices::backend::persistence::state_persistence::get_state;
use living_voices::config::{Config, MemorySettings, TextModel};

// ---------------------------------------------------------------- compress and distill path
#[tokio::test]
#[ignore = "requires a running Ollama server"]
async fn full_pipeline_compress_distills_the_uncovered_tail_persists_memory_and_advances_the_watermark()
 {
    // given: a 3 messages with the first already covered by distill
    let (pool, _db) = setup_db().await;
    let state = SharedState::new();
    let adventure_manager = start_adventure_with_default_cast(&pool, &state).await;
    let adventure = adventure_manager
        .current_adventure()
        .expect("current adventure");
    let memory_manager = setup_memory_manager(&state, &pool);
    let seqs = seed_conversation(&pool, &adventure, CONVERSATION, 3).await;

    // Set the act's digest_to_seq so the second message is already covered
    let mut conn = pool.acquire().await.expect("acquire");
    let active_act = get_active_act(&mut conn, adventure.id)
        .await
        .expect("get active act")
        .expect("has active act");
    update_act_running_digest(&mut conn, active_act.id, "", 1)
        .await
        .expect("update digest_to_seq");
    let active_act = get_active_act(&mut conn, adventure.id)
        .await
        .expect("get active act")
        .expect("has active act");
    let uncovered = fetch_since(&mut conn, adventure.id, active_act.digest_to_seq)
        .await
        .expect("uncovered");
    drop(conn);

    // when: compressing through the real memory model
    memory_manager
        .compress_and_update(&active_act, &uncovered)
        .await
        .expect("compress succeeds");

    // then: the watermark advances to the last seq and a running digest is written
    assert_eq!(
        act_checkpoint(&pool, active_act.id).await,
        Some(*seqs.last().expect("last seq") as i64)
    );
    assert!(
        !act_running_digest(&pool, active_act.id)
            .await
            .trim()
            .is_empty(),
        "running digest should be written"
    );

    // and: the immutable act span is never touched by compression
    assert_eq!(act_from_seq(&pool, active_act.id).await, 0);
    assert_eq!(act_to_seq(&pool, active_act.id).await, 0);

    // and: at least one fact is in the snapshot and a single live state row exists
    assert!(
        !fact_snapshot(&pool, adventure.id).await.is_empty(),
        "expected at least one fact"
    );
    assert_eq!(state_count(&pool, adventure.id).await, 1);
}

#[tokio::test]
async fn compress_is_a_noop_without_a_current_adventure() {
    // given: a migrated database with no adventure loaded
    let (pool, _db) = setup_db().await;
    let manager = setup_memory_manager(&SharedState::new(), &pool);
    let act = Act::new(Uuid::new_v4(), 1, "reach the surface");
    let facts_before = fact_count(&pool).await;

    // when: compressing
    let result = manager.compress_and_update(&act, &[]).await;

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

    let manager = setup_memory_manager(&state, &pool);

    // when: compressing with an empty uncovered tail
    let result = manager.compress_and_update(&active_act, &[]).await;

    // then: it succeeds without writing memory
    assert!(result.is_ok());
    assert!(fact_snapshot(&pool, adventure.id).await.is_empty());
}

#[tokio::test]
async fn compress_is_a_noop_when_every_message_is_already_covered() {
    // given: two messages whose seqs are already below the act watermark
    let (pool, _db) = setup_db().await;
    let state = SharedState::new();
    let mgr = start_adventure_with_default_cast(&pool, &state).await;
    let adventure = mgr.current_adventure().expect("current adventure");

    let seqs = seed_conversation(&pool, &adventure, CONVERSATION, 2).await;
    let watermark = *seqs.last().expect("last");

    // Set the active act's digest_to_seq so all messages are already covered
    let mut conn = pool.acquire().await.expect("acquire");
    let active_act = get_active_act(&mut conn, adventure.id)
        .await
        .expect("get active act")
        .expect("has active act");
    update_act_running_digest(&mut conn, active_act.id, "", watermark)
        .await
        .expect("update digest_to_seq");
    let active_act = get_active_act(&mut conn, adventure.id)
        .await
        .expect("get active act")
        .expect("has active act");
    let uncovered = fetch_since(&mut conn, adventure.id, active_act.digest_to_seq)
        .await
        .expect("uncovered");
    drop(conn);
    let act_id = active_act.id;

    let manager = setup_memory_manager(&state, &pool);

    // when: compressing the already-covered tail
    let result = manager.compress_and_update(&active_act, &uncovered).await;

    // then: it succeeds without advancing the watermark or writing facts
    assert!(result.is_ok());
    assert_eq!(act_checkpoint(&pool, act_id).await, Some(watermark as i64));
    assert!(fact_snapshot(&pool, adventure.id).await.is_empty());
}

// ---------------------------------------------------------------- close current act

#[tokio::test]
async fn close_current_act_is_a_noop_without_a_current_adventure() {
    // given: a manager with no adventure loaded and a detached act
    let (pool, _db) = setup_db().await;
    let memory_manager = setup_memory_manager(&SharedState::new(), &pool);
    let act = Act::new(Uuid::new_v4(), 1, "reach the surface");
    let facts_before = fact_count(&pool).await;

    // when: closing the act
    let result = memory_manager.close_current_act(&act, &[]).await;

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
    let seqs = seed_conversation(&pool, &adventure, CONVERSATION, 3).await;

    let mut conn = pool.acquire().await.expect("acquire");
    let first_act = get_active_act(&mut conn, adventure.id)
        .await
        .expect("read act")
        .expect("an active act");
    let uncovered = {
        use living_voices::backend::persistence::message_persistence::fetch_since;
        fetch_since(&mut conn, adventure.id, first_act.digest_to_seq)
            .await
            .expect("uncovered")
    };

    // when: closing the act through the real memory model
    memory_manager
        .close_current_act(&first_act, &uncovered)
        .await
        .expect("close succeeds");

    let new_active_act = get_active_act(&mut conn, adventure.id)
        .await
        .expect("to query for an active act")
        .expect("an active act");

    drop(conn);

    assert_ne!(new_active_act.id, first_act.id);

    // then: the act reaches a terminal status with its checkpoint at the last seq
    assert_ne!(
        act_status(&pool, first_act.id).await,
        ActStatus::Active.to_string()
    );
    assert_eq!(
        act_checkpoint(&pool, first_act.id).await,
        Some(*seqs.last().expect("last seq") as i64)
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

// ---------------------------------------------------------------- thresholds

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

// ---------------------------------------------------------------- helpers

fn memory_model() -> TextModel {
    let config = Config::new().expect("load config");
    config.settings.models.memory
}

fn distiller() -> MemoryHandler {
    MemoryHandler::new(crate::support::memory_config(memory_model()))
}

fn closer() -> ActClose {
    ActClose::new(crate::support::memory_config(memory_model()))
}

fn setup_memory_manager(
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

async fn fact_count(pool: &SqlitePool) -> u16 {
    let mut conn = pool.acquire().await.expect("acquire");
    query_scalar("SELECT COUNT(*) FROM fact")
        .fetch_one(&mut *conn)
        .await
        .expect("count facts")
}

async fn fact_snapshot(
    pool: &SqlitePool,
    adventure_id: Uuid,
) -> Vec<living_voices::backend::domain::memory::Fact> {
    let mut conn = pool.acquire().await.expect("acquire");
    living_voices::backend::persistence::fact_persistence::get_facts(&mut conn, adventure_id)
        .await
        .expect("get facts")
}

async fn state_count(pool: &SqlitePool, adventure_id: Uuid) -> u16 {
    let mut conn = pool.acquire().await.expect("acquire");
    query_scalar("SELECT COUNT(*) FROM state WHERE adventure_id = ?1")
        .bind(adventure_id.to_string())
        .fetch_one(&mut *conn)
        .await
        .expect("count state rows")
}

async fn act_running_digest(pool: &SqlitePool, act_id: Uuid) -> String {
    let mut conn = pool.acquire().await.expect("acquire");
    query_scalar::<_, Option<String>>("SELECT running_digest FROM act WHERE id = ?1")
        .bind(act_id.to_string())
        .fetch_one(&mut *conn)
        .await
        .expect("read running digest")
        .unwrap_or_default()
}

async fn act_from_seq(pool: &SqlitePool, act_id: Uuid) -> i64 {
    let mut conn = pool.acquire().await.expect("acquire");
    query_scalar("SELECT from_seq FROM act WHERE id = ?1")
        .bind(act_id.to_string())
        .fetch_one(&mut *conn)
        .await
        .expect("read from_seq")
}

async fn act_to_seq(pool: &SqlitePool, act_id: Uuid) -> i64 {
    let mut conn = pool.acquire().await.expect("acquire");
    query_scalar("SELECT to_seq FROM act WHERE id = ?1")
        .bind(act_id.to_string())
        .fetch_one(&mut *conn)
        .await
        .expect("read to_seq")
}

async fn act_checkpoint(pool: &SqlitePool, act_id: Uuid) -> Option<i64> {
    let mut conn = pool.acquire().await.expect("acquire");
    query_scalar("SELECT digest_to_seq FROM act WHERE id = ?1")
        .bind(act_id.to_string())
        .fetch_one(&mut *conn)
        .await
        .expect("read watermark")
}

async fn act_status(pool: &SqlitePool, act_id: Uuid) -> String {
    let mut conn = pool.acquire().await.expect("acquire");
    query_scalar("SELECT status FROM act WHERE id = ?1")
        .bind(act_id.to_string())
        .fetch_one(&mut *conn)
        .await
        .expect("read status")
}

async fn state_characters_present(pool: &SqlitePool, adventure_id: Uuid) -> Vec<String> {
    let mut conn = pool.acquire().await.expect("acquire");
    get_state(&mut *conn, adventure_id)
        .await
        .expect("retrieve a state")
        .expect("to have one state")
        .characters_present
}
