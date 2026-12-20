use crate::backend::application::helper::{
    detached_adventure_manager, setup_db, start_adventure_with_default_cast,
};
use living_voices::backend::application::{
    adventure_manager::{AdventureManager, AdventureManagerError},
    state::SharedState,
};
use living_voices::backend::domain::adventure::AdventureStatus;
use living_voices::backend::domain::character::{Character, CharacterStatus};
use living_voices::backend::domain::memory::{Act, ActStatus, Fact};
use living_voices::backend::domain::message::Message;
use living_voices::backend::persistence::act_persistence::get_acts;
use living_voices::backend::persistence::adventure_persistence::get_adventure;
use living_voices::backend::persistence::characters_persistence::insert_character;
use living_voices::backend::persistence::fact_persistence::get_facts;
use living_voices::backend::persistence::session_persistence::{create_session, seed_session};
use living_voices::backend::persistence::state_persistence::get_state;
use uuid::Uuid;

mod lifecycle {
    use super::*;

    #[tokio::test]
    async fn create_adventure_creates_default_entities_and_initial_shared_state() {
        // when: creating an adventure
        let (pool, _db) = setup_db().await;
        let state = SharedState::new();
        let adventure_manager = detached_adventure_manager(&state, &pool);
        let adventure = adventure_manager
            .create_adventure(
                "Test adventure".into(),
                "A drowned city".into(),
                "tense".into(),
            )
            .await
            .expect("create adventure");

        // then: the adventure carries what the caller passed in
        assert_eq!(adventure.title, "Test adventure");
        assert_eq!(adventure.headline, "A drowned city");
        assert_eq!(adventure.tone, "tense");

        // and: it has a default narrator
        assert_eq!(adventure.narrator.adventure_id, adventure.id);
        assert_eq!(adventure.narrator.name, "Narrator");
        assert!(!adventure.narrator.instructions.trim().is_empty());

        // and: it has an empty default lore
        assert_eq!(adventure.lore.text, "");

        // and: the only character is the default player named "You"
        assert_eq!(adventure.characters.len(), 1);
        let player = &adventure.characters[0];
        assert_eq!(player.name, "You");
        assert!(player.is_player);

        let mut conn = pool.acquire().await.expect("acquire");

        // and: the adventure has its single initial state row with unknown defaults
        let state_row = get_state(&mut conn, adventure.id)
            .await
            .expect("get")
            .expect("an adventure must have its initial state row");
        assert_eq!(state_row.adventure_id, adventure.id);
        assert_eq!(state_row.day, "unknown");
        assert_eq!(state_row.place, "unknown");
        assert_eq!(state_row.place_description, "unknown");
        assert!(state_row.characters_present.is_empty());
        assert!(state_row.open_threads.is_empty());
        assert!(state_row.character_conditions.is_empty());

        // and: the adventure has exactly one initial act, unstarted and empty
        let acts = get_acts(&mut conn, adventure.id).await.expect("get acts");
        assert_eq!(acts.len(), 1);
        let act_row = acts
            .first()
            .expect("an adventure must have its initial act row");
        assert_eq!(act_row.adventure_id, adventure.id);
        assert_eq!(act_row.ordinal, 0);
        assert_eq!(act_row.goal, Act::DEFAULT_ACT_GOAL);
        assert_eq!(act_row.status, ActStatus::Unstarted);
        assert!(act_row.index_line.is_none());
        assert!(act_row.digest.is_none());
        assert_eq!(act_row.from_seq, 0);
        assert_eq!(act_row.to_seq, 0);

        // and: a fresh adventure carries no facts yet
        let facts = get_facts(&mut conn, adventure.id).await.expect("get facts");
        assert!(facts.is_empty());

        // and: creating seeds the shared state with the same entities
        let snapshot = adventure_manager.current_snapshot();
        assert_eq!(
            snapshot.current_adventure.expect("adventure in state").id,
            adventure.id
        );
        assert_eq!(snapshot.current_act.expect("act in state").id, act_row.id);
        assert_eq!(
            snapshot.current_state.expect("state in state").id,
            state_row.id
        );
        assert_eq!(snapshot.player.expect("player in state").id, player.id);
        assert!(snapshot.current_facts.is_empty());
    }

    #[tokio::test]
    async fn create_adventure_starts_as_a_draft() {
        let (pool, _db) = setup_db().await;
        let state = SharedState::new();
        let adventure_manager = detached_adventure_manager(&state, &pool);

        let adventure = adventure_manager
            .create_adventure("Draft".into(), "A new tale".into(), "tense".into())
            .await
            .expect("create adventure");

        assert_eq!(adventure.status, AdventureStatus::Draft);
    }

