use sqlx::sqlite::SqliteRow;
use sqlx::{Error, FromRow, Row, SqliteConnection};
use std::collections::HashMap;
use uuid::Uuid;

use crate::backend::domain::memory::{Act, ActStatus, Fact, State};
use crate::backend::domain::message::Message;
use crate::backend::persistence::db::{
    from_str_to_timestamp, from_str_to_uuid, from_timestamp_to_str, parse_json_array,
};
use crate::backend::persistence::error::PersistenceError;

// ---------------------------------------------------------------------------
// Session lifecycle
// ---------------------------------------------------------------------------

/// Creates a session for the adventure and copies every original row into the
/// session_* tables. Returns the new session id.
pub async fn create_session(
    conn: &mut SqliteConnection,
    adventure_id: Uuid,
) -> Result<Uuid, PersistenceError> {
    let session_id = Uuid::new_v4();
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM session WHERE adventure_id = ?1")
        .bind(adventure_id.to_string())
        .fetch_one(&mut *conn)
        .await?;
    let session_name = format!("Session {}", count + 1);

    sqlx::query("INSERT INTO session (id, adventure_id, session_name) VALUES (?1, ?2, ?3)")
        .bind(session_id.to_string())
        .bind(adventure_id.to_string())
        .bind(session_name)
        .execute(&mut *conn)
        .await?;

    Ok(session_id)
}

/// Wipes the session's mutable rows and copies the originals again.
pub async fn prune_session(
    conn: &mut SqliteConnection,
    session_id: Uuid,
) -> Result<(), PersistenceError> {
    sqlx::query("DELETE FROM session_message WHERE session_id = ?1")
        .bind(session_id.to_string())
        .execute(&mut *conn)
        .await?;
    sqlx::query("DELETE FROM session_fact WHERE session_id = ?1")
        .bind(session_id.to_string())
        .execute(&mut *conn)
        .await?;
    sqlx::query("DELETE FROM session_state WHERE session_id = ?1")
        .bind(session_id.to_string())
        .execute(&mut *conn)
        .await?;
    sqlx::query("DELETE FROM session_character WHERE session_id = ?1")
        .bind(session_id.to_string())
        .execute(&mut *conn)
        .await?;
    sqlx::query("DELETE FROM session_act WHERE session_id = ?1")
        .bind(session_id.to_string())
        .execute(&mut *conn)
        .await?;

    Ok(())
}

pub async fn delete_session(
    conn: &mut SqliteConnection,
    adventure_id: Uuid,
    session_id: Uuid,
) -> Result<(), PersistenceError> {
    let result = sqlx::query("DELETE FROM session WHERE id = ?1 AND adventure_id = ?2")
        .bind(session_id.to_string())
        .bind(adventure_id.to_string())
        .execute(&mut *conn)
        .await?;

    if result.rows_affected() == 0 {
        return Err(PersistenceError::Database(sqlx::Error::RowNotFound));
    }

    Ok(())
}

