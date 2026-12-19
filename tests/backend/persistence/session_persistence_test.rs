use sqlx::Row;
use sqlx::sqlite::SqlitePool;
use uuid::Uuid;

use crate::backend::application::helper::setup_db;
use crate::backend::persistence::helper::seed_adventure;
use living_voices::backend::domain::character::{Character, CharacterStatus};
use living_voices::backend::domain::memory::{Act, ActStatus, Fact, State};
use living_voices::backend::domain::message::Message;
use living_voices::backend::persistence::act_persistence::upsert_act;
use living_voices::backend::persistence::characters_persistence::insert_character;
use living_voices::backend::persistence::fact_persistence::upsert_facts;
use living_voices::backend::persistence::message_persistence::insert_messages;
use living_voices::backend::persistence::narrator_persistence::insert_default_narrator;
use living_voices::backend::persistence::session_persistence::{
    activate_first_session_act, activate_next_session_act, close_session_act,
    count_session_messages_per_act, count_session_since_last_narration, create_session,
    delete_session_messages, fetch_session_last_n, fetch_session_since, get_active_session_act,
    get_all_sessions, get_session_active_candidates, get_session_acts,
    get_session_character_appearance, get_session_facts, get_session_state,
    insert_session_messages, prune_session, seed_session,
    update_active_session_act_last_closure_score, update_session_act_running_digest,
    update_session_character_body, update_session_character_pose, upsert_session_facts,
    upsert_session_state,
};
use living_voices::backend::persistence::state_persistence::upsert_state;

mod lifecycle {
    use super::fixtures::*;
    use super::*;

    #[tokio::test]
    async fn create_session_names_each_session_for_its_adventure() {
        // given an adventure with no sessions yet
        let (pool, _db) = setup_db().await;
        let adventure = seed_adventure(&pool).await;
        let mut conn = pool.acquire().await.expect("acquire");

        // when two sessions are created for it
        let first = create_session(&mut conn, adventure.id)
            .await
            .expect("first session");
        let second = create_session(&mut conn, adventure.id)
            .await
            .expect("second session");

        // then both rows exist under the same adventure, numbered in creation order
        assert_ne!(first, second);
        let names: Vec<String> = sqlx::query_scalar(
            "SELECT session_name FROM session WHERE adventure_id = ?1 ORDER BY session_name",
        )
        .bind(adventure.id.to_string())
        .fetch_all(&mut *conn)
        .await
        .expect("read names");
        assert_eq!(names, vec!["Session 1", "Session 2"]);
    }

    #[tokio::test]
    async fn seed_session_copies_the_authored_rows_into_the_session_tables() {
        // given an authored adventure with a cast member, two acts, a state, a fact and a line
        let (pool, _db) = setup_db().await;

        // when a session is seeded from it
        let seeded = seeded_session(&pool).await;

        // then every authored row landed in its session_* table
        assert_eq!(count(&pool, "session_act", seeded.session_id).await, 2);
        assert_eq!(
            count(&pool, "session_character", seeded.session_id).await,
            1
        );
        assert_eq!(count(&pool, "session_state", seeded.session_id).await, 1);
        assert_eq!(count(&pool, "session_fact", seeded.session_id).await, 1);
        assert_eq!(count(&pool, "session_message", seeded.session_id).await, 1);
    }

    #[tokio::test]
    async fn prune_session_wipes_every_session_row_and_keeps_the_authored_ones() {
        // given a seeded session
        let (pool, _db) = setup_db().await;
        let seeded = seeded_session(&pool).await;
        let mut conn = pool.acquire().await.expect("acquire");

        // when the session is pruned
        prune_session(&mut conn, seeded.session_id)
            .await
            .expect("prune session");

        // then every session_* table is empty for it
        for table in [
            "session_act",
            "session_character",
            "session_state",
            "session_fact",
            "session_message",
        ] {
            assert_eq!(count(&pool, table, seeded.session_id).await, 0, "{table}");
        }

        // and the authored rows are untouched
        let authored: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM message WHERE adventure_id = ?1")
                .bind(seeded.adventure_id.to_string())
                .fetch_one(&mut *conn)
                .await
                .expect("count authored messages");
        assert_eq!(authored, 1);
    }
}