    #[tokio::test]
    async fn starting_an_adventure_updates_shared_state() {
        // given: creating an adventure
        let (pool, _db) = setup_db().await;
        let state = SharedState::new();
        let adventure_manager = detached_adventure_manager(&state, &pool);
        let adventure = adventure_manager
            .create_adventure(
                "Test adventure".into(),
                "A drowned city".into(),
                "tense".into(),
            )
            .await
            .expect("create adventure");

        // when: the initial act has a goal and the adventure is started
        let default_act = adventure_manager
            .current_snapshot()
            .current_act
            .expect("an act");

        let updated_act = Act {
            id: default_act.id,
            adventure_id: adventure.id,
            ordinal: default_act.ordinal,
            goal: "Reach the frozen tavern".to_string(),
            trigger: None,
            status: ActStatus::Active,
            index_line: default_act.index_line,
            digest: default_act.digest,
            running_digest: default_act.running_digest,
            digested_up_to_seq: default_act.digested_up_to_seq,
            from_seq: default_act.from_seq,
            to_seq: default_act.to_seq,
            last_closure_score: default_act.last_closure_score,
            created_at: default_act.created_at,
            updated_at: default_act.updated_at,
        };
        let _ = adventure_manager.upsert_act(&updated_act).await;

        adventure_manager
            .start_adventure(adventure.id, None, &|_| {})
            .await
            .expect("start adventure");

        // then: start repopulates the shared state from persisted entities
        let snapshot = adventure_manager.current_snapshot();
        assert_eq!(
            snapshot.current_adventure.expect("current adventure").id,
            adventure.id
        );
        let session_id = snapshot.current_session_id.expect("started a session");
        assert_eq!(
            adventure_manager
                .get_session_acts(session_id)
                .await
                .expect("session acts")[0]
                .goal,
            "Reach the frozen tavern"
        );
        let current_act = snapshot.current_act.expect("current act");
        assert_eq!(current_act.goal, "Reach the frozen tavern");
        assert_eq!(current_act.status, ActStatus::Active);
        assert!(snapshot.current_facts.is_empty());
    }

    #[tokio::test]
    async fn update_status_persists_and_refreshes_shared_state() {
        // given: a freshly created draft adventure held in shared state
        let (pool, _db) = setup_db().await;
        let state = SharedState::new();
        let adventure_manager = detached_adventure_manager(&state, &pool);
        let adventure = adventure_manager
            .create_adventure("Draft".into(), "A new tale".into(), "tense".into())
            .await
            .expect("create adventure");

        // when: publishing it
        adventure_manager
            .update_status(adventure.id, AdventureStatus::Public)
            .await
            .expect("update status");

        // then: the change is persisted
        let mut conn = pool.acquire().await.expect("acquire");
        let reloaded = get_adventure(&mut conn, adventure.id)
            .await
            .expect("reload");
        assert_eq!(reloaded.status, AdventureStatus::Public);

        // and: the in-memory current adventure reflects it too
        let snapshot = adventure_manager.current_snapshot();
        assert_eq!(
            snapshot
                .current_adventure
                .expect("current adventure")
                .status,
            AdventureStatus::Public
        );
    }

    #[tokio::test]
    async fn load_adventure_fills_shared_state_without_starting_the_adventure() {
        // given: a draft whose only act still has the placeholder goal
        let (pool, _db) = setup_db().await;
        let adventure_manager = detached_adventure_manager(&SharedState::new(), &pool);
        let adventure = adventure_manager
            .create_adventure("Draft".into(), "A new tale".into(), "tense".into())
            .await
            .expect("create adventure");

        // and: it has a freshly seeded session to load
        let session_id = {
            let mut conn = pool.acquire().await.expect("acquire");
            let session_id = create_session(&mut conn, adventure.id)
                .await
                .expect("create session");
            seed_session(&mut conn, session_id, adventure.id)
                .await
                .expect("seed session");
            session_id
        };

        // when: loading it into a fresh manager's state
        let other_manager = detached_adventure_manager(&SharedState::new(), &pool);
        let snapshot = other_manager
            .load_adventure(adventure.id, session_id)
            .await
            .expect("load adventure");

        // then: the adventure and its first act are in state
        assert_eq!(
            snapshot.current_adventure.expect("adventure").id,
            adventure.id
        );
        let loaded_act = snapshot.current_act.expect("first act");
        assert_eq!(loaded_act.ordinal, 0);

        // and: the act was not activated, in state or in the database
        assert_eq!(loaded_act.status, ActStatus::Unstarted);
        let mut conn = pool.acquire().await.expect("acquire");
        let acts = get_acts(&mut conn, adventure.id).await.expect("get acts");
        assert!(acts.iter().all(|act| act.status == ActStatus::Unstarted));
    }

    #[tokio::test]
    async fn start_adventure_requires_every_act_to_have_a_goal() {
        // given: a draft with a valid first act and a second act left on the placeholder
        let (pool, _db) = setup_db().await;
        let adventure_manager = detached_adventure_manager(&SharedState::new(), &pool);
        let adventure = adventure_manager
            .create_adventure("Draft".into(), "A new tale".into(), "tense".into())
            .await
            .expect("create adventure");

        let mut first = adventure_manager
            .get_authored_acts(adventure.id)
            .await
            .expect("acts")[0]
            .clone();
        first.goal = "Reach the frozen tavern".to_string();
        adventure_manager
            .upsert_act(&first)
            .await
            .expect("save first act");
        adventure_manager
            .upsert_act(&Act::new(adventure.id, 1, Act::DEFAULT_ACT_GOAL))
            .await
            .expect("save second act");

        // when: starting
        let error = adventure_manager
            .start_adventure(adventure.id, None, &|_| {})
            .await
            .expect_err("a placeholder act must block the start");

        // then: it is refused, and nothing was activated
        assert!(matches!(
            error,
            AdventureManagerError::AdventureIncomplete(_)
        ));
        let acts = adventure_manager
            .get_authored_acts(adventure.id)
            .await
            .expect("acts");
        assert!(acts.iter().all(|act| act.status == ActStatus::Unstarted));

        // and: once the second act has a goal, starting activates the first act only
        let mut second = acts[1].clone();
        second.goal = "Bargain with the still crowd".to_string();
        adventure_manager
            .upsert_act(&second)
            .await
            .expect("fix second act");
        adventure_manager
            .start_adventure(adventure.id, None, &|_| {})
            .await
            .expect("start adventure");

        let session_id = adventure_manager
            .current_snapshot()
            .current_session_id
            .expect("started a session");
        let acts = adventure_manager
            .get_session_acts(session_id)
            .await
            .expect("session acts");
        assert_eq!(acts[0].status, ActStatus::Active);
        assert_eq!(acts[1].status, ActStatus::Unstarted);
    }
}