pub async fn seed_session(
    conn: &mut SqliteConnection,
    session_id: Uuid,
    adventure_id: Uuid,
) -> Result<(), PersistenceError> {
    sqlx::query(
        "INSERT INTO session_act (id, session_id, adventure_id, ordinal, goal, trigger, status,
                                  index_line, digest, from_seq, to_seq, created_at, updated_at)
         SELECT id, ?1, adventure_id, ordinal, goal, trigger, status, index_line, digest,
                from_seq, to_seq, created_at, updated_at
         FROM act WHERE adventure_id = ?2",
    )
    .bind(session_id.to_string())
    .bind(adventure_id.to_string())
    .execute(&mut *conn)
    .await?;

    sqlx::query(
        "INSERT INTO session_character (id, session_id, adventure_id, name, gender, headline,
                                        backstory, lore, appearance, appearance_current_body,
                                        appearance_current_outfit, relations, loras,
                                        message_example, status, is_player, created_at, updated_at)
         SELECT id, ?1, adventure_id, name, gender, headline, backstory, lore, appearance,
                appearance_current_body, appearance_current_outfit, relations, loras,
                message_example, status, is_player, created_at, updated_at
         FROM character WHERE adventure_id = ?2",
    )
    .bind(session_id.to_string())
    .bind(adventure_id.to_string())
    .execute(&mut *conn)
    .await?;

    sqlx::query(
        "INSERT INTO session_state (id, session_id, adventure_id, day, place, place_description,
                                    characters_present, open_threads, character_conditions, updated_at)
         SELECT id, ?1, adventure_id, day, place, place_description, characters_present,
                open_threads, character_conditions, updated_at
         FROM state WHERE adventure_id = ?2",
    )
    .bind(session_id.to_string())
    .bind(adventure_id.to_string())
    .execute(&mut *conn)
    .await?;

    sqlx::query(
        "INSERT INTO session_fact (id, session_id, adventure_id, facts, updated_at)
         SELECT id, ?1, adventure_id, facts, updated_at
         FROM fact WHERE adventure_id = ?2",
    )
    .bind(session_id.to_string())
    .bind(adventure_id.to_string())
    .execute(&mut *conn)
    .await?;

    sqlx::query(
        "INSERT INTO session_message (seq, session_id, adventure_id, character_id, narrator_id,
                                      text, ooc, created_at)
         SELECT seq, ?1, adventure_id, character_id, narrator_id, text, ooc, created_at
         FROM message WHERE adventure_id = ?2 ORDER BY seq",
    )
    .bind(session_id.to_string())
    .bind(adventure_id.to_string())
    .execute(&mut *conn)
    .await?;

    Ok(())
}

// ---------------------------------------------------------------------------
// Session character
// ---------------------------------------------------------------------------

/// The per-session mutable appearance, keyed by character id. A character
/// without a row is simply absent, so a fresh session returns an empty map.
#[derive(Clone, Debug, Default)]
pub struct SessionCharacterAppearance {
    pub body: Option<String>,
    pub pose: Option<String>,
}

pub async fn get_session_character_appearance(
    conn: &mut SqliteConnection,
    session_id: Uuid,
) -> Result<HashMap<Uuid, SessionCharacterAppearance>, PersistenceError> {
    let rows = sqlx::query(
        "SELECT id, appearance_current_body, appearance_current_pose FROM session_character
         WHERE session_id = ?1",
    )
    .bind(session_id.to_string())
    .fetch_all(&mut *conn)
    .await?;

    let mut appearances = HashMap::new();
    for row in rows {
        let id: String = row.get("id");
        appearances.insert(
            from_str_to_uuid(&id)?,
            SessionCharacterAppearance {
                body: row.get("appearance_current_body"),
                pose: row.get("appearance_current_pose"),
            },
        );
    }

    Ok(appearances)
}

pub async fn update_session_character_body(
    conn: &mut SqliteConnection,
    session_id: Uuid,
    character_id: Uuid,
    body: Option<&str>,
) -> Result<(), PersistenceError> {
    sqlx::query(
        "UPDATE session_character SET appearance_current_body = ?1
         WHERE session_id = ?2 AND id = ?3",
    )
    .bind(body)
    .bind(session_id.to_string())
    .bind(character_id.to_string())
    .execute(&mut *conn)
    .await?;

    Ok(())
}

pub async fn update_session_character_pose(
    conn: &mut SqliteConnection,
    session_id: Uuid,
    character_id: Uuid,
    pose: Option<&str>,
) -> Result<(), PersistenceError> {
    sqlx::query(
        "UPDATE session_character SET appearance_current_pose = ?1
         WHERE session_id = ?2 AND id = ?3",
    )
    .bind(pose)
    .bind(session_id.to_string())
    .bind(character_id.to_string())
    .execute(&mut *conn)
    .await?;

    Ok(())
}

// ---------------------------------------------------------------------------
// Session messages
// ---------------------------------------------------------------------------