mod character {
    use super::fixtures::*;
    use super::*;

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
    async fn get_session_character_appearance_is_empty_for_a_session_without_characters() {
        // given a session that was created but never seeded
        let (pool, _db) = setup_db().await;
        let (_adventure_id, session_id) = session_with_adventure(&pool).await;
        let mut conn = pool.acquire().await.expect("acquire");

        // when the appearance map is read
        let appearance = get_session_character_appearance(&mut conn, session_id)
            .await
            .expect("get session appearance");

        // then no character has an entry
        assert!(appearance.is_empty());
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

    #[tokio::test]
    async fn clearing_the_session_pose_persists_none() {
        // given a seeded session whose character is posing
        let (pool, _db) = setup_db().await;
        let seeded = seeded_session(&pool).await;
        let mut conn = pool.acquire().await.expect("acquire");
        update_session_character_pose(
            &mut conn,
            seeded.session_id,
            seeded.character_id,
            Some("kneeling"),
        )
        .await
        .expect("set pose");

        // when the pose is cleared
        update_session_character_pose(&mut conn, seeded.session_id, seeded.character_id, None)
            .await
            .expect("clear pose");

        // then the row holds no pose
        let appearance = get_session_character_appearance(&mut conn, seeded.session_id)
            .await
            .expect("get session appearance");
        assert_eq!(
            appearance
                .get(&seeded.character_id)
                .expect("session character")
                .pose,
            None
        );
    }
}

mod messages {
    use super::fixtures::*;
    use super::*;

    #[tokio::test]
    async fn insert_session_messages_assigns_the_next_seq_and_returns_the_stored_rows() {
        // given an empty session and two lines
        let (pool, _db) = setup_db().await;
        let (adventure_id, session_id) = session_with_adventure(&pool).await;
        let mut conn = pool.acquire().await.expect("acquire");
        let lines = vec![
            Message::new(adventure_id, None, None, "first", false),
            Message::new(adventure_id, None, None, "second", true),
        ];

        // when they are inserted
        let stored = insert_session_messages(&mut conn, session_id, &lines)
            .await
            .expect("insert messages");

        // then each came back with its assigned seq
        assert_eq!(
            stored.iter().map(|message| message.seq).collect::<Vec<_>>(),
            vec![Some(1), Some(2)]
        );
        assert!(stored[1].ooc);

        // and the next insert continues from that counter
        let next = insert_session_messages(&mut conn, session_id, &lines[..1])
            .await
            .expect("insert one more");
        assert_eq!(next[0].seq, Some(3));
    }

    #[tokio::test]
    async fn fetch_session_since_returns_only_the_messages_after_the_cursor() {
        // given a session with three lines at seq 1, 2 and 3
        let (pool, _db) = setup_db().await;
        let (adventure_id, session_id) = session_with_adventure(&pool).await;
        let mut conn = pool.acquire().await.expect("acquire");
        let lines = vec![
            Message::new(adventure_id, None, None, "one", false),
            Message::new(adventure_id, None, None, "two", false),
            Message::new(adventure_id, None, None, "three", false),
        ];
        insert_session_messages(&mut conn, session_id, &lines)
            .await
            .expect("insert messages");

        // when everything after the first line is fetched
        let since = fetch_session_since(&mut conn, session_id, 1)
            .await
            .expect("fetch since");

        // then the cursor's own line is excluded and the rest keep their order
        assert_eq!(
            since.iter().map(|message| message.seq).collect::<Vec<_>>(),
            vec![Some(2), Some(3)]
        );
        assert_eq!(since[0].text, "two");
    }