mod authoring {
    use super::*;

    #[tokio::test]
    async fn update_adventure_overwrites_fields_narrator_and_lore() {
        // given: a draft adventure with its default narrator and empty lore
        let (pool, _db) = setup_db().await;
        let state = SharedState::new();
        let adventure_manager = detached_adventure_manager(&state, &pool);
        let mut adventure = adventure_manager
            .create_adventure("Old title".into(), "Old headline".into(), "calm".into())
            .await
            .expect("create adventure");

        // when: editing every owned field, including the narrator and the lore entity
        adventure.title = "New title".to_string();
        adventure.headline = "New headline".to_string();
        adventure.tone = "tense".to_string();
        adventure.status = AdventureStatus::Private;
        adventure.narrator.name = "The Tide".to_string();
        adventure.narrator.instructions = "ominous".to_string();
        adventure.lore.text = "The city drowned in a single night.".to_string();

        let updated = adventure_manager
            .update_adventure(&adventure)
            .await
            .expect("update adventure");

        // then: the returned adventure carries the edits
        assert_eq!(updated.title, "New title");
        assert_eq!(updated.headline, "New headline");
        assert_eq!(updated.tone, "tense");
        assert_eq!(updated.status, AdventureStatus::Private);
        assert_eq!(updated.narrator.name, "The Tide");
        assert_eq!(updated.narrator.instructions, "ominous");
        assert_eq!(updated.lore.text, "The city drowned in a single night.");

        // and: a fresh read from the database agrees
        let mut conn = pool.acquire().await.expect("acquire");
        let reloaded = get_adventure(&mut conn, adventure.id)
            .await
            .expect("reload");
        assert_eq!(reloaded.title, "New title");
        assert_eq!(reloaded.narrator.name, "The Tide");
        assert_eq!(reloaded.lore.text, "The city drowned in a single night.");
    }

    #[tokio::test]
    async fn save_opening_replaces_the_first_lines_and_keeps_who_spoke() {
        // given: an adventure with a narrator and a player
        let (pool, _db) = setup_db().await;
        let state = SharedState::new();
        let adventure_manager = detached_adventure_manager(&state, &pool);
        let adventure = adventure_manager
            .create_adventure(
                "Test adventure".into(),
                "A drowned city".into(),
                "tense".into(),
            )
            .await
            .expect("create adventure");
        let player = adventure.characters[0].clone();

        // when: the opening is saved with the narrator and then the player
        let lines = vec![
            Message::new(
                adventure.id,
                None,
                Some(adventure.narrator.id),
                "The tide came in.".to_string(),
                false,
            ),
            Message::new(
                adventure.id,
                Some(player.id),
                None,
                "Not again.".to_string(),
                false,
            ),
        ];
        adventure_manager
            .save_opening(adventure.id, &lines)
            .await
            .expect("save opening");

        // then: both lines are stored in the order they were written
        let messages = adventure_manager
            .get_authored_messages(adventure.id, 10)
            .await
            .expect("messages");
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[0].text, "The tide came in.");
        assert_eq!(messages[0].narrator_id, Some(adventure.narrator.id));
        assert_eq!(messages[1].text, "Not again.");
        assert_eq!(messages[1].character_id, Some(player.id));

        // when: the opening is saved again with a single line
        adventure_manager
            .save_opening(adventure.id, &lines[..1])
            .await
            .expect("rewrite opening");

        // then: the old lines are gone, not appended to
        let messages = adventure_manager
            .get_authored_messages(adventure.id, 10)
            .await
            .expect("messages");
        assert_eq!(messages.len(), 1);
        assert_eq!(messages[0].text, "The tide came in.");