struct SessionMessageRow {
    seq: u16,
    adventure_id: String,
    character_id: Option<String>,
    narrator_id: Option<String>,
    text: String,
    ooc: bool,
    created_at: String,
}

impl SessionMessageRow {
    fn decode(row: &SqliteRow) -> Self {
        Self {
            seq: row.get("seq"),
            adventure_id: row.get("adventure_id"),
            character_id: row.get("character_id"),
            narrator_id: row.get("narrator_id"),
            text: row.get("text"),
            ooc: row.get::<u8, _>("ooc") != 0,
            created_at: row.get("created_at"),
        }
    }

    fn into_message(self) -> Result<Message, PersistenceError> {
        Ok(Message {
            seq: Some(self.seq),
            adventure_id: from_str_to_uuid(&self.adventure_id)?,
            character_id: self
                .character_id
                .as_deref()
                .map(from_str_to_uuid)
                .transpose()?,
            narrator_id: self
                .narrator_id
                .as_deref()
                .map(from_str_to_uuid)
                .transpose()?,
            text: self.text,
            ooc: self.ooc,
            created_at: from_str_to_timestamp(&self.created_at)?,
        })
    }
}

pub async fn insert_session_messages(
    conn: &mut SqliteConnection,
    session_id: Uuid,
    messages: &[Message],
) -> Result<Vec<Message>, PersistenceError> {
    let mut stored = Vec::with_capacity(messages.len());
    for message in messages {
        let row = sqlx::query(
            "INSERT INTO session_message (session_id, seq, adventure_id, character_id, narrator_id, text, ooc, created_at)
             VALUES (?1, COALESCE((SELECT MAX(seq) FROM session_message WHERE session_id = ?1), 0) + 1,
                     ?2, ?3, ?4, ?5, ?6, ?7)
             RETURNING seq",
        )
        .bind(session_id.to_string())
        .bind(message.adventure_id.to_string())
        .bind(message.character_id.map(|id| id.to_string()))
        .bind(message.narrator_id.map(|id| id.to_string()))
        .bind(message.text.as_str())
        .bind(message.ooc as u16)
        .bind(from_timestamp_to_str(&message.created_at))
        .fetch_one(&mut *conn)
        .await?;

        let seq: u16 = row.get("seq");
        stored.push(Message {
            seq: Some(seq),
            ..message.clone()
        });
    }
    Ok(stored)
}

pub async fn fetch_session_since(
    conn: &mut SqliteConnection,
    session_id: Uuid,
    after_seq: u16,
) -> Result<Vec<Message>, PersistenceError> {
    let rows = sqlx::query(
        "SELECT seq, adventure_id, character_id, narrator_id, text, ooc, created_at
         FROM session_message WHERE session_id = ?1 AND seq > ?2 ORDER BY seq ASC",
    )
    .bind(session_id.to_string())
    .bind(after_seq)
    .fetch_all(&mut *conn)
    .await?;

    rows.iter()
        .map(SessionMessageRow::decode)
        .map(SessionMessageRow::into_message)
        .collect()
}

pub async fn fetch_session_last_n(
    conn: &mut SqliteConnection,
    session_id: Uuid,
    limit: u16,
) -> Result<Vec<Message>, PersistenceError> {
    let rows = sqlx::query(
        "SELECT seq, adventure_id, character_id, narrator_id, text, ooc, created_at
         FROM session_message WHERE session_id = ?1 ORDER BY seq DESC LIMIT ?2",
    )
    .bind(session_id.to_string())
    .bind(limit)
    .fetch_all(&mut *conn)
    .await?;

    rows.iter()
        .rev()
        .map(SessionMessageRow::decode)
        .map(SessionMessageRow::into_message)
        .collect()
}

pub async fn delete_session_messages(
    conn: &mut SqliteConnection,
    session_id: Uuid,
) -> Result<u64, PersistenceError> {
    let result = sqlx::query("DELETE FROM session_message WHERE session_id = ?1")
        .bind(session_id.to_string())
        .execute(&mut *conn)
        .await?;
    Ok(result.rows_affected())
}

