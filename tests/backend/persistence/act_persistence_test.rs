use crate::backend::application::helper::setup_db;
use crate::backend::persistence::helper::{seed_act, seed_adventure, seed_message};
use living_voices::backend::domain::memory::{Act, ActStatus};
use living_voices::backend::persistence::act_persistence::{
    activate_next_act, close_act, count_messages_per_act, delete_act, get_active_act, get_acts,
    upsert_act,
};

#[tokio::test]
async fn insert_act_persists_a_new_act() {
    let (pool, _db) = setup_db().await;
    let adventure = seed_adventure(&pool).await;
    let mut conn = pool.acquire().await.expect("acquire");

    let act = Act::new(adventure.id, 1, "recover the crown").with_status(ActStatus::Active);
    upsert_act(&mut conn, &act).await.expect("insert act");

    let loaded = get_active_act(&mut conn, adventure.id)
        .await
        .expect("get")
        .expect("active act");
    assert_eq!(loaded.id, act.id);
    assert_eq!(loaded.goal, "recover the crown");
    assert_eq!(loaded.status, ActStatus::Active);
}

#[tokio::test]
async fn get_active_act_returns_only_the_active_one() {
    let (pool, _db) = setup_db().await;
    let adventure = seed_adventure(&pool).await;
    seed_act(&pool, adventure.id, 1, "resolved", Some(1), Some("done")).await;
    let active_id = seed_act(&pool, adventure.id, 2, "active", None, None).await;
    let mut conn = pool.acquire().await.expect("acquire");

    let act = get_active_act(&mut conn, adventure.id)
        .await
        .expect("get")
        .expect("an active act");
    assert_eq!(act.id, active_id);
    assert_eq!(act.ordinal, 2);
}

#[tokio::test]
async fn get_active_act_is_none_when_none_active() {
    let (pool, _db) = setup_db().await;
    let adventure = seed_adventure(&pool).await;
    seed_act(&pool, adventure.id, 1, "resolved", Some(1), Some("done")).await;
    let mut conn = pool.acquire().await.expect("acquire");

    assert!(
        get_active_act(&mut conn, adventure.id)
            .await
            .expect("get")
            .is_none()
    );
}

#[tokio::test]
async fn get_act_returns_every_act() {
    let (pool, _db) = setup_db().await;
    let adventure = seed_adventure(&pool).await;
    seed_act(&pool, adventure.id, 1, "resolved", Some(1), Some("done")).await;
    seed_act(&pool, adventure.id, 2, "active", None, None).await;
    let mut conn = pool.acquire().await.expect("acquire");

    let acts = get_acts(&mut conn, adventure.id).await.expect("get acts");
    assert_eq!(
        acts.iter().map(|act| act.ordinal).collect::<Vec<_>>(),
        vec![1, 2]
    );
}

#[tokio::test]
async fn close_act_writes_the_summary_and_status() {
    let (pool, _db) = setup_db().await;
    let adventure = seed_adventure(&pool).await;
    let act_id = seed_act(&pool, adventure.id, 1, "active", Some(1), None).await;
    let mut conn = pool.acquire().await.expect("acquire");

    close_act(
        &mut conn,
        act_id,
        "ACT 1: the crown recovered",
        "They recovered the crown and fled north.",
        &ActStatus::Resolved.to_string(),
        12,
    )
    .await
    .expect("close act");

    let (index_line, digest, status, to_seq): (Option<String>, Option<String>, String, u16) =
        sqlx::query_as("SELECT index_line, digest, status, to_seq FROM act WHERE id = ?1")
            .bind(act_id.to_string())
            .fetch_one(&mut *conn)
            .await
            .expect("row");
    assert_eq!(index_line.as_deref(), Some("ACT 1: the crown recovered"));
    assert_eq!(
        digest.as_deref(),
        Some("They recovered the crown and fled north.")
    );
    assert_eq!(status, "resolved");
    assert_eq!(to_seq, 12);
}

#[tokio::test]
async fn count_messages_per_act_counts_from_the_active_act_start() {
    let (pool, _db) = setup_db().await;
    let adventure = seed_adventure(&pool).await;
    let first = seed_message(&pool, adventure.id, "line 1").await;
    seed_message(&pool, adventure.id, "line 2").await;
    seed_message(&pool, adventure.id, "line 3").await;

    // The active act starts at the second message.
    seed_act(&pool, adventure.id, 1, "active", Some(first + 1), None).await;
    let mut conn = pool.acquire().await.expect("acquire");

    let count = count_messages_per_act(&mut conn, adventure.id)
        .await
        .expect("count");
    assert_eq!(count, 2);
}

#[tokio::test]
async fn activate_next_act_promotes_the_act_after_the_closed_one() {
    let (pool, _db) = setup_db().await;
    let adventure = seed_adventure(&pool).await;
    // Act 1 has reached a terminal state; act 2 is waiting unstarted.
    seed_act(&pool, adventure.id, 1, "resolved", Some(1), Some("done")).await;
    let next_id = seed_act(&pool, adventure.id, 2, "unstarted", None, None).await;
    let mut conn = pool.acquire().await.expect("acquire");

    let new_act = activate_next_act(&mut conn, adventure.id, 10)
        .await
        .expect("activate next");

    let active = new_act.expect("an active act");
    assert_eq!(active.id, next_id);
    assert_eq!(active.ordinal, 2);
    assert_eq!(active.from_seq, 10);
}

#[tokio::test]
async fn delete_act_removes_only_the_named_row_and_tolerates_a_missing_one() {
    // given: an adventure with two acts
    let (pool, _db) = setup_db().await;
    let adventure = seed_adventure(&pool).await;
    let doomed = seed_act(&pool, adventure.id, 1, "unstarted", None, None).await;
    let kept = seed_act(&pool, adventure.id, 2, "unstarted", None, None).await;
    let mut conn = pool.acquire().await.expect("acquire");

    // when: one of them is deleted
    delete_act(&mut conn, doomed).await.expect("delete act");

    // then: only the other one remains, untouched
    let acts = get_acts(&mut conn, adventure.id).await.expect("get acts");
    assert_eq!(acts.len(), 1);
    assert_eq!(acts[0].id, kept);

    // and: deleting it again is a no-op rather than an error
    delete_act(&mut conn, doomed)
        .await
        .expect("deleting a missing act succeeds");
    let acts = get_acts(&mut conn, adventure.id).await.expect("get acts");
    assert_eq!(acts.len(), 1);
    assert_eq!(acts[0].id, kept);
}