        // and: once the adventure leaves the draft, the opening is frozen
        adventure_manager
            .update_status(adventure.id, AdventureStatus::Public)
            .await
            .expect("publish");
        let error = adventure_manager
            .save_opening(adventure.id, &lines)
            .await
            .expect_err("only a draft keeps its opening editable");
        assert!(matches!(error, AdventureManagerError::NotDraft(_)));
    }

    #[tokio::test]
    async fn saving_the_scene_state_and_facts_refreshes_the_shared_state() {
        // given: an adventure whose state and facts only hold their defaults
        let (pool, _db) = setup_db().await;
        let state = SharedState::new();
        let adventure_manager = detached_adventure_manager(&state, &pool);
        let adventure = adventure_manager
            .create_adventure(
                "Test adventure".into(),
                "A drowned city".into(),
                "tense".into(),
            )
            .await
            .expect("create adventure");

        // when: the opening names where and when it begins, with one fact
        let mut scene = adventure_manager
            .get_authored_state(adventure.id)
            .await
            .expect("state")
            .expect("an adventure always has a state row");
        scene.place = "the drowned harbour".to_string();
        scene.day = "the first night of the tide".to_string();
        let facts = vec![Fact::new("the harbour", "keeps the debts of the drowned")];
        adventure_manager
            .upsert_authored_state(&scene)
            .await
            .expect("save state");
        adventure_manager
            .upsert_authored_facts(adventure.id, &facts)
            .await
            .expect("save facts");

        // then: both are stored
        let stored_state = adventure_manager
            .get_authored_state(adventure.id)
            .await
            .expect("state")
            .expect("state row");
        assert_eq!(stored_state.place, "the drowned harbour");
        assert_eq!(stored_state.day, "the first night of the tide");
        assert_eq!(
            adventure_manager
                .get_authored_facts(adventure.id)
                .await
                .expect("facts"),
            facts
        );

        // and: the shared state the managers read from carries them too
        let snapshot = adventure_manager.current_snapshot();
        assert_eq!(
            snapshot.current_state.map(|scene| scene.place),
            Some("the drowned harbour".to_string())
        );
        assert_eq!(snapshot.current_facts, facts);
    }

    #[tokio::test]
    async fn multiline_lore_reopens_without_breaking_the_cast_query() {
        // given: a draft whose lore the story editor saved across blank lines, quotes included
        let (pool, _db) = setup_db().await;
        let state = SharedState::new();
        let adventure_manager = detached_adventure_manager(&state, &pool);
        let mut adventure = adventure_manager
            .create_adventure(
                "Test adventure".into(),
                "A drowned city".into(),
                "tense".into(),
            )
            .await
            .expect("create adventure");
        adventure.lore.text =
            "The resistance calls it a warehouse.\n\nWaiting to be \"offered\".".to_string();
        adventure_manager
            .update_adventure(&adventure)
            .await
            .expect("save lore");

        // when: the builder opens it again
        let reopened = adventure_manager
            .get_adventure(adventure.id)
            .await
            .expect("reopen");

        // then: the lore comes back intact
        assert_eq!(reopened.lore.text, adventure.lore.text);
    }

    #[tokio::test]
    async fn delete_act_removes_the_saved_act_and_leaves_the_rest_of_the_draft_alone() {
        // given: a draft with its initial act and a second one the builder added
        let (pool, _db) = setup_db().await;
        let adventure_manager = detached_adventure_manager(&SharedState::new(), &pool);
        let adventure = adventure_manager
            .create_adventure("Draft".into(), "A new tale".into(), "tense".into())
            .await
            .expect("create adventure");
        let second = Act::new(adventure.id, 1, "Bargain with the still crowd");
        adventure_manager
            .upsert_act(&second)
            .await
            .expect("save second act");

        // when: the builder removes it
        adventure_manager
            .delete_act(second.id)
            .await
            .expect("delete act");

        // then: only the initial act is still there, through the manager and the database
        let acts = adventure_manager
            .get_authored_acts(adventure.id)
            .await
            .expect("acts");
        assert_eq!(acts.len(), 1);
        assert_eq!(acts[0].ordinal, 0);
        assert_ne!(acts[0].id, second.id);

        let mut conn = pool.acquire().await.expect("acquire");
        let persisted = get_acts(&mut conn, adventure.id).await.expect("get acts");
        assert_eq!(persisted.len(), 1);
        assert_eq!(persisted[0].id, acts[0].id);

        // and: the draft still starts once its remaining act has a goal
        let mut remaining = acts[0].clone();
        remaining.goal = "Reach the frozen tavern".to_string();
        adventure_manager
            .upsert_act(&remaining)
            .await
            .expect("save remaining act");
        adventure_manager
            .start_adventure(adventure.id, None, &|_| {})
            .await
            .expect("a draft without the removed act is still startable");
    }

    #[tokio::test]
    async fn upsert_act_only_promotes_an_act_once_it_is_active() {
        // given: a draft whose default act is in shared state and a second act to save
        let (pool, _db) = setup_db().await;
        let adventure_manager = detached_adventure_manager(&SharedState::new(), &pool);
        let adventure = adventure_manager
            .create_adventure("Draft".into(), "A new tale".into(), "tense".into())
            .await
            .expect("create adventure");
        let first_act_id = adventure_manager
            .current_snapshot()
            .current_act
            .expect("default act")
            .id;
        let mut second = Act::new(adventure.id, 1, "Bargain with the still crowd");

        // when: the second act is saved while it is still unstarted
        adventure_manager
            .upsert_act(&second)
            .await
            .expect("save act");

        // then: the current act stays the first one
        assert_eq!(
            adventure_manager
                .current_snapshot()
                .current_act
                .expect("current act")
                .id,
            first_act_id
        );

        // when: the same act becomes active
        second.status = ActStatus::Active;
        adventure_manager
            .upsert_act(&second)
            .await
            .expect("activate act");

        // then: it replaces the current act in shared state
        assert_eq!(
            adventure_manager
                .current_snapshot()
                .current_act
                .expect("current act")
                .id,
            second.id
        );
    }
}