pub async fn count_session_since_last_narration(
    conn: &mut SqliteConnection,
    session_id: Uuid,
) -> Result<Option<u8>, PersistenceError> {
    let row = sqlx::query(
        "SELECT (SELECT MAX(seq) FROM session_message
                 WHERE session_id = ?1 AND narrator_id IS NOT NULL) AS last_narration,
                (SELECT COUNT(*) FROM session_message
                 WHERE session_id = ?1
                   AND seq > COALESCE(
                       (SELECT MAX(seq) FROM session_message
                        WHERE session_id = ?1 AND narrator_id IS NOT NULL), 0)) AS since",
    )
    .bind(session_id.to_string())
    .fetch_one(&mut *conn)
    .await?;

    if row.get::<Option<i64>, _>("last_narration").is_none() {
        return Ok(None);
    }
    Ok(Some(row.get::<u8, _>("since")))
}

/// How many messages sit inside the session's active act.
pub async fn count_session_messages_per_act(
    conn: &mut SqliteConnection,
    session_id: Uuid,
) -> Result<u16, PersistenceError> {
    let session_id = session_id.to_string();

    let row = sqlx::query(
        "SELECT COUNT(*) AS count
         FROM session_message
         WHERE session_id = ?1
           AND seq >= COALESCE(
               (SELECT from_seq FROM session_act WHERE session_id = ?1 AND status = 'active'),
               0
           )",
    )
    .bind(&session_id)
    .fetch_one(&mut *conn)
    .await?;

    Ok(row.get::<u16, _>("count"))
}

// ---------------------------------------------------------------------------
// Session acts
// ---------------------------------------------------------------------------

struct SessionActRow {
    id: String,
    adventure_id: String,
    ordinal: u16,
    goal: String,
    trigger: Option<String>,
    status: String,
    index_line: Option<String>,
    digest: Option<String>,
    running_digest: Option<String>,
    digested_up_to_seq: u16,
    from_seq: u16,
    to_seq: u16,
    last_closure_score: u16,
    created_at: String,
    updated_at: String,
}

impl FromRow<'_, SqliteRow> for SessionActRow {
    fn from_row(row: &SqliteRow) -> Result<Self, Error> {
        Ok(Self {
            id: row.get("id"),
            adventure_id: row.get("adventure_id"),
            ordinal: row.get::<u16, _>("ordinal"),
            goal: row.get("goal"),
            trigger: row.get("trigger"),
            status: row.get("status"),
            index_line: row.get("index_line"),
            digest: row.get("digest"),
            running_digest: row.get("running_digest"),
            digested_up_to_seq: row.get::<u16, _>("digested_up_to_seq"),
            from_seq: row.get::<u16, _>("from_seq"),
            to_seq: row.get::<u16, _>("to_seq"),
            last_closure_score: row.get::<u16, _>("last_closure_score"),
            created_at: row.get("created_at"),
            updated_at: row.get("updated_at"),
        })
    }
}

impl TryFrom<SessionActRow> for Act {
    type Error = PersistenceError;

    fn try_from(row: SessionActRow) -> Result<Self, Self::Error> {
        let status =
            ActStatus::from_str(&row.status).ok_or_else(|| PersistenceError::InvalidAdventure {
                adventure: row.adventure_id.clone(),
                reason: format!("unknown act status `{}`", row.status),
            })?;

        Ok(Act {
            id: from_str_to_uuid(&row.id)?,
            adventure_id: from_str_to_uuid(&row.adventure_id)?,
            ordinal: row.ordinal,
            goal: row.goal,
            trigger: row.trigger,
            status,
            index_line: row.index_line,
            digest: row.digest,
            running_digest: row.running_digest,
            digested_up_to_seq: row.digested_up_to_seq,
            from_seq: row.from_seq,
            to_seq: row.to_seq,
            last_closure_score: row.last_closure_score,
            created_at: from_str_to_timestamp(&row.created_at)?,
            updated_at: from_str_to_timestamp(&row.updated_at)?,
        })
    }
}

