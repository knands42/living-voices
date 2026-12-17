use sqlx::{Acquire, SqlitePool};
use thiserror::Error;
use uuid::Uuid;

use crate::backend::PersistenceError;
use crate::backend::application::context::{ContextBuilder, ContextData};
use crate::backend::application::port::memory_port::{
    ActCloserPort, ClosedAct, ClosedActError, DistillError, DistilledFact, DistilledMemory,
    MemoryDistillerPort,
};
use crate::backend::application::state::{SharedState, StateError};
use crate::backend::domain::adventure::Adventure;
use crate::backend::domain::memory::{Act, ActStatus};
use crate::backend::domain::message::Message;
use crate::backend::persistence::act_persistence::{activate_next_act, close_act, get_active_act};
use crate::backend::persistence::fact_persistence::upsert_facts;
use crate::backend::persistence::session_persistence::{
    activate_next_session_act, close_session_act, get_active_session_act,
    update_session_act_running_digest, upsert_session_facts, upsert_session_state,
};
use crate::backend::persistence::state_persistence::upsert_state;
use crate::config::MemorySettings;

#[derive(Error, Debug)]
pub enum MemoryManagerError {
    #[error("failed to compress memory: {0}")]
    CompressionFailed(#[from] DistillError),
    #[error("failed to close the act: {0}")]
    ActClosureError(#[from] ClosedActError),
    #[error(transparent)]
    State(#[from] StateError),
    #[error(transparent)]
    DatabaseError(#[from] PersistenceError),
    #[error("message for {0} fetched from the store without a sequence number")]
    MissingSequence(String),
}

#[derive(Clone, Debug)]
pub struct MemoryManager<D: MemoryDistillerPort, C: ActCloserPort> {
    state: SharedState,
    pool: SqlitePool,
    distiller: D,
    closer: C,
    memory_settings: MemorySettings,
}

impl<D: MemoryDistillerPort, C: ActCloserPort> MemoryManager<D, C> {
    pub fn new(
        state: SharedState,
        pool: SqlitePool,
        distiller: D,
        closer: C,
        memory_settings: MemorySettings,
    ) -> Self {
        Self {
            state,
            pool,
            distiller,
            closer,
            memory_settings,
        }
    }

    pub fn needs_compression(&self, uncovered_messages_len: usize) -> bool {
        uncovered_messages_len >= self.memory_settings.compress_after_threshold as usize
    }

    /// How many recent messages the prompt should carry as raw turns.
    pub fn recent_messages_window(&self) -> u16 {
        self.memory_settings.compress_last_messages as u16
    }

    /// Compress every message not yet covered by the latest summary.
    pub async fn compress_and_update(
        &self,
        act: &Act,
        uncovered: &[Message],
    ) -> Result<(), MemoryManagerError> {
        let adventure = {
            let guard = self.state.read()?;
            let Some(adventure) = guard.current_adventure.as_ref() else {
                log::warn!("compression requested with no loaded adventure; skipping");
                return Ok(());
            };
            adventure.clone()
        };

        let Some(last) = uncovered.last() else {
            log::debug!("nothing to compress: no uncovered messages");
            return Ok(());
        };
        let digested_up_to_seq = last
            .seq
            .ok_or_else(|| MemoryManagerError::MissingSequence(last.text.clone()))?;

        let session_id = self.session_id();
        let mut conn = self.pool.acquire().await.map_err(PersistenceError::from)?;

        let data = ContextData::load(&mut conn, adventure.id, session_id).await?;
        log::debug!(
            "distilling {} uncovered messages for act {}",
            uncovered.len(),
            act.id
        );
        let prompt = ContextBuilder::build_distill_prompt(&adventure, &data, uncovered);
        let distilled = self.distiller.distill(&prompt).await?;

        self.persist_distilled(
            &mut conn,
            &adventure,
            session_id,
            act,
            distilled,
            digested_up_to_seq,
        )
        .await?;
        log::info!("memory compacted to seq {digested_up_to_seq}");
        Ok(())
    }

    pub async fn close_current_act(
        &self,
        act: &Act,
        uncovered_messages: &[Message],
    ) -> Result<(), MemoryManagerError> {
        let adventure = {
            let guard = self.state.read()?;
            let Some(adventure) = guard.current_adventure.as_ref() else {
                log::warn!("act close requested with no loaded adventure; skipping");
                return Ok(());
            };
            adventure.clone()
        };

        let session_id = self.session_id();
        let mut conn = self.pool.acquire().await.map_err(PersistenceError::from)?;

        log::info!("closing act {} for adventure {}", act.id, adventure.id);
        if uncovered_messages.is_empty() {
            log::debug!("closing act {} with no uncovered messages", act.id);
        }

        let data = ContextData::load(&mut conn, adventure.id, session_id).await?;

        // Distill first so facts/state can be up to date
        let distilled = {
            let prompt =
                ContextBuilder::build_distill_prompt(&adventure, &data, uncovered_messages);
            self.distiller.distill(&prompt).await?
        };

        let closed = {
            let prompt =
                ContextBuilder::build_act_close_prompt(&adventure, &data, uncovered_messages);
            self.closer.close_act(&prompt).await?
        };

        let digested_up_to_seq = if let Some(last) = uncovered_messages.last() {
            last.seq
                .ok_or_else(|| MemoryManagerError::MissingSequence(last.text.clone()))?
        } else {
            0
        };

        self.persist_close(
            &mut conn,
            &adventure,
            session_id,
            act,
            distilled,
            closed,
            digested_up_to_seq,
        )
        .await
    }

    fn session_id(&self) -> Option<Uuid> {
        self.state.read().ok()?.current_session_id
    }

    async fn persist_close(
        &self,
        conn: &mut sqlx::SqliteConnection,
        adventure: &Adventure,
        session_id: Option<Uuid>,
        act: &Act,
        distilled: DistilledMemory,
        closed: ClosedAct,
        to_seq: u16,
    ) -> Result<(), MemoryManagerError> {
        let mut tx = conn.begin().await.map_err(PersistenceError::from)?;

        let facts = DistilledFact::into_facts(distilled.facts);

        let state = distilled
            .state
            .into_state(adventure.id, adventure.player_name());

        let status = ActStatus::from(closed.status).to_string();
        let next_act = match session_id {
            Some(session_id) => {
                upsert_session_facts(&mut tx, session_id, adventure.id, &facts).await?;
                upsert_session_state(&mut tx, session_id, &state).await?;
                update_session_act_running_digest(
                    &mut tx,
                    session_id,
                    act.id,
                    &distilled.running_digest,
                    to_seq,
                )
                .await?;
                close_session_act(
                    &mut tx,
                    session_id,
                    act.id,
                    &closed.index_line,
                    &closed.digest,
                    &status,
                    to_seq,
                )
                .await?;
                activate_next_session_act(&mut tx, session_id, to_seq + 1).await?
            }
            None => {
                upsert_facts(&mut tx, adventure.id, &facts).await?;
                upsert_state(&mut tx, &state).await?;
                close_act(
                    &mut tx,
                    act.id,
                    &closed.index_line,
                    &closed.digest,
                    &status,
                    to_seq,
                )
                .await?;
                activate_next_act(&mut tx, adventure.id, to_seq + 1).await?
            }
        };

        tx.commit().await.map_err(PersistenceError::from)?;

        log::info!("act {} closed at seq {to_seq}", act.id);
        if next_act.is_none() {
            log::info!("adventure {} complete: no further acts", adventure.id);
        }

        {
            let mut guard = self.state.write()?;
            guard.current_act = next_act;
            guard.current_state = Some(state);
            guard.current_facts = facts;
        }
        Ok(())
    }

    async fn persist_distilled(
        &self,
        conn: &mut sqlx::SqliteConnection,
        adventure: &Adventure,
        session_id: Option<Uuid>,
        act: &Act,
        distilled: DistilledMemory,
        digested_up_to_seq: u16,
    ) -> Result<(), MemoryManagerError> {
        let mut tx = conn.begin().await.map_err(PersistenceError::from)?;

        let facts = DistilledFact::into_facts(distilled.facts);

        let state = distilled
            .state
            .into_state(adventure.id, adventure.player_name());

        let refreshed_act = match session_id {
            Some(session_id) => {
                upsert_session_facts(&mut tx, session_id, adventure.id, &facts).await?;
                upsert_session_state(&mut tx, session_id, &state).await?;
                update_session_act_running_digest(
                    &mut tx,
                    session_id,
                    act.id,
                    &distilled.running_digest,
                    digested_up_to_seq,
                )
                .await?;
                tx.commit().await.map_err(PersistenceError::from)?;
                get_active_session_act(conn, session_id).await?
            }
            None => {
                upsert_facts(&mut tx, adventure.id, &facts).await?;
                upsert_state(&mut tx, &state).await?;
                tx.commit().await.map_err(PersistenceError::from)?;
                get_active_act(conn, adventure.id).await?
            }
        };

        {
            let mut guard = self.state.write()?;
            guard.current_act = refreshed_act;
            guard.current_state = Some(state);
            guard.current_facts = facts;
        }
        Ok(())
    }
}