    #[tokio::test]
    async fn fetch_session_last_n_returns_the_tail_in_ascending_order() {
        // given a session with three lines
        let (pool, _db) = setup_db().await;
        let (adventure_id, session_id) = session_with_adventure(&pool).await;
        let mut conn = pool.acquire().await.expect("acquire");
        let lines = vec![
            Message::new(adventure_id, None, None, "one", false),
            Message::new(adventure_id, None, None, "two", false),
            Message::new(adventure_id, None, None, "three", false),
        ];
        insert_session_messages(&mut conn, session_id, &lines)
            .await
            .expect("insert messages");

        // when the last two are requested
        let tail = fetch_session_last_n(&mut conn, session_id, 2)
            .await
            .expect("fetch last n");

        // then the newest two come back oldest-first
        assert_eq!(
            tail.iter()
                .map(|message| message.text.as_str())
                .collect::<Vec<_>>(),
            vec!["two", "three"]
        );
    }

    #[tokio::test]
    async fn delete_session_messages_removes_the_rows_and_reports_the_count() {
        // given a session with two lines
        let (pool, _db) = setup_db().await;
        let (adventure_id, session_id) = session_with_adventure(&pool).await;
        let mut conn = pool.acquire().await.expect("acquire");
        let lines = vec![
            Message::new(adventure_id, None, None, "one", false),
            Message::new(adventure_id, None, None, "two", false),
        ];
        insert_session_messages(&mut conn, session_id, &lines)
            .await
            .expect("insert messages");

        // when they are deleted
        let removed = delete_session_messages(&mut conn, session_id)
            .await
            .expect("delete messages");

        // then both are gone and the session's message table is empty
        assert_eq!(removed, 2);
        assert_eq!(count(&pool, "session_message", session_id).await, 0);
    }

    #[tokio::test]
    async fn count_session_since_last_narration_is_none_without_a_narration() {
        // given a session whose only line came from a character
        let (pool, _db) = setup_db().await;
        let seeded = seeded_session(&pool).await;
        let mut conn = pool.acquire().await.expect("acquire");

        // when the count since the last narration is asked for
        let since = count_session_since_last_narration(&mut conn, seeded.session_id)
            .await
            .expect("count since narration");

        // then there is no narration to measure from
        assert_eq!(since, None);
    }

    #[tokio::test]
    async fn count_session_since_last_narration_counts_the_lines_after_it() {
        // given a seeded session, a narration and two more lines after it
        let (pool, _db) = setup_db().await;
        let seeded = seeded_session(&pool).await;
        let mut conn = pool.acquire().await.expect("acquire");
        let lines = vec![
            Message::new(
                seeded.adventure_id,
                None,
                Some(seeded.narrator_id),
                "the tide turns",
                false,
            ),
            Message::new(
                seeded.adventure_id,
                Some(seeded.character_id),
                None,
                "did you hear that?",
                false,
            ),
            Message::new(seeded.adventure_id, None, None, "I did.", false),
        ];
        insert_session_messages(&mut conn, seeded.session_id, &lines)
            .await
            .expect("insert messages");

        // when the count since the last narration is asked for
        let since = count_session_since_last_narration(&mut conn, seeded.session_id)
            .await
            .expect("count since narration");

        // then only the two lines after it are counted
        assert_eq!(since, Some(2));
    }

    #[tokio::test]
    async fn count_session_messages_per_act_counts_from_zero_without_an_active_act() {
        // given a session with three lines and no act at all
        let (pool, _db) = setup_db().await;
        let (adventure_id, session_id) = session_with_adventure(&pool).await;
        let mut conn = pool.acquire().await.expect("acquire");
        let lines = (0..3)
            .map(|i| Message::new(adventure_id, None, None, format!("line {i}"), false))
            .collect::<Vec<_>>();
        insert_session_messages(&mut conn, session_id, &lines)
            .await
            .expect("insert messages");

        // when the act count is read
        let in_act = count_session_messages_per_act(&mut conn, session_id)
            .await
            .expect("count per act");

        // then every line counts, because the floor falls back to seq 0
        assert_eq!(in_act, 3);
    }