pub async fn get_session_acts(
    conn: &mut SqliteConnection,
    session_id: Uuid,
) -> Result<Vec<Act>, PersistenceError> {
    let rows = sqlx::query_as::<_, SessionActRow>(
        "SELECT id, adventure_id, ordinal, goal, trigger, status, index_line, digest,
                running_digest, digested_up_to_seq, from_seq, to_seq, last_closure_score,
                created_at, updated_at
         FROM session_act WHERE session_id = ?1 ORDER BY ordinal ASC",
    )
    .bind(session_id.to_string())
    .fetch_all(&mut *conn)
    .await?;

    rows.into_iter().map(Act::try_from).collect()
}

pub async fn get_all_sessions(
    conn: &mut SqliteConnection,
    adventure_id: Uuid,
) -> Result<Vec<Uuid>, PersistenceError> {
    let ids: Vec<String> = sqlx::query_scalar(
        "SELECT id FROM session WHERE adventure_id = ?1 ORDER BY created_at DESC",
    )
    .bind(adventure_id.to_string())
    .fetch_all(&mut *conn)
    .await?;

    ids.into_iter().map(|id| from_str_to_uuid(&id)).collect()
}

pub async fn get_active_session_act(
    conn: &mut SqliteConnection,
    session_id: Uuid,
) -> Result<Option<Act>, PersistenceError> {
    let row = sqlx::query_as::<_, SessionActRow>(
        "SELECT id, adventure_id, ordinal, goal, trigger, status, index_line, digest,
                running_digest, digested_up_to_seq, from_seq, to_seq, last_closure_score,
                created_at, updated_at
         FROM session_act
         WHERE session_id = ?1 AND status = 'active' ORDER BY ordinal DESC LIMIT 1",
    )
    .bind(session_id.to_string())
    .fetch_optional(&mut *conn)
    .await?;

    row.map(Act::try_from).transpose()
}

pub async fn activate_first_session_act(
    conn: &mut SqliteConnection,
    session_id: Uuid,
) -> Result<Act, PersistenceError> {
    let row = sqlx::query_as::<_, SessionActRow>(
        "UPDATE session_act SET status = 'active' WHERE session_id = ?1 AND ordinal = 0
         RETURNING id, adventure_id, ordinal, goal, trigger, status, index_line, digest,
                   running_digest, digested_up_to_seq, from_seq, to_seq, last_closure_score,
                   created_at, updated_at",
    )
    .bind(session_id.to_string())
    .fetch_one(&mut *conn)
    .await?;

    Act::try_from(row)
}

pub async fn close_session_act(
    conn: &mut SqliteConnection,
    session_id: Uuid,
    act_id: Uuid,
    index_line: &str,
    digest: &str,
    status: &str,
    to_seq: u16,
) -> Result<(), PersistenceError> {
    sqlx::query(
        "UPDATE session_act
         SET index_line = ?3, digest = ?4, status = ?5, to_seq = ?6
         WHERE session_id = ?1 AND id = ?2",
    )
    .bind(session_id.to_string())
    .bind(act_id.to_string())
    .bind(index_line)
    .bind(digest)
    .bind(status)
    .bind(to_seq)
    .execute(conn)
    .await?;

    Ok(())
}

pub async fn activate_next_session_act(
    conn: &mut SqliteConnection,
    session_id: Uuid,
    from_seq: u16,
) -> Result<Option<Act>, PersistenceError> {
    let row = sqlx::query_as::<_, SessionActRow>(
        r#"
        UPDATE session_act
        SET status = 'active', from_seq = ?2, to_seq = ?2
        WHERE session_id = ?1 AND ordinal = (
            SELECT ordinal + 1 FROM session_act
            WHERE session_id = ?1 AND status IN ('resolved', 'failed', 'bypassed')
            ORDER BY ordinal DESC LIMIT 1
        )
        RETURNING id, adventure_id, ordinal, goal, trigger, status, index_line, digest,
                  running_digest, digested_up_to_seq, from_seq, to_seq, last_closure_score,
                  created_at, updated_at"#,
    )
    .bind(session_id.to_string())
    .bind(from_seq)
    .fetch_optional(&mut *conn)
    .await?;

    row.map(Act::try_from).transpose()
}

