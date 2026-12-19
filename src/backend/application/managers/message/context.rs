use sqlx::SqliteConnection;
use uuid::Uuid;

use crate::backend::PersistenceError;
use crate::backend::application::context::ContextData;
use crate::backend::application::port::chat_port::{ChatPort, NarratorPort};
use crate::backend::application::port::memory_port::{ActCloserPort, MemoryDistillerPort};
use crate::backend::domain::adventure::Adventure;
use crate::backend::domain::memory::Act;
use crate::backend::domain::message::Message;
use crate::backend::persistence::adventure_persistence::get_adventure_for_session;
use crate::backend::persistence::session_persistence::{
    count_session_since_last_narration, fetch_session_last_n, fetch_session_since,
    get_active_session_act, get_session_active_candidates,
};

use super::message_manager::{MessageManager, MessageManagerError};

pub(super) struct MessageContext {
    pub(super) adventure: Adventure,
    pub(super) present_names: Vec<String>,
    pub(super) messages_since_narration: Option<u8>,
    pub(super) active_act: Option<Act>,
    pub(super) uncovered_messages: Vec<Message>,
}

impl<
    CHAT: ChatPort,
    NARRATOR: NarratorPort,
    MEMORY: MemoryDistillerPort + Clone + 'static,
    ACT: ActCloserPort + Clone + 'static,
> MessageManager<CHAT, NARRATOR, MEMORY, ACT>
{
    pub(super) async fn gather_data(
        &self,
        adventure_id: Uuid,
        session_id: Uuid,
    ) -> Result<MessageContext, MessageManagerError> {
        let mut conn = self.pool.acquire().await.map_err(PersistenceError::from)?;
        let adventure = match get_adventure_for_session(&mut conn, adventure_id, session_id).await {
            Ok(adventure) => adventure,
            Err(PersistenceError::Database(sqlx::Error::RowNotFound)) => {
                return Err(MessageManagerError::NoAdventure);
            }
            Err(err) => return Err(err.into()),
        };
        let present_names = get_session_active_candidates(&mut conn, session_id).await?;
        let messages_since_narration =
            count_session_since_last_narration(&mut conn, session_id).await?;
        let active_act = get_active_session_act(&mut conn, session_id).await?;
        let uncovered_messages = self
            .load_uncovered(&mut conn, session_id, &active_act)
            .await?;

        Ok(MessageContext {
            adventure,
            present_names,
            messages_since_narration,
            active_act,
            uncovered_messages,
        })
    }

    pub(super) async fn load_context(
        &self,
        session_id: Uuid,
    ) -> Result<ContextData, MessageManagerError> {
        let mut conn = self.pool.acquire().await.map_err(PersistenceError::from)?;
        let data = ContextData::load(&mut conn, session_id).await?;

        Ok(data)
    }

    async fn load_uncovered(
        &self,
        conn: &mut SqliteConnection,
        session_id: Uuid,
        active_act: &Option<Act>,
    ) -> Result<Vec<Message>, MessageManagerError> {
        let window = self.memory_manager.recent_messages_window();
        load_uncovered_messages(conn, session_id, active_act, window).await
    }
}

async fn load_uncovered_messages(
    conn: &mut SqliteConnection,
    session_id: Uuid,
    active_act: &Option<Act>,
    window: u16,
) -> Result<Vec<Message>, MessageManagerError> {
    let Some(act) = active_act else {
        log::debug!("no active act; nothing uncovered to carry");
        return Ok(vec![]);
    };

    let uncovered = fetch_session_since(conn, session_id, act.digested_up_to_seq).await?;

    if act.ordinal != 0 && uncovered.len() < window as usize {
        return Ok(fetch_session_last_n(conn, session_id, window).await?);
    }

    Ok(uncovered)
}

#[cfg(test)]
mod load_uncovered_tests {
    use super::*;
    use crate::backend::persistence::db::open_pool;
    use crate::backend::persistence::migrator::run_migrations;
    use crate::backend::persistence::session_persistence::{
        create_session, insert_session_messages,
    };
    use sqlx::SqlitePool;
    use std::path::{Path, PathBuf};
    use uuid::Uuid;

    struct TempDb(PathBuf);
    impl Drop for TempDb {
        fn drop(&mut self) {
            let base = self.0.to_string_lossy().into_owned();
            for suffix in ["", "-wal", "-shm"] {
                let _ = std::fs::remove_file(format!("{base}{suffix}"));
            }
        }
    }

    async fn setup() -> (SqlitePool, TempDb, Uuid, Uuid) {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("load_uncovered_test_{}.db", Uuid::new_v4()));
        let db = TempDb(path);
        let db_str = db.0.to_string_lossy().into_owned();

        let migrating = open_pool(&db_str).await.expect("open pool");
        run_migrations(&migrating).await.expect("run migrations");
        let pool = open_pool(&db_str).await.expect("reopen pool");

        let adventure_id = Uuid::new_v4();
        let mut conn = pool.acquire().await.expect("acquire");
        sqlx::query("INSERT INTO adventure (id, title) VALUES (?1, ?2)")
            .bind(adventure_id.to_string())
            .bind("Test adventure")
            .execute(&mut *conn)
            .await
            .expect("insert adventure");
        let session_id = create_session(&mut conn, adventure_id)
            .await
            .expect("create session");

        (pool, db, adventure_id, session_id)
    }

    async fn seed_messages(
        pool: &SqlitePool,
        adventure_id: Uuid,
        session_id: Uuid,
        count: usize,
    ) -> Vec<Message> {
        let mut conn = pool.acquire().await.expect("acquire");
        let mut stored = Vec::with_capacity(count);
        for i in 0..count {
            let message = Message::new(adventure_id, None, None, format!("message {i}"), false);
            stored.extend(
                insert_session_messages(&mut conn, session_id, std::slice::from_ref(&message))
                    .await
                    .expect("insert message"),
            );
        }
        stored
    }

    #[tokio::test]
    async fn returns_empty_without_an_active_act() {
        let (pool, _db, _adventure_id, session_id) = setup().await;
        let mut conn = pool.acquire().await.expect("acquire");

        let messages = load_uncovered_messages(&mut conn, session_id, &None, 50)
            .await
            .expect("load uncovered");

        assert!(messages.is_empty());
    }

    #[tokio::test]
    async fn an_active_act_returns_every_stored_message_without_a_digest_watermark() {
        let (pool, _db, adventure_id, session_id) = setup().await;
        let stored = seed_messages(&pool, adventure_id, session_id, 10).await;
        let mut conn = pool.acquire().await.expect("acquire");

        let act = Act::new(adventure_id, 0, "goal");

        let messages = load_uncovered_messages(&mut conn, session_id, &Some(act), 5)
            .await
            .expect("load uncovered");

        assert_eq!(messages.len(), stored.len());
    }
}