    #[tokio::test]
    async fn count_session_messages_per_act_starts_at_the_active_acts_from_seq() {
        // given a session whose second act opened at seq 3 and four lines in total
        let (pool, _db) = setup_db().await;
        let seeded = seeded_session(&pool).await;
        let mut conn = pool.acquire().await.expect("acquire");
        let first_act = activate_first_session_act(&mut conn, seeded.session_id)
            .await
            .expect("activate first act");
        close_session_act(
            &mut conn,
            seeded.session_id,
            first_act.id,
            "Act 1 — the harbour.",
            "a digest",
            "resolved",
            2,
        )
        .await
        .expect("close first act");
        activate_next_session_act(&mut conn, seeded.session_id, 3)
            .await
            .expect("activate next act")
            .expect("a second act");
        let lines = (0..3)
            .map(|i| Message::new(seeded.adventure_id, None, None, format!("line {i}"), false))
            .collect::<Vec<_>>();
        insert_session_messages(&mut conn, seeded.session_id, &lines)
            .await
            .expect("insert messages");

        // when the act count is read
        let in_act = count_session_messages_per_act(&mut conn, seeded.session_id)
            .await
            .expect("count per act");

        // then only the two lines at seq 3 and 4 sit inside the active act
        assert_eq!(in_act, 2);
    }
}

mod acts {
    use super::fixtures::*;
    use super::*;

    #[tokio::test]
    async fn get_session_acts_returns_every_act_by_ordinal() {
        // given a seeded session with two acts
        let (pool, _db) = setup_db().await;
        let seeded = seeded_session(&pool).await;
        let mut conn = pool.acquire().await.expect("acquire");

        // when the acts are read
        let acts = get_session_acts(&mut conn, seeded.session_id)
            .await
            .expect("get session acts");

        // then both come back in ordinal order
        assert_eq!(
            acts.iter().map(|act| act.ordinal).collect::<Vec<_>>(),
            vec![0, 1]
        );
        assert_eq!(acts[0].goal, "goal 0");
        assert_eq!(acts[0].status, ActStatus::Unstarted);
    }

    #[tokio::test]
    async fn get_all_sessions_lists_the_adventures_sessions() {
        // given an adventure with two sessions
        let (pool, _db) = setup_db().await;
        let adventure = seed_adventure(&pool).await;
        let mut conn = pool.acquire().await.expect("acquire");
        let first = create_session(&mut conn, adventure.id)
            .await
            .expect("first session");
        let second = create_session(&mut conn, adventure.id)
            .await
            .expect("second session");

        // when the adventure's sessions are listed
        let sessions = get_all_sessions(&mut conn, adventure.id)
            .await
            .expect("get all sessions");

        // then both ids are there
        assert_eq!(sessions.len(), 2);
        assert!(sessions.contains(&first));
        assert!(sessions.contains(&second));
    }

    #[tokio::test]
    async fn get_active_session_act_is_none_without_an_active_act() {
        // given a seeded session whose acts are all unstarted
        let (pool, _db) = setup_db().await;
        let seeded = seeded_session(&pool).await;
        let mut conn = pool.acquire().await.expect("acquire");

        // when the active act is read
        let active = get_active_session_act(&mut conn, seeded.session_id)
            .await
            .expect("get active act");

        // then there is none
        assert!(active.is_none());
    }

    #[tokio::test]
    async fn activate_first_session_act_promotes_ordinal_zero() {
        // given a seeded session whose acts are all unstarted
        let (pool, _db) = setup_db().await;
        let seeded = seeded_session(&pool).await;
        let mut conn = pool.acquire().await.expect("acquire");

        // when the first act is activated
        let act = activate_first_session_act(&mut conn, seeded.session_id)
            .await
            .expect("activate first act");

        // then it is ordinal zero, active, and the one the session reports
        assert_eq!(act.ordinal, 0);
        assert_eq!(act.status, ActStatus::Active);
        let active = get_active_session_act(&mut conn, seeded.session_id)
            .await
            .expect("get active act")
            .expect("an active act");
        assert_eq!(active.id, act.id);
    }