pub async fn update_session_act_running_digest(
    conn: &mut SqliteConnection,
    session_id: Uuid,
    act_id: Uuid,
    running_digest: &str,
    digested_up_to_seq: u16,
) -> Result<(), PersistenceError> {
    sqlx::query(
        "UPDATE session_act SET running_digest = ?3, digested_up_to_seq = ?4
         WHERE session_id = ?1 AND id = ?2",
    )
    .bind(session_id.to_string())
    .bind(act_id.to_string())
    .bind(running_digest)
    .bind(digested_up_to_seq)
    .execute(conn)
    .await?;

    Ok(())
}

pub async fn update_active_session_act_last_closure_score(
    conn: &mut SqliteConnection,
    session_id: Uuid,
    score: u8,
) -> Result<Option<Act>, PersistenceError> {
    let row = sqlx::query_as::<_, SessionActRow>(
        "UPDATE session_act SET last_closure_score = ?2
         WHERE session_id = ?1 AND status = 'active'
         RETURNING id, adventure_id, ordinal, goal, trigger, status, index_line, digest,
                   running_digest, digested_up_to_seq, from_seq, to_seq, last_closure_score,
                   created_at, updated_at",
    )
    .bind(session_id.to_string())
    .bind(score)
    .fetch_optional(&mut *conn)
    .await?;

    row.map(Act::try_from).transpose()
}

// ---------------------------------------------------------------------------
// Session state and facts
// ---------------------------------------------------------------------------

struct SessionStateRow {
    id: String,
    adventure_id: String,
    day: String,
    place: String,
    place_description: String,
    characters_present: String,
    open_threads: String,
    character_conditions: String,
    updated_at: String,
}

impl FromRow<'_, SqliteRow> for SessionStateRow {
    fn from_row(row: &SqliteRow) -> Result<Self, Error> {
        Ok(Self {
            id: row.get("id"),
            adventure_id: row.get("adventure_id"),
            day: row.get("day"),
            place: row.get("place"),
            place_description: row.get("place_description"),
            characters_present: row.get("characters_present"),
            open_threads: row.get("open_threads"),
            character_conditions: row.get("character_conditions"),
            updated_at: row.get("updated_at"),
        })
    }
}

fn parse_character_conditions(
    text: &str,
) -> Result<Vec<crate::backend::domain::memory::CharacterCondition>, PersistenceError> {
    if text.trim().is_empty() {
        return Ok(Vec::new());
    }
    serde_json::from_str(text).map_err(PersistenceError::ParsingError)
}

impl TryFrom<SessionStateRow> for State {
    type Error = PersistenceError;

    fn try_from(row: SessionStateRow) -> Result<Self, Self::Error> {
        Ok(State {
            id: from_str_to_uuid(&row.id)?,
            adventure_id: from_str_to_uuid(&row.adventure_id)?,
            day: row.day,
            place: row.place,
            place_description: row.place_description,
            characters_present: parse_json_array(Some(&row.characters_present))?,
            open_threads: parse_json_array(Some(&row.open_threads))?,
            character_conditions: parse_character_conditions(&row.character_conditions)?,
            updated_at: from_str_to_timestamp(&row.updated_at)?,
        })
    }
}

pub async fn get_session_state(
    conn: &mut SqliteConnection,
    session_id: Uuid,
) -> Result<Option<State>, PersistenceError> {
    let row = sqlx::query_as::<_, SessionStateRow>(
        "SELECT id, adventure_id, day, place, place_description, characters_present,
                open_threads, character_conditions, updated_at
         FROM session_state WHERE session_id = ?1",
    )
    .bind(session_id.to_string())
    .fetch_optional(&mut *conn)
    .await?;

    row.map(State::try_from).transpose()
}