mod hub {
    use super::*;

    #[tokio::test]
    async fn the_hub_lists_every_adventure_and_only_the_ones_underway() {
        // given: one started adventure and one draft that was never begun
        let (pool, _db) = setup_db().await;
        let state = SharedState::new();
        let adventure_manager = start_adventure_with_default_cast(&pool, &state).await;
        let underway = adventure_manager
            .current_adventure()
            .expect("current adventure");
        let draft = adventure_manager
            .create_adventure(
                "Unstarted draft".into(),
                "Nobody walked it".into(),
                "calm".into(),
            )
            .await
            .expect("create draft");

        // when: the hub asks for its lists
        let summaries = adventure_manager
            .get_adventures_summaries()
            .await
            .expect("summaries");
        let ongoing = adventure_manager
            .get_ongoing_adventures()
            .await
            .expect("ongoing adventures");

        // then: both adventures are in the summaries
        assert!(summaries.iter().any(|summary| summary.id == underway.id));
        assert!(summaries.iter().any(|summary| summary.id == draft.id));

        // and: only the started one is ongoing, with its active act and total count
        assert_eq!(ongoing.len(), 1);
        assert_eq!(ongoing[0].adventure.id, underway.id);
        assert_eq!(ongoing[0].current_act, 0);
        assert_eq!(ongoing[0].total_acts, 2);
    }
}

mod provenance {
    use super::*;

    #[tokio::test]
    async fn created_adventures_are_signed_with_the_player_username() {
        use living_voices::backend::persistence::player_persistence::set_username;

        let (pool, _db) = setup_db().await;
        let state = SharedState::new();
        let adventure_manager = detached_adventure_manager(&state, &pool);
        {
            let mut conn = pool.acquire().await.expect("acquire");
            set_username(&mut conn, "Foxu").await.expect("set username");
        }

        let adventure = adventure_manager
            .create_adventure("Signed tale".into(), "By the player".into(), "calm".into())
            .await
            .expect("create adventure");

        assert_eq!(adventure.provenance.author, "Foxu");

        let mut conn = pool.acquire().await.expect("acquire");
        let author: String = sqlx::query_scalar("SELECT author FROM adventure WHERE id = ?1")
            .bind(adventure.id.to_string())
            .fetch_one(&mut *conn)
            .await
            .expect("author");
        assert_eq!(author, "Foxu");
    }

    #[tokio::test]
    async fn seeded_adventures_are_signed_with_the_player_username() {
        use living_voices::backend::persistence::player_persistence::set_username;
        use living_voices::backend::persistence::seed_one;

        let (pool, db) = setup_db().await;
        {
            let mut conn = pool.acquire().await.expect("acquire");
            set_username(&mut conn, "Foxu").await.expect("set username");
        }

        let id = seed_one(db.0.to_string_lossy().as_ref(), "The Ghost Light")
            .await
            .expect("seed adventure");

        let author: String = sqlx::query_scalar("SELECT author FROM adventure WHERE id = ?1")
            .bind(id.to_string())
            .fetch_one(&pool)
            .await
            .expect("author");
        assert_eq!(author, "Foxu");
    }
}

mod packaging {
    use super::*;

