use crate::backend::application::helper::setup_db;
use chrono::Utc;
use living_voices::backend::domain::adventure::{Adventure, AdventureStatus, Provenance};
use living_voices::backend::domain::lore::Lore;
use living_voices::backend::domain::narrator::Narrator;
use living_voices::backend::persistence::adventure_persistence::{
    get_adventure_summaries, insert_adventure, update_adventure,
};
use uuid::Uuid;

#[tokio::test]
async fn insert_adventure_persists_core_columns() {
    let (pool, _db) = setup_db().await;
    let mut conn = pool.acquire().await.expect("acquire");
    let adventure_id = Uuid::new_v4();
    insert_adventure(
        &mut conn,
        adventure_id,
        "Tides of Glass",
        "A drowned city",
        "tense",
        "Mara Venn",
        vec![],
    )
    .await
    .expect("insert");

    let (title, headline, tone, author): (String, String, String, String) =
        sqlx::query_as("SELECT title, headline, tone, author FROM adventure WHERE id = ?1")
            .bind(adventure_id.to_string())
            .fetch_one(&pool)
            .await
            .expect("row");
    assert_eq!(title, "Tides of Glass");
    assert_eq!(headline, "A drowned city");
    assert_eq!(tone, "tense");
    assert_eq!(author, "Mara Venn");
}

#[tokio::test]
async fn insert_adventure_normalizes_and_attaches_tags() {
    let (pool, _db) = setup_db().await;
    let mut conn = pool.acquire().await.expect("acquire");
    let adventure_id = Uuid::new_v4();
    insert_adventure(
        &mut conn,
        adventure_id,
        "A",
        "B",
        "",
        "",
        vec!["Coastal".into(), "Mystery".into()],
    )
    .await
    .expect("insert");

    let tags: Vec<String> =
        sqlx::query_scalar("SELECT tag FROM adventure_tag WHERE adventure_id = ?1 ORDER BY tag")
            .bind(adventure_id.to_string())
            .fetch_all(&pool)
            .await
            .expect("tags");
    assert_eq!(tags, vec!["coastal".to_string(), "mystery".to_string()]);
}

#[tokio::test]
async fn get_adventure_summaries_includes_tags() {
    let (pool, _db) = setup_db().await;

    // given
    let mut conn = pool.acquire().await.expect("acquire");
    let adventure_id = Uuid::new_v4();
    insert_adventure(
        &mut conn,
        adventure_id,
        "A",
        "B",
        "",
        "",
        vec!["fantasy".into(), "dark".into()],
    )
    .await
    .expect("insert");

    // when
    let summaries = get_adventure_summaries(&mut conn).await.expect("summaries");

    // then
    let summary = summaries
        .iter()
        .find(|summary| summary.id == adventure_id)
        .expect("summary");
    let mut tags = summary.tags.clone();
    tags.sort();
    assert_eq!(tags, vec!["dark".to_string(), "fantasy".to_string()]);
}

#[tokio::test]
async fn an_authored_provenance_survives_the_round_trip() {
    // given an adventure whose author has named themselves and picked a licence
    let (pool, _db) = setup_db().await;
    let mut conn = pool.acquire().await.expect("acquire");
    let adventure_id = Uuid::new_v4();
    insert_adventure(&mut conn, adventure_id, "A", "B", "", "", vec![])
        .await
        .expect("insert");
    let adventure = Adventure::new(
        adventure_id,
        "A",
        "B",
        Narrator::new(Uuid::new_v4(), adventure_id, "The Keeper", ""),
        "",
        Lore::new(Uuid::new_v4(), ""),
        AdventureStatus::Draft,
        Utc::now(),
        Utc::now(),
    )
    .with_provenance(Provenance {
        author: "Mara Venn".to_string(),
        license: Some("CC BY-NC-SA 4.0".to_string()),
    });

    // when it is saved and read back as a catalogue summary
    update_adventure(&mut conn, &adventure)
        .await
        .expect("update");
    let summaries = get_adventure_summaries(&mut conn).await.expect("summaries");

    // then the summary carries it, and both columns landed
    let summary = summaries
        .iter()
        .find(|summary| summary.id == adventure_id)
        .expect("summary");
    assert_eq!(summary.provenance.author, "Mara Venn");
    assert_eq!(
        summary.provenance.license.as_deref(),
        Some("CC BY-NC-SA 4.0")
    );

    let (author, license): (String, Option<String>) =
        sqlx::query_as("SELECT author, license FROM adventure WHERE id = ?1")
            .bind(adventure_id.to_string())
            .fetch_one(&pool)
            .await
            .expect("row");
    assert_eq!(author, "Mara Venn");
    assert_eq!(license.as_deref(), Some("CC BY-NC-SA 4.0"));
}