/// The characters marked present in the session's state snapshot.
pub async fn get_session_active_candidates(
    conn: &mut SqliteConnection,
    session_id: Uuid,
) -> Result<Vec<String>, PersistenceError> {
    let row = sqlx::query("SELECT characters_present FROM session_state WHERE session_id = ?1")
        .bind(session_id.to_string())
        .fetch_one(&mut *conn)
        .await?;

    parse_json_array(row.get("characters_present"))
}

pub async fn upsert_session_state(
    conn: &mut SqliteConnection,
    session_id: Uuid,
    state: &State,
) -> Result<(), PersistenceError> {
    let characters_present = serde_json::to_string(&state.characters_present)?;
    let open_threads = serde_json::to_string(&state.open_threads)?;
    let character_conditions = serde_json::to_string(&state.character_conditions)?;

    let updated_at = from_timestamp_to_str(&state.updated_at);
    let updated = sqlx::query(
        "UPDATE session_state
         SET adventure_id = ?1, day = ?2, place = ?3, place_description = ?4,
             characters_present = ?5, open_threads = ?6, character_conditions = ?7,
             updated_at = ?8
         WHERE session_id = ?9",
    )
    .bind(state.adventure_id.to_string())
    .bind(&state.day)
    .bind(&state.place)
    .bind(&state.place_description)
    .bind(&characters_present)
    .bind(&open_threads)
    .bind(&character_conditions)
    .bind(&updated_at)
    .bind(session_id.to_string())
    .execute(&mut *conn)
    .await?;

    if updated.rows_affected() == 0 {
        sqlx::query(
            "INSERT INTO session_state (id, session_id, adventure_id, day, place, place_description,
                                        characters_present, open_threads, character_conditions, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        )
        .bind(state.id.to_string())
        .bind(session_id.to_string())
        .bind(state.adventure_id.to_string())
        .bind(&state.day)
        .bind(&state.place)
        .bind(&state.place_description)
        .bind(&characters_present)
        .bind(&open_threads)
        .bind(&character_conditions)
        .bind(&updated_at)
        .execute(conn)
        .await?;
    }

    Ok(())
}

fn parse_facts(text: &str) -> Result<Vec<Fact>, PersistenceError> {
    if text.trim().is_empty() {
        return Ok(Vec::new());
    }
    serde_json::from_str(text).map_err(PersistenceError::ParsingError)
}

pub async fn get_session_facts(
    conn: &mut SqliteConnection,
    session_id: Uuid,
) -> Result<Vec<Fact>, PersistenceError> {
    let row =
        sqlx::query_scalar::<_, String>("SELECT facts FROM session_fact WHERE session_id = ?1")
            .bind(session_id.to_string())
            .fetch_optional(&mut *conn)
            .await?;

    match row {
        Some(facts) => parse_facts(&facts),
        None => Ok(Vec::new()),
    }
}

pub async fn upsert_session_facts(
    conn: &mut SqliteConnection,
    session_id: Uuid,
    adventure_id: Uuid,
    facts: &[Fact],
) -> Result<(), PersistenceError> {
    let encoded = serde_json::to_string(facts)?;

    let updated =
        sqlx::query("UPDATE session_fact SET adventure_id = ?1, facts = ?2 WHERE session_id = ?3")
            .bind(adventure_id.to_string())
            .bind(&encoded)
            .bind(session_id.to_string())
            .execute(&mut *conn)
            .await?;

    if updated.rows_affected() == 0 {
        sqlx::query(
            "INSERT INTO session_fact (id, session_id, adventure_id, facts)
             VALUES (?1, ?2, ?3, ?4)",
        )
        .bind(Uuid::new_v4().to_string())
        .bind(session_id.to_string())
        .bind(adventure_id.to_string())
        .bind(encoded)
        .execute(conn)
        .await?;
    }

    Ok(())
}