    #[tokio::test]
    async fn export_and_import_round_trip_through_the_manager() {
        use living_voices::backend::application::document::schema_exporter::SchemaExporter;
        use living_voices::backend::application::document::schema_importer::SchemaImporter;
        use living_voices::backend::application::engines::EnginesHandle;
        use living_voices::backend::application::gallery::adventure_gallery::AdventureGallery;
        use living_voices::backend::application::gallery::character_gallery::CharacterGallery;
        use living_voices::config::runtime_paths::RuntimePaths;
        use living_voices::config::{Config, ConfigHandle};

        let (pool, _db) = setup_db().await;
        let state = SharedState::new();
        let root = std::env::temp_dir().join(format!(
            "living_voices_manager_export_{}",
            uuid::Uuid::new_v4()
        ));
        let gallery = root.join("gallery");
        let export_dir = root.join("export");

        let mut config = Config::default();
        config.settings.models.image.output_dir = gallery.clone();
        let character_gallery = CharacterGallery::new(gallery.clone());
        let adventure_gallery = AdventureGallery::new(gallery);
        let adventure_manager = AdventureManager::new(
            state.clone(),
            pool.clone(),
            ConfigHandle::new(config),
            EnginesHandle::detached(),
            adventure_gallery.clone(),
        );
        let paths = RuntimePaths::default();
        let schema_exporter = SchemaExporter::new(
            paths.clone(),
            character_gallery.clone(),
            adventure_gallery.clone(),
            adventure_manager.clone(),
        )
        .with_export_dir(&export_dir);
        let schema_importer = SchemaImporter::new(
            paths,
            character_gallery,
            adventure_gallery,
            adventure_manager.clone(),
        );

        let adventure = adventure_manager
            .create_adventure("Salt Road".into(), "A road".into(), "calm".into())
            .await
            .expect("create adventure");
        adventure_manager
            .upsert_act(&Act::new(adventure.id, 1, "Reach the salt road"))
            .await
            .expect("upsert act");

        let package = schema_exporter
            .export_adventure(adventure.id)
            .await
            .expect("export adventure");
        assert!(
            package.is_file(),
            "package missing at {}",
            package.display()
        );

        let imported_id = schema_importer
            .import_adventure(&package, None)
            .await
            .expect("import adventure");

        let mut conn = pool.acquire().await.expect("acquire");
        let imported = get_adventure(&mut conn, imported_id)
            .await
            .expect("read imported adventure");
        // and: importing into the same library adds the collision suffix
        assert_eq!(imported.title, "Salt Road v2");
        assert_eq!(imported.provenance.author, adventure.provenance.author);

        let acts = get_acts(&mut conn, imported_id).await.expect("acts");
        assert_eq!(acts.len(), 1);
        assert_eq!(acts[0].goal, "Reach the salt road");

        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn duplicate_adventure_copies_the_authored_story_into_a_new_draft() {
        // given: a published adventure with lore, a companion, an act, scene, facts and opening
        let (pool, _db) = setup_db().await;
        let state = SharedState::new();
        let adventure_manager = detached_adventure_manager(&state, &pool);
        let adventure = adventure_manager
            .create_adventure("Salt Road".into(), "A road".into(), "calm".into())
            .await
            .expect("create adventure");

        let mut companion = Character::new(
            Uuid::new_v4(),
            "Mara Venn".into(),
            "female".into(),
            adventure.id,
            "A tide-singer",
            "Raised on the tide.",
            CharacterStatus::Present,
            false,
        );
        companion.traits = vec!["speaks in registers".into()];
        companion.tags = vec!["noir".into()];
        companion.lore = "owes the harbour".into();
        companion.appearance = Some("salt-white hair".into());
        companion.appearance_current_outfit = "oilskin coat".into();
        {
            let mut conn = pool.acquire().await.expect("acquire");
            insert_character(&mut conn, adventure.id, &companion)
                .await
                .expect("insert companion");
        }

        let mut edited = adventure.clone();
        edited.narrator.name = "The Keeper".into();
        edited.narrator.instructions = "Speak in hushed registers.".into();
        edited.lore.text = "Salt-and-ash lore.".into();
        adventure_manager
            .update_adventure(&edited)
            .await
            .expect("save story");

        let mut act = adventure_manager
            .get_authored_acts(adventure.id)
            .await
            .expect("acts")[0]
            .clone();
        act.goal = "Reach the frozen tavern".into();
        adventure_manager.upsert_act(&act).await.expect("save act");

        let mut scene = adventure_manager
            .get_authored_state(adventure.id)
            .await
            .expect("state")
            .expect("state row");
        scene.place = "The harbour".into();
        scene.day = "3".into();
        adventure_manager
            .upsert_authored_state(&scene)
            .await
            .expect("save scene");
        let facts = vec![Fact::new("Mara", "owes the harbour master")];
        adventure_manager
            .upsert_authored_facts(adventure.id, &facts)
            .await
            .expect("save facts");

        let opening = vec![
            Message::new(
                adventure.id,
                None,
                Some(adventure.narrator.id),
                "The tide came in.".to_string(),
                false,
            ),
            Message::new(
                adventure.id,
                Some(companion.id),
                None,
                "Not again.".to_string(),
                false,
            ),
        ];
        adventure_manager
            .save_opening(adventure.id, &opening)
            .await
            .expect("save opening");
        adventure_manager
            .update_status(adventure.id, AdventureStatus::Public)
            .await
            .expect("publish");

        // when: the published adventure is duplicated for editing
        let copy_id = adventure_manager
            .duplicate_adventure(adventure.id)
            .await
            .expect("duplicate");
        let mut conn = pool.acquire().await.expect("acquire");
        let copy = get_adventure(&mut conn, copy_id).await.expect("read copy");

        // then: the copy is a new draft with a unique title and the authored content
        assert_ne!(copy_id, adventure.id);
        assert_eq!(copy.title, "Salt Road v2");
        assert_eq!(copy.status, AdventureStatus::Draft);
        assert_eq!(copy.narrator.name, "The Keeper");
        assert_eq!(copy.narrator.instructions, "Speak in hushed registers.");
        assert_eq!(copy.lore.text, "Salt-and-ash lore.");
        assert_eq!(copy.characters.len(), 2);

        let copied_companion = copy
            .characters
            .iter()
            .find(|character| character.name == "Mara Venn")
            .expect("companion");
        assert_ne!(copied_companion.id, companion.id);
        assert_eq!(copied_companion.backstory, companion.backstory);
        assert_eq!(copied_companion.lore, companion.lore);
        assert_eq!(copied_companion.traits, companion.traits);
        assert_eq!(copied_companion.tags, companion.tags);
        assert_eq!(copied_companion.appearance, companion.appearance);
        assert_eq!(
            copied_companion.appearance_current_outfit,
            companion.appearance_current_outfit
        );

        let copy_acts = get_acts(&mut conn, copy_id).await.expect("copy acts");
        assert_eq!(copy_acts.len(), 1);
        assert_ne!(copy_acts[0].id, act.id);
        assert_eq!(copy_acts[0].goal, "Reach the frozen tavern");
        assert_eq!(copy_acts[0].status, ActStatus::Unstarted);

        assert_eq!(
            get_facts(&mut conn, copy_id).await.expect("copy facts"),
            facts
        );
        let copy_state = get_state(&mut conn, copy_id)
            .await
            .expect("copy state")
            .expect("copy state row");
        assert_eq!(copy_state.place, "The harbour");
        assert_eq!(copy_state.day, "3");

        let copy_messages = adventure_manager
            .get_authored_messages(copy_id, 10)
            .await
            .expect("copy messages");
        assert_eq!(copy_messages.len(), 2);
        assert_eq!(copy_messages[0].text, "The tide came in.");
        assert_eq!(copy_messages[0].narrator_id, Some(copy.narrator.id));
        assert_eq!(copy_messages[1].character_id, Some(copied_companion.id));

        // and: names are searched without case, and a missing one is reported as absent
        assert!(
            adventure_manager
                .get_adventure_by_name("sAlT rOaD")
                .await
                .expect("look up adventure")
                .is_some()
        );
        assert!(
            adventure_manager
                .get_adventure_by_name("No Such Road")
                .await
                .expect("look up missing adventure")
                .is_none()
        );
    }
}

mod import {
    use super::*;
    use crate::backend::application::document::helper::{
        adventure_manager as imported_adventure_manager, document, scratch,
    };
    use living_voices::backend::application::document::adventure_document::{
        DocumentAct, DocumentMessage, DocumentSpeaker,
    };
    use living_voices::backend::persistence::message_persistence::fetch_since;

