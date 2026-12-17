use crate::backend::application::helper::setup_db;
use crate::backend::persistence::helper::seed_adventure;
use living_voices::backend::domain::character::{Character, CharacterStatus};
use living_voices::backend::persistence::characters_persistence::insert_character;
use living_voices::backend::persistence::session_persistence::{
    create_session, get_session_character_appearance, seed_session, update_session_character_body,
    update_session_character_pose,
};
use sqlx::Row;
use uuid::Uuid;

#[tokio::test]
async fn session_character_body_update_leaves_the_original_character_alone() {
    let (pool, _db) = setup_db().await;
    let adventure = seed_adventure(&pool).await;
    let character = Character::new(
        Uuid::new_v4(),
        "Mara Venn".to_string(),
        "female".to_string(),
        adventure.id,
        "A tide-singer",
        "",
        CharacterStatus::Present,
        false,
    )
    .with_appearance_current_body("authored body");
    let mut conn = pool.acquire().await.expect("acquire");
    insert_character(&mut conn, adventure.id, &character)
        .await
        .expect("insert character");

    let session_id = create_session(&mut conn, adventure.id)
        .await
        .expect("create session");
    seed_session(&mut conn, session_id, adventure.id)
        .await
        .expect("seed session");

    update_session_character_body(&mut conn, session_id, character.id, Some("story body"))
        .await
        .expect("update session body");
    update_session_character_pose(&mut conn, session_id, character.id, Some("kneeling"))
        .await
        .expect("update session pose");

    let appearance = get_session_character_appearance(&mut conn, session_id)
        .await
        .expect("get session appearance");
    let stored = appearance.get(&character.id).expect("session character");
    assert_eq!(stored.body.as_deref(), Some("story body"));
    assert_eq!(stored.pose.as_deref(), Some("kneeling"));

    let authored_body: Option<String> =
        sqlx::query("SELECT appearance_current_body FROM character WHERE id = ?1")
            .bind(character.id.to_string())
            .fetch_one(&mut *conn)
            .await
            .expect("query character")
            .get("appearance_current_body");
    assert_eq!(authored_body.as_deref(), Some("authored body"));
}

#[tokio::test]
async fn clearing_the_session_body_persists_none() {
    let (pool, _db) = setup_db().await;
    let adventure = seed_adventure(&pool).await;
    let character = Character::new(
        Uuid::new_v4(),
        "Mara Venn".to_string(),
        "female".to_string(),
        adventure.id,
        "A tide-singer",
        "",
        CharacterStatus::Present,
        false,
    )
    .with_appearance_current_body("authored body");
    let mut conn = pool.acquire().await.expect("acquire");
    insert_character(&mut conn, adventure.id, &character)
        .await
        .expect("insert character");
    let session_id = create_session(&mut conn, adventure.id)
        .await
        .expect("create session");
    seed_session(&mut conn, session_id, adventure.id)
        .await
        .expect("seed session");

    update_session_character_body(&mut conn, session_id, character.id, None)
        .await
        .expect("clear session body");

    let appearance = get_session_character_appearance(&mut conn, session_id)
        .await
        .expect("get session appearance");
    assert_eq!(
        appearance
            .get(&character.id)
            .expect("session character")
            .body,
        None
    );
}