    #[tokio::test]
    async fn close_session_act_writes_the_summary_the_status_and_the_span() {
        // given an active first act
        let (pool, _db) = setup_db().await;
        let seeded = seeded_session(&pool).await;
        let mut conn = pool.acquire().await.expect("acquire");
        let act = activate_first_session_act(&mut conn, seeded.session_id)
            .await
            .expect("activate first act");

        // when it is closed
        close_session_act(
            &mut conn,
            seeded.session_id,
            act.id,
            "Act 1 — the harbour.",
            "the long digest of it",
            "resolved",
            7,
        )
        .await
        .expect("close act");

        // then the summary, the status and the span are stored on that row
        let acts = get_session_acts(&mut conn, seeded.session_id)
            .await
            .expect("get session acts");
        let closed = acts
            .iter()
            .find(|stored| stored.id == act.id)
            .expect("closed act");
        assert_eq!(closed.index_line.as_deref(), Some("Act 1 — the harbour."));
        assert_eq!(closed.digest.as_deref(), Some("the long digest of it"));
        assert_eq!(closed.status, ActStatus::Resolved);
        assert_eq!(closed.to_seq, 7);
    }

    #[tokio::test]
    async fn activate_next_session_act_promotes_the_act_after_the_closed_one() {
        // given a session whose first act was closed
        let (pool, _db) = setup_db().await;
        let seeded = seeded_session(&pool).await;
        let mut conn = pool.acquire().await.expect("acquire");
        let first_act = activate_first_session_act(&mut conn, seeded.session_id)
            .await
            .expect("activate first act");
        close_session_act(
            &mut conn,
            seeded.session_id,
            first_act.id,
            "Act 1 — the harbour.",
            "a digest",
            "resolved",
            2,
        )
        .await
        .expect("close first act");

        // when the next act is activated at the boundary seq
        let next = activate_next_session_act(&mut conn, seeded.session_id, 3)
            .await
            .expect("activate next act")
            .expect("a second act");

        // then ordinal one opens on that boundary
        assert_eq!(next.ordinal, 1);
        assert_eq!(next.status, ActStatus::Active);
        assert_eq!(next.from_seq, 3);
        assert_eq!(next.to_seq, 3);
    }

    #[tokio::test]
    async fn activate_next_session_act_is_none_when_no_act_is_closed() {
        // given a seeded session with no closed act behind it
        let (pool, _db) = setup_db().await;
        let seeded = seeded_session(&pool).await;
        let mut conn = pool.acquire().await.expect("acquire");

        // when the next act is requested
        let next = activate_next_session_act(&mut conn, seeded.session_id, 1)
            .await
            .expect("activate next act");

        // then there is no act to promote
        assert!(next.is_none());
    }

    #[tokio::test]
    async fn update_session_act_running_digest_writes_the_watermark() {
        // given an active first act
        let (pool, _db) = setup_db().await;
        let seeded = seeded_session(&pool).await;
        let mut conn = pool.acquire().await.expect("acquire");
        let act = activate_first_session_act(&mut conn, seeded.session_id)
            .await
            .expect("activate first act");

        // when a running digest is written with its watermark
        update_session_act_running_digest(&mut conn, seeded.session_id, act.id, "so far", 4)
            .await
            .expect("update running digest");

        // then both columns are stored
        let acts = get_session_acts(&mut conn, seeded.session_id)
            .await
            .expect("get session acts");
        let updated = acts.iter().find(|stored| stored.id == act.id).expect("act");
        assert_eq!(updated.running_digest.as_deref(), Some("so far"));
        assert_eq!(updated.digested_up_to_seq, 4);
    }

    #[tokio::test]
    async fn update_active_session_act_last_closure_score_scores_the_active_act() {
        // given an active first act
        let (pool, _db) = setup_db().await;
        let seeded = seeded_session(&pool).await;
        let mut conn = pool.acquire().await.expect("acquire");
        let act = activate_first_session_act(&mut conn, seeded.session_id)
            .await
            .expect("activate first act");

        // when the closure score is updated
        let scored = update_active_session_act_last_closure_score(&mut conn, seeded.session_id, 4)
            .await
            .expect("update closure score")
            .expect("the active act");

        // then the active act carries the new score
        assert_eq!(scored.id, act.id);
        assert_eq!(scored.last_closure_score, 4);
    }