    #[tokio::test]
    async fn persist_imported_adventure_writes_the_document_under_the_given_title() {
        // given an imported document with two acts and two opening lines
        let (pool, _db) = setup_db().await;
        let gallery = scratch("persist_imported");
        let manager = imported_adventure_manager(&pool, &gallery);
        let mut document = document("salt_ash/characters/mara_venn/mara_venn.safetensors");
        document.adventure.acts.push(DocumentAct {
            ordinal: 1,
            goal: "Escape the harbour".to_string(),
            trigger: None,
        });
        document.adventure.initial_messages = vec![
            DocumentMessage {
                speaker: DocumentSpeaker::Narrator,
                text: "The tide turns.".to_string(),
                ooc: false,
            },
            DocumentMessage {
                speaker: DocumentSpeaker::Character {
                    key: "mara_venn".to_string(),
                },
                text: "Sit still.".to_string(),
                ooc: false,
            },
        ];
        let title = "Salt & Ash (second printing)";

        // when it is persisted
        let id = manager
            .persist_imported_adventure(&document, title)
            .await
            .expect("persist imported adventure");

        // then the adventure carries the given title and the packaged identity
        let mut conn = pool.acquire().await.expect("acquire");
        let stored = get_adventure(&mut conn, id).await.expect("read adventure");
        assert_eq!(stored.title, title);
        assert_eq!(stored.headline, "A drowned city");
        assert_eq!(stored.tone, "tense");
        assert_eq!(stored.provenance.author, "Ada");
        assert_eq!(stored.provenance.license.as_deref(), Some("CC-BY-4.0"));
        assert_eq!(stored.narrator.name, "The Keeper");
        assert_eq!(stored.narrator.instructions, "Speak in hushed registers.");
        assert_eq!(stored.lore.text, "Salt-and-ash lore.");
        assert_eq!(stored.tags, vec!["noir".to_string()]);

        // and the cast was re-created with its authored layers
        let mara = stored
            .characters
            .iter()
            .find(|character| character.name == "Mara Venn")
            .expect("mara");
        assert_eq!(
            mara.appearance.as_deref(),
            Some("sharp jaw, salt-white hair")
        );
        assert_eq!(mara.appearance_current_outfit, "oilskin coat");
        assert_eq!(mara.traits, vec!["speaks in tidal registers".to_string()]);
        assert_eq!(mara.loras.len(), 1);

        // and only the first act opens active
        let acts = get_acts(&mut conn, id).await.expect("read acts");
        assert_eq!(acts.len(), 2);
        let opening = acts.iter().find(|act| act.ordinal == 0).expect("ordinal 0");
        let next = acts.iter().find(|act| act.ordinal == 1).expect("ordinal 1");
        assert_eq!(opening.status, ActStatus::Active);
        assert_eq!(next.status, ActStatus::Unstarted);

        // and the state and facts came across
        let state = get_state(&mut conn, id)
            .await
            .expect("read state")
            .expect("a state row");
        assert_eq!(state.place, "The harbour");
        assert_eq!(state.character_conditions.len(), 1);
        let facts = get_facts(&mut conn, id).await.expect("read facts");
        assert_eq!(facts.len(), 1);

        // and each opening line points at the new narrator or the new cast row
        let messages = fetch_since(&mut conn, id, 0).await.expect("read messages");
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[0].narrator_id, Some(stored.narrator.id));
        assert!(messages[0].character_id.is_none());
        assert_eq!(messages[1].character_id, Some(mara.id));
        assert!(messages[1].narrator_id.is_none());
    }
}
mod sessions {
    use super::*;
    use living_voices::backend::persistence::session_persistence::{
        get_session_state, insert_session_messages, upsert_session_state,
    };
    use sqlx::sqlite::SqlitePool;