    #[tokio::test]
    async fn update_active_session_act_last_closure_score_is_none_without_an_active_act() {
        // given a seeded session whose acts are all unstarted
        let (pool, _db) = setup_db().await;
        let seeded = seeded_session(&pool).await;
        let mut conn = pool.acquire().await.expect("acquire");

        // when the closure score is updated
        let scored = update_active_session_act_last_closure_score(&mut conn, seeded.session_id, 4)
            .await
            .expect("update closure score");

        // then there is no active act to write to
        assert!(scored.is_none());
    }
}

mod state_and_facts {
    use super::fixtures::*;
    use super::*;

    #[tokio::test]
    async fn get_session_state_is_none_before_the_session_is_seeded() {
        // given a session that was created but never seeded
        let (pool, _db) = setup_db().await;
        let (_adventure_id, session_id) = session_with_adventure(&pool).await;
        let mut conn = pool.acquire().await.expect("acquire");

        // when the session's state is read
        let state = get_session_state(&mut conn, session_id)
            .await
            .expect("get session state");

        // then there is no row yet
        assert!(state.is_none());
    }

    #[tokio::test]
    async fn get_session_state_returns_the_copied_state() {
        // given a seeded session
        let (pool, _db) = setup_db().await;
        let seeded = seeded_session(&pool).await;
        let mut conn = pool.acquire().await.expect("acquire");

        // when the session's state is read
        let state = get_session_state(&mut conn, seeded.session_id)
            .await
            .expect("get session state")
            .expect("a state row");

        // then it carries what the authored state held
        assert_eq!(state.day, "3");
        assert_eq!(state.place, "The harbour");
        assert_eq!(state.characters_present, vec!["Mara Venn".to_string()]);
        assert_eq!(state.open_threads, vec!["the ledger".to_string()]);
    }

    #[tokio::test]
    async fn get_session_active_candidates_reads_the_present_list() {
        // given a seeded session
        let (pool, _db) = setup_db().await;
        let seeded = seeded_session(&pool).await;
        let mut conn = pool.acquire().await.expect("acquire");

        // when the active candidates are read
        let candidates = get_session_active_candidates(&mut conn, seeded.session_id)
            .await
            .expect("get active candidates");

        // then the present cast comes back
        assert_eq!(candidates, vec!["Mara Venn".to_string()]);
    }

    #[tokio::test]
    async fn upsert_session_state_inserts_then_updates_a_single_row() {
        // given an empty session
        let (pool, _db) = setup_db().await;
        let (adventure_id, session_id) = session_with_adventure(&pool).await;
        let mut conn = pool.acquire().await.expect("acquire");
        let mut state = State::new(Uuid::new_v4(), adventure_id);
        state.day = "Day 1".into();

        // when the same state is written twice with a changed field
        upsert_session_state(&mut conn, session_id, &state)
            .await
            .expect("insert session state");
        state.day = "Day 2".into();
        upsert_session_state(&mut conn, session_id, &state)
            .await
            .expect("update session state");

        // then the row was updated in place
        let loaded = get_session_state(&mut conn, session_id)
            .await
            .expect("get session state")
            .expect("a state row");
        assert_eq!(loaded.day, "Day 2");
        assert_eq!(count(&pool, "session_state", session_id).await, 1);
    }

    #[tokio::test]
    async fn get_session_facts_is_empty_without_a_row() {
        // given a session that was created but never seeded
        let (pool, _db) = setup_db().await;
        let (_adventure_id, session_id) = session_with_adventure(&pool).await;
        let mut conn = pool.acquire().await.expect("acquire");

        // when the session's facts are read
        let facts = get_session_facts(&mut conn, session_id)
            .await
            .expect("get session facts");

        // then there are none
        assert!(facts.is_empty());
    }

    #[tokio::test]
    async fn get_session_facts_returns_the_copied_facts() {
        // given a seeded session
        let (pool, _db) = setup_db().await;
        let seeded = seeded_session(&pool).await;
        let mut conn = pool.acquire().await.expect("acquire");

        // when the session's facts are read
        let facts = get_session_facts(&mut conn, seeded.session_id)
            .await
            .expect("get session facts");

        // then the authored fact is there
        assert_eq!(facts.len(), 1);
        assert_eq!(facts[0].subject, "Mara");
        assert_eq!(facts[0].fact, "owes the harbour master");
    }

    #[tokio::test]
    async fn upsert_session_facts_stores_the_snapshot() {
        // given an empty session
        let (pool, _db) = setup_db().await;
        let (adventure_id, session_id) = session_with_adventure(&pool).await;
        let mut conn = pool.acquire().await.expect("acquire");

        // when a fact snapshot is written
        upsert_session_facts(
            &mut conn,
            session_id,
            adventure_id,
            &[Fact::new("Kael", "lost the key")],
        )
        .await
        .expect("upsert session facts");

        // then it reads back
        let facts = get_session_facts(&mut conn, session_id)
            .await
            .expect("get session facts");
        assert_eq!(facts.len(), 1);
        assert_eq!(facts[0].subject, "Kael");
        assert_eq!(facts[0].fact, "lost the key");
    }
}

mod fixtures {
    use super::*;

    pub(super) struct Seeded {
        pub adventure_id: Uuid,
        pub session_id: Uuid,
        pub character_id: Uuid,
        pub narrator_id: Uuid,
    }

    pub(super) async fn session_with_adventure(pool: &SqlitePool) -> (Uuid, Uuid) {
        let adventure = seed_adventure(pool).await;
        let mut conn = pool.acquire().await.expect("acquire");
        let session_id = create_session(&mut conn, adventure.id)
            .await
            .expect("create session");
        (adventure.id, session_id)
    }

    pub(super) async fn seeded_session(pool: &SqlitePool) -> Seeded {
        let adventure = seed_adventure(pool).await;
        let character_id = Uuid::new_v4();
        let narrator_id = Uuid::new_v4();
        let mut conn = pool.acquire().await.expect("acquire");

        let character = Character::new(
            character_id,
            "Mara Venn".to_string(),
            "female".to_string(),
            adventure.id,
            "A tide-singer",
            "",
            CharacterStatus::Present,
            false,
        );
        insert_character(&mut conn, adventure.id, &character)
            .await
            .expect("insert character");
        insert_default_narrator(&mut conn, narrator_id, adventure.id)
            .await
            .expect("insert narrator");

        for ordinal in 0..2 {
            let act = Act::new(adventure.id, ordinal, format!("goal {ordinal}"));
            upsert_act(&mut conn, &act).await.expect("insert act");
        }

        let mut state = State::new(Uuid::new_v4(), adventure.id);
        state.day = "3".into();
        state.place = "The harbour".into();
        state.characters_present = vec!["Mara Venn".into()];
        state.open_threads = vec!["the ledger".into()];
        upsert_state(&mut conn, &state).await.expect("insert state");

        upsert_facts(
            &mut conn,
            adventure.id,
            &[Fact::new("Mara", "owes the harbour master")],
        )
        .await
        .expect("insert facts");

        let line = Message::new(
            adventure.id,
            Some(character_id),
            None,
            "The door creaks.",
            false,
        );
        insert_messages(&mut conn, std::slice::from_ref(&line))
            .await
            .expect("insert authored message");

        let session_id = create_session(&mut conn, adventure.id)
            .await
            .expect("create session");
        seed_session(&mut conn, session_id, adventure.id)
            .await
            .expect("seed session");

        Seeded {
            adventure_id: adventure.id,
            session_id,
            character_id,
            narrator_id,
        }
    }

    pub(super) async fn count(pool: &SqlitePool, table: &str, session_id: Uuid) -> i64 {
        let sql = match table {
            "session_act" => "SELECT COUNT(*) FROM session_act WHERE session_id = ?1",
            "session_character" => "SELECT COUNT(*) FROM session_character WHERE session_id = ?1",
            "session_state" => "SELECT COUNT(*) FROM session_state WHERE session_id = ?1",
            "session_fact" => "SELECT COUNT(*) FROM session_fact WHERE session_id = ?1",
            "session_message" => "SELECT COUNT(*) FROM session_message WHERE session_id = ?1",
            other => panic!("unknown session table: {other}"),
        };
        sqlx::query_scalar(sql)
            .bind(session_id.to_string())
            .fetch_one(pool)
            .await
            .expect("count rows")
    }
}