    async fn started_session(pool: &SqlitePool, state: &SharedState) -> (AdventureManager, Uuid) {
        let manager = start_adventure_with_default_cast(pool, state).await;
        let session_id = state
            .read()
            .expect("state lock")
            .current_session_id
            .expect("a started adventure has a session");
        (manager, session_id)
    }

    #[tokio::test]
    async fn reset_adventure_session_wipes_the_live_rows_and_copies_the_authored_ones_again() {
        // given a started adventure whose session diverged from the authored rows
        let (pool, _db) = setup_db().await;
        let state = SharedState::new();
        let (manager, session_id) = started_session(&pool, &state).await;
        let adventure = manager.current_adventure().expect("a loaded adventure");
        {
            let mut conn = pool.acquire().await.expect("acquire");
            let line = Message::new(adventure.id, None, None, "a live line", false);
            insert_session_messages(&mut conn, session_id, &[line])
                .await
                .expect("insert live line");
            let mut edited = manager.current_snapshot().current_state.expect("a state");
            edited.day = "the long night".to_string();
            upsert_session_state(&mut conn, session_id, &edited)
                .await
                .expect("edit session state");
        }

        // when the session is reset
        manager
            .reset_adventure_session(adventure.id, session_id)
            .await
            .expect("reset session");

        // then the live line is gone
        let mut conn = pool.acquire().await.expect("acquire");
        let live: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM session_message WHERE session_id = ?1")
                .bind(session_id.to_string())
                .fetch_one(&mut *conn)
                .await
                .expect("count session messages");
        assert_eq!(live, 0);

        // and the state is the authored one again
        let state = get_session_state(&mut conn, session_id)
            .await
            .expect("get session state")
            .expect("a state row");
        assert_eq!(state.day, "unknown");
    }

    #[tokio::test]
    async fn delete_adventure_session_removes_the_session_and_its_rows() {
        // given a started adventure with one session
        let (pool, _db) = setup_db().await;
        let state = SharedState::new();
        let (manager, session_id) = started_session(&pool, &state).await;
        let adventure = manager.current_adventure().expect("a loaded adventure");

        // when the session is deleted
        manager
            .delete_adventure_session(adventure.id, session_id)
            .await
            .expect("delete session");

        // then the adventure no longer lists it
        let sessions = manager
            .get_all_existing_sessions(adventure.id)
            .await
            .expect("list sessions");
        assert!(!sessions.contains(&session_id));

        // and its rows are gone while the authored rows survive
        let mut conn = pool.acquire().await.expect("acquire");
        let session_acts: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM session_act WHERE session_id = ?1")
                .bind(session_id.to_string())
                .fetch_one(&mut *conn)
                .await
                .expect("count session acts");
        assert_eq!(session_acts, 0);
        let authored_acts: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM act WHERE adventure_id = ?1")
                .bind(adventure.id.to_string())
                .fetch_one(&mut *conn)
                .await
                .expect("count authored acts");
        assert_eq!(authored_acts, 2);
    }
}

mod delete_adventure {
    use super::*;

    #[tokio::test]
    async fn deleting_an_adventure_removes_it_and_all_its_rows() {
        // given a started adventure with cast, acts, session and state
        let (pool, _db) = setup_db().await;
        let state = SharedState::new();
        let manager = start_adventure_with_default_cast(&pool, &state).await;
        let adventure = manager.current_adventure().expect("loaded adventure");

        // when it is deleted
        manager
            .delete_adventure(adventure.id)
            .await
            .expect("delete adventure");

        // then it is gone from the hub and the loaded state
        assert!(
            manager
                .get_adventures_summaries()
                .await
                .expect("summaries")
                .is_empty()
        );
        assert!(manager.current_adventure().is_none());

        // and every child table was emptied with it
        let mut conn = pool.acquire().await.expect("acquire");
        for (table, sql) in [
            ("adventure", "SELECT COUNT(*) FROM adventure"),
            ("character", "SELECT COUNT(*) FROM character"),
            ("act", "SELECT COUNT(*) FROM act"),
            ("state", "SELECT COUNT(*) FROM state"),
            ("fact", "SELECT COUNT(*) FROM fact"),
            ("message", "SELECT COUNT(*) FROM message"),
            ("narrator", "SELECT COUNT(*) FROM narrator"),
            ("lore", "SELECT COUNT(*) FROM lore"),
            ("session", "SELECT COUNT(*) FROM session"),
            ("session_act", "SELECT COUNT(*) FROM session_act"),
            (
                "session_character",
                "SELECT COUNT(*) FROM session_character",
            ),
            ("session_state", "SELECT COUNT(*) FROM session_state"),
            ("session_fact", "SELECT COUNT(*) FROM session_fact"),
            ("session_message", "SELECT COUNT(*) FROM session_message"),
        ] {
            let count: i64 = sqlx::query_scalar(sql)
                .fetch_one(&mut *conn)
                .await
                .expect("count rows");
            assert_eq!(count, 0, "{table}");
        }
    }
}
