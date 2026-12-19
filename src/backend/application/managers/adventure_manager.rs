use std::collections::HashMap;

use crate::backend::application::document::adventure_document::{
    Document, DocumentCharacter, DocumentSpeaker,
};
use crate::backend::application::engines::{EnginesError, EnginesHandle};
use crate::backend::application::gallery::adventure_gallery::AdventureGallery;
use crate::backend::domain::adventure::{AdventureOrigin, AdventureStatus, OngoingAdventure};
use crate::backend::domain::character::Character;
use crate::backend::domain::lore::Lore;
use crate::backend::domain::memory::{Act, ActStatus, Fact, State};
use crate::backend::domain::message::Message;
use crate::backend::domain::narrator::Narrator;
use crate::backend::persistence::act_persistence::{
    delete_act, get_acts, insert_default_act, upsert_act,
};
use crate::backend::persistence::adventure_persistence::{
    delete_adventure as delete_adventure_rows, find_adventure_by_title, get_adventure_for_session,
    get_adventure_summaries, get_adventure_title_variant_if_taken, get_ongoing_adventures,
    update_adventure, update_adventure_status,
};
use crate::backend::persistence::characters_persistence::{
    insert_character, insert_default_player_character,
};
use crate::backend::persistence::fact_persistence::{
    get_facts, insert_default_facts, upsert_facts,
};
use crate::backend::persistence::lore_persistence::{insert_default_lore, insert_lore};
use crate::backend::persistence::message_persistence::{
    delete_messages, fetch_last_n, fetch_since, insert_messages,
};
use crate::backend::persistence::player_persistence::get_username;
use crate::backend::persistence::session_persistence::{
    activate_first_session_act, create_session, delete_session, fetch_session_last_n,
    get_active_session_act, get_all_sessions, get_session_acts, get_session_facts,
    get_session_state, prune_session, seed_session, upsert_session_facts, upsert_session_state,
};
use crate::backend::persistence::state_persistence::{
    get_state, insert_default_state, upsert_state,
};
use crate::backend::{
    PersistenceError,
    application::state::{AppState, SharedState, StateError},
    domain::adventure::{Adventure, AdventureSummary},
    persistence::{
        adventure_persistence::{get_adventure, insert_adventure},
        narrator_persistence::insert_default_narrator,
    },
};
use crate::config::{ConfigHandle, TextRole};
use sqlx::{Acquire, SqlitePool};
use thiserror::Error;
use uuid::Uuid;

#[derive(Error, Debug)]
pub enum AdventureManagerError {
    #[error(transparent)]
    State(#[from] StateError),
    #[error(transparent)]
    DatabaseError(#[from] PersistenceError),
    #[error("adventure is incomplete: {0}")]
    AdventureIncomplete(String),
    #[error("the adventure is not a draft: {0}")]
    NotDraft(String),
    #[error("could not bring the engines up: {0}")]
    FailureWithEngines(#[from] EnginesError),
}

pub enum AdventureStartEvent {
    AdventureStarted,
    EnginesStarted,
}

pub type AdventureStartSink = dyn Fn(AdventureStartEvent) + Send + Sync;

#[derive(Clone, Debug)]
pub struct AdventureManager {
    state: SharedState,
    pool: SqlitePool,
    config: ConfigHandle,
    engines: EnginesHandle,
    adventure_gallery: AdventureGallery,
}

impl AdventureManager {
    pub fn new(
        state: SharedState,
        pool: SqlitePool,
        config: ConfigHandle,
        engines: EnginesHandle,
        adventure_gallery: AdventureGallery,
    ) -> Self {
        Self {
            state,
            pool,
            config,
            engines,
            adventure_gallery,
        }
    }

    pub async fn create_adventure(
        &self,
        title: String,
        headline: String,
        tone: String,
    ) -> Result<Adventure, AdventureManagerError> {
        let mut conn = self.pool.acquire().await.map_err(PersistenceError::from)?;

        let adventure_id = Uuid::new_v4();
        let author = get_username(&mut conn).await?;
        let adventure_summary = insert_adventure(
            &mut conn,
            adventure_id,
            title.as_str(),
            headline.as_str(),
            tone.as_str(),
            &author,
            vec![],
        )
        .await?;

        let narrator_id = Uuid::new_v4();
        insert_default_narrator(&mut conn, narrator_id, adventure_id).await?;

        let state_id = Uuid::new_v4();
        let default_state = insert_default_state(&mut conn, state_id, adventure_summary.id).await?;

        let fact_id = Uuid::new_v4();
        insert_default_facts(&mut conn, fact_id, adventure_summary.id).await?;

        let player_character_id = Uuid::new_v4();
        let default_player_character =
            insert_default_player_character(&mut conn, player_character_id, adventure_summary.id)
                .await?;

        let act_id = Uuid::new_v4();
        let default_act = insert_default_act(
            &mut conn,
            act_id,
            adventure_summary.id,
            0,
            Act::DEFAULT_ACT_GOAL,
            ActStatus::Unstarted.as_str(),
        )
        .await?;

        let lore_id = Uuid::new_v4();
        insert_default_lore(&mut conn, lore_id, adventure_summary.id).await?;

        let new_adventure = get_adventure(&mut conn, adventure_summary.id).await?;
        {
            let mut guard = self.state.write()?;
            guard.current_adventure = Some(new_adventure.clone());
            guard.current_act = Some(default_act);
            guard.current_state = Some(default_state);
            guard.player = Some(default_player_character);
        }

        log::info!(
            "adventure created: {} '{}'",
            new_adventure.id,
            new_adventure.title
        );
        Ok(new_adventure)
    }

    pub async fn update_status(
        &self,
        adventure_id: Uuid,
        status: AdventureStatus,
    ) -> Result<(), AdventureManagerError> {
        let mut conn = self.pool.acquire().await.map_err(PersistenceError::from)?;
        update_adventure_status(&mut conn, adventure_id, status).await?;

        match self.state.write() {
            Ok(mut guard) => {
                if let Some(adventure) = &mut guard.current_adventure
                    && adventure.id == adventure_id
                {
                    adventure.status = status;
                }
            }
            Err(err) => {
                log::warn!("could not update in-memory status for {adventure_id}: {err}")
            }
        }

        Ok(())
    }

    pub async fn update_adventure(
        &self,
        adventure: &Adventure,
    ) -> Result<Adventure, AdventureManagerError> {
        let mut conn = self.pool.acquire().await.map_err(PersistenceError::from)?;
        update_adventure(&mut conn, adventure).await?;

        match self.state.write() {
            Ok(mut guard) => {
                if guard
                    .current_adventure
                    .as_ref()
                    .is_some_and(|current| current.id == adventure.id)
                {
                    guard.current_adventure = Some(adventure.clone());
                }
            }
            Err(err) => {
                log::warn!(
                    "could not update in-memory adventure {}: {err}",
                    adventure.id
                )
            }
        }

        Ok(adventure.clone())
    }

    pub async fn create_initial_messages(
        &self,
        messages: &[Message],
    ) -> Result<(), AdventureManagerError> {
        let mut conn = self.pool.acquire().await.map_err(PersistenceError::from)?;
        insert_messages(&mut conn, messages).await?;

        Ok(())
    }

    pub async fn upsert_act(&self, act: &Act) -> Result<(), AdventureManagerError> {
        let mut conn = self.pool.acquire().await.map_err(PersistenceError::from)?;

        let upserted_act = upsert_act(&mut conn, act).await?;

        if upserted_act.status == ActStatus::Active {
            let mut guard = self.state.write()?;
            if guard
                .current_adventure
                .as_ref()
                .is_some_and(|adventure| adventure.id == upserted_act.adventure_id)
            {
                guard.current_act = Some(upserted_act.clone());
            }
        }

        Ok(())
    }

    pub async fn delete_act(&self, act_id: Uuid) -> Result<(), AdventureManagerError> {
        let mut conn = self.pool.acquire().await.map_err(PersistenceError::from)?;

        delete_act(&mut conn, act_id).await?;

        Ok(())
    }

    /// Loads an adventure from the database and updates the shared state
    pub async fn load_adventure(
        &self,
        adventure_id: Uuid,
        session_id: Uuid,
    ) -> Result<MemorySnapshot, AdventureManagerError> {
        let mut conn = self.pool.acquire().await.map_err(PersistenceError::from)?;
        let adventure = get_adventure_for_session(&mut conn, adventure_id, session_id).await?;

        let (current_act, current_state, current_facts) = {
            let acts = get_session_acts(&mut conn, session_id).await?;
            let current_act = match get_active_session_act(&mut conn, session_id).await? {
                Some(act) => Some(act),
                None => acts.iter().min_by_key(|act| act.ordinal).cloned(),
            };
            let current_state = get_session_state(&mut conn, session_id).await?;
            let current_facts = get_session_facts(&mut conn, session_id).await?;
            (current_act, current_state, current_facts)
        };

        let player = adventure.characters.iter().find(|c| c.is_player).cloned();
        {
            let mut guard = self.state.write()?;
            guard.current_adventure = Some(adventure);
            guard.current_session_id = Some(session_id);
            guard.current_act = current_act;
            guard.current_state = current_state;
            guard.current_facts = current_facts;
            guard.player = player;
        }

        log::debug!("loaded adventure {adventure_id}");
        Ok(self.current_snapshot())
    }

    pub async fn start_adventure(
        &self,
        adventure_id: Uuid,
        session_id: Option<Uuid>,
        sink: &AdventureStartSink,
    ) -> Result<(), AdventureManagerError> {
        log::debug!("starting adventure {adventure_id}");
        self.validate_adventure_before_start(adventure_id).await?;
        let adventure = self.get_adventure(adventure_id).await?;

        let session_id = match session_id {
            Some(existing) => existing,
            None => {
                let mut conn = self.pool.begin().await.map_err(PersistenceError::from)?;
                let resolved = match get_all_sessions(&mut conn, adventure_id)
                    .await?
                    .first()
                    .copied()
                {
                    Some(existing) => existing,
                    None => {
                        let new_session = create_session(&mut conn, adventure_id).await?;
                        seed_session(&mut conn, new_session, adventure_id).await?;
                        activate_first_session_act(&mut conn, new_session).await?;
                        new_session
                    }
                };
                conn.commit().await.map_err(PersistenceError::from)?;
                resolved
            }
        };

        self.load_adventure(adventure_id, session_id).await?;
        sink(AdventureStartEvent::AdventureStarted);

        self.config.set_text_role(match adventure.solo_companion() {
            Some(_) => TextRole::Persona,
            None => TextRole::Cast,
        });
        self.engines
            .ensure(&self.config, &adventure.loras())
            .await?;
        sink(AdventureStartEvent::EnginesStarted);

        Ok(())
    }

    pub async fn save_opening(
        &self,
        adventure_id: Uuid,
        messages: &[Message],
    ) -> Result<(), AdventureManagerError> {
        let mut conn = self.pool.acquire().await.map_err(PersistenceError::from)?;

        let adventure = get_adventure(&mut conn, adventure_id).await?;
        if adventure.status != AdventureStatus::Draft {
            return Err(AdventureManagerError::NotDraft(
                adventure.status.to_string(),
            ));
        }

        let mut transaction = conn.begin().await.map_err(PersistenceError::from)?;
        delete_messages(&mut transaction, adventure_id).await?;
        insert_messages(&mut transaction, messages).await?;
        transaction.commit().await.map_err(PersistenceError::from)?;

        Ok(())
    }

    async fn validate_adventure_before_start(
        &self,
        adventure_id: Uuid,
    ) -> Result<(), AdventureManagerError> {
        let mut conn = self.pool.acquire().await.map_err(PersistenceError::from)?;

        let acts = get_acts(&mut conn, adventure_id).await?;
        if acts.is_empty() {
            return Err(AdventureManagerError::AdventureIncomplete(
                "no acts found".to_string(),
            ));
        }

        for act in acts {
            if !act.is_valid_act() {
                return Err(AdventureManagerError::AdventureIncomplete(
                    "act is incomplete".to_string(),
                ));
            }
        }

        Ok(())
    }
}

impl AdventureManager {
    pub async fn get_adventures_summaries(
        &self,
    ) -> Result<Vec<AdventureSummary>, AdventureManagerError> {
        let mut conn = self.pool.acquire().await.map_err(PersistenceError::from)?;
        Ok(get_adventure_summaries(&mut conn).await?)
    }

    pub async fn get_ongoing_adventures(
        &self,
    ) -> Result<Vec<OngoingAdventure>, AdventureManagerError> {
        let mut conn = self.pool.acquire().await.map_err(PersistenceError::from)?;
        Ok(get_ongoing_adventures(&mut conn).await?)
    }

    pub async fn get_adventure(
        &self,
        adventure_id: Uuid,
    ) -> Result<Adventure, AdventureManagerError> {
        let mut conn = self.pool.acquire().await.map_err(PersistenceError::from)?;
        Ok(get_adventure(&mut conn, adventure_id).await?)
    }

    /// Searches for an adventure by its name, case-insensitive
    pub async fn get_adventure_by_name(
        &self,
        adventure_name: &str,
    ) -> Result<Option<Adventure>, AdventureManagerError> {
        let mut conn = self.pool.acquire().await.map_err(PersistenceError::from)?;
        Ok(find_adventure_by_title(&mut conn, adventure_name).await?)
    }

    /// The authored acts, never a live session's copy.
    pub async fn get_authored_acts(
        &self,
        adventure_id: Uuid,
    ) -> Result<Vec<Act>, AdventureManagerError> {
        let mut conn = self.pool.acquire().await.map_err(PersistenceError::from)?;
        let mut acts = get_acts(&mut conn, adventure_id).await?;
        acts.sort_by_key(|act| act.ordinal);
        Ok(acts)
    }

    /// The authored scene, never a live session's copy.
    pub async fn get_authored_state(
        &self,
        adventure_id: Uuid,
    ) -> Result<Option<State>, AdventureManagerError> {
        let mut conn = self.pool.acquire().await.map_err(PersistenceError::from)?;
        Ok(get_state(&mut conn, adventure_id).await?)
    }

    /// The authored facts, never a live session's copy.
    pub async fn get_authored_facts(
        &self,
        adventure_id: Uuid,
    ) -> Result<Vec<Fact>, AdventureManagerError> {
        let mut conn = self.pool.acquire().await.map_err(PersistenceError::from)?;
        Ok(get_facts(&mut conn, adventure_id).await?)
    }

    pub async fn get_authored_messages(
        &self,
        adventure_id: Uuid,
        limit: usize,
    ) -> Result<Vec<Message>, AdventureManagerError> {
        let mut conn = self.pool.acquire().await.map_err(PersistenceError::from)?;
        Ok(fetch_last_n(&mut conn, adventure_id, limit as u16).await?)
    }

    pub async fn upsert_authored_state(&self, state: &State) -> Result<(), AdventureManagerError> {
        let mut conn = self.pool.acquire().await.map_err(PersistenceError::from)?;
        upsert_state(&mut conn, state).await?;

        match self.state.write() {
            Ok(mut guard) => {
                if guard.current_session_id.is_none()
                    && guard
                        .current_adventure
                        .as_ref()
                        .is_some_and(|adventure| adventure.id == state.adventure_id)
                {
                    guard.current_state = Some(state.clone());
                }
            }
            Err(err) => log::warn!(
                "could not update in-memory state for {}: {err}",
                state.adventure_id
            ),
        }

        Ok(())
    }

    pub async fn upsert_authored_facts(
        &self,
        adventure_id: Uuid,
        facts: &[Fact],
    ) -> Result<(), AdventureManagerError> {
        let mut conn = self.pool.acquire().await.map_err(PersistenceError::from)?;
        upsert_facts(&mut conn, adventure_id, facts).await?;

        match self.state.write() {
            Ok(mut guard) => {
                if guard.current_session_id.is_none()
                    && guard
                        .current_adventure
                        .as_ref()
                        .is_some_and(|adventure| adventure.id == adventure_id)
                {
                    guard.current_facts = facts.to_vec();
                }
            }
            Err(err) => log::warn!("could not update in-memory facts for {adventure_id}: {err}"),
        }

        Ok(())
    }

    pub fn current_adventure(&self) -> Option<Adventure> {
        self.state.read().ok()?.current_adventure.clone()
    }

    pub fn current_snapshot(&self) -> MemorySnapshot {
        match self.state.read() {
            Ok(guard) => MemorySnapshot::from_state(&guard),
            Err(_) => MemorySnapshot::default(),
        }
    }

    pub async fn get_adventure_title_variant_if_taken(
        &self,
        requested: &str,
    ) -> Result<String, AdventureManagerError> {
        let mut conn = self.pool.acquire().await.map_err(PersistenceError::from)?;
        Ok(get_adventure_title_variant_if_taken(&mut conn, requested).await?)
    }

    pub async fn persist_imported_adventure(
        &self,
        document: &Document,
        title: &str,
    ) -> Result<Uuid, AdventureManagerError> {
        let packaged = &document.adventure;
        let adventure_id = Uuid::new_v4();
        let adventure = Adventure::new(
            adventure_id,
            title.to_string(),
            packaged.headline.clone(),
            Narrator::new(
                Uuid::new_v4(),
                adventure_id,
                packaged.narrator.name.clone(),
                packaged.narrator.instructions.clone(),
            ),
            packaged.tone.clone(),
            Lore::new(Uuid::new_v4(), packaged.lore.clone()),
            AdventureStatus::Private,
            packaged.authored_at,
            chrono::Utc::now(),
        )
        .with_provenance(crate::backend::domain::adventure::Provenance {
            author: packaged.provenance.author.clone(),
            license: packaged.provenance.license.clone(),
        })
        .with_origin(AdventureOrigin::Imported);

        let mut tx = self.pool.begin().await.map_err(PersistenceError::from)?;

        insert_adventure(
            &mut *tx,
            adventure_id,
            title,
            &packaged.headline,
            &packaged.tone,
            &packaged.provenance.author,
            packaged.tags.clone(),
        )
        .await?;

        insert_default_narrator(&mut *tx, adventure.narrator.id, adventure_id).await?;
        insert_lore(&mut *tx, adventure_id, &adventure.lore).await?;

        let mut ids_by_key: HashMap<&str, Uuid> = HashMap::with_capacity(packaged.cast.len());
        for cast in &packaged.cast {
            let character = imported_character(adventure_id, cast);
            insert_character(&mut *tx, adventure_id, &character).await?;
            ids_by_key.insert(cast.key.as_str(), character.id);
        }

        // The document records no live act, so the first ordinal is the one the story opens on.
        let first_act = packaged.acts.iter().map(|act| act.ordinal).min();
        for packaged_act in &packaged.acts {
            let mut act = Act::new(
                adventure_id,
                packaged_act.ordinal,
                packaged_act.goal.clone(),
            );
            act.trigger = packaged_act.trigger.clone();
            if Some(packaged_act.ordinal) == first_act {
                act.status = ActStatus::Active;
            }

            upsert_act(&mut *tx, &act).await?;
        }

        let mut state = State::new(Uuid::new_v4(), adventure_id);
        state.day = packaged.state.day.clone();
        state.place = packaged.state.place.clone();
        state.place_description = packaged.state.place_description.clone();
        state.characters_present = packaged.state.characters_present.clone();
        state.open_threads = packaged.state.open_threads.clone();
        state.character_conditions = packaged.state.conditions.clone();
        upsert_state(&mut *tx, &state).await?;

        upsert_facts(&mut *tx, adventure_id, &packaged.facts).await?;

        let messages: Vec<Message> = packaged
            .initial_messages
            .iter()
            .map(|message| {
                let character_id = match &message.speaker {
                    DocumentSpeaker::Narrator => None,
                    DocumentSpeaker::Character { key } => ids_by_key.get(key.as_str()).copied(),
                };
                let narrator_id = match message.speaker {
                    DocumentSpeaker::Narrator => Some(adventure.narrator.id),
                    DocumentSpeaker::Character { .. } => None,
                };

                Message::new(
                    adventure_id,
                    character_id,
                    narrator_id,
                    message.text.clone(),
                    message.ooc,
                )
            })
            .collect();
        insert_messages(&mut *tx, &messages).await?;

        // Provenance, the narrator text and the lore text are not part of the inserts above.
        update_adventure(&mut *tx, &adventure).await?;

        tx.commit().await.map_err(PersistenceError::from)?;

        log::info!(
            "adventure imported: {} '{}' with {} files",
            adventure_id,
            title,
            document.files.len()
        );

        Ok(adventure_id)
    }

    pub async fn delete_adventure(&self, adventure_id: Uuid) -> Result<(), AdventureManagerError> {
        let mut tx = self.pool.begin().await.map_err(PersistenceError::from)?;
        let adventure = get_adventure(&mut *tx, adventure_id).await?;
        delete_adventure_rows(&mut *tx, adventure_id).await?;
        tx.commit().await.map_err(PersistenceError::from)?;

        {
            let mut guard = self.state.write()?;
            if guard
                .current_adventure
                .as_ref()
                .is_some_and(|current| current.id == adventure_id)
            {
                guard.current_adventure = None;
                guard.current_session_id = None;
                guard.current_act = None;
                guard.current_state = None;
                guard.current_facts.clear();
                guard.player = None;
            }
        }

        if let Err(err) = self
            .adventure_gallery
            .delete_adventure_gallery(&adventure.title)
        {
            log::warn!(
                "could not delete the gallery of '{}': {err}",
                adventure.title
            );
        }

        log::info!("adventure deleted: {adventure_id} '{}'", adventure.title);
        Ok(())
    }

    pub async fn delete_adventure_session(
        &self,
        adventure_id: Uuid,
        session_id: Uuid,
    ) -> Result<(), AdventureManagerError> {
        let mut tx = self.pool.begin().await.map_err(PersistenceError::from)?;
        delete_session(&mut *tx, adventure_id, session_id).await?;
        tx.commit().await.map_err(PersistenceError::from)?;

        let was_current = self.state.read()?.current_session_id == Some(session_id);
        if was_current {
            let mut guard = self.state.write()?;
            guard.current_adventure = None;
            guard.current_session_id = None;
            guard.current_act = None;
            guard.current_state = None;
            guard.current_facts.clear();
            guard.player = None;
        }

        log::info!("session deleted: {session_id} of adventure {adventure_id}");
        Ok(())
    }

    pub async fn reset_adventure_session(
        &self,
        adventure_id: Uuid,
        session_id: Uuid,
    ) -> Result<(), AdventureManagerError> {
        self.reset_session(adventure_id, session_id).await
    }

    /// Copies an adventure's authored content into a fresh draft under a unique
    /// title, so editing a non-draft story never changes the original.
    pub async fn duplicate_adventure(
        &self,
        adventure_id: Uuid,
    ) -> Result<Uuid, AdventureManagerError> {
        let mut tx = self.pool.begin().await.map_err(PersistenceError::from)?;
        let source = get_adventure(&mut *tx, adventure_id).await?;
        let acts = get_acts(&mut *tx, adventure_id).await?;
        let state = get_state(&mut *tx, adventure_id).await?;
        let facts = get_facts(&mut *tx, adventure_id).await?;
        let messages = fetch_since(&mut *tx, adventure_id, 0).await?;

        let title = get_adventure_title_variant_if_taken(&mut *tx, &source.title).await?;
        let author = get_username(&mut *tx).await?;
        let new_id = Uuid::new_v4();

        insert_adventure(
            &mut *tx,
            new_id,
            &title,
            &source.headline,
            &source.tone,
            &author,
            source.tags.clone(),
        )
        .await?;

        let narrator_id = Uuid::new_v4();
        insert_default_narrator(&mut *tx, narrator_id, new_id).await?;

        let lore = Lore::new(Uuid::new_v4(), source.lore.text.clone());
        insert_lore(&mut *tx, new_id, &lore).await?;

        let mut character_ids = HashMap::with_capacity(source.characters.len());
        for character in &source.characters {
            let copy_id = Uuid::new_v4();
            character_ids.insert(character.id, copy_id);

            let mut copy = character.clone();
            copy.id = copy_id;
            copy.adventure_id = new_id;
            insert_character(&mut *tx, new_id, &copy).await?;
        }

        for act in &acts {
            let mut copy = act.clone();
            copy.id = Uuid::new_v4();
            copy.adventure_id = new_id;
            copy.status = ActStatus::Unstarted;
            copy.index_line = None;
            copy.digest = None;
            copy.from_seq = 0;
            copy.to_seq = 0;
            upsert_act(&mut *tx, &copy).await?;
        }

        match state {
            Some(mut scene) => {
                scene.id = Uuid::new_v4();
                scene.adventure_id = new_id;
                upsert_state(&mut *tx, &scene).await?;
            }
            None => {
                insert_default_state(&mut *tx, Uuid::new_v4(), new_id).await?;
            }
        }
        upsert_facts(&mut *tx, new_id, &facts).await?;

        let copied_messages: Vec<Message> = messages
            .into_iter()
            .map(|message| {
                Message::new(
                    new_id,
                    message
                        .character_id
                        .and_then(|id| character_ids.get(&id).copied()),
                    message.narrator_id.map(|_| narrator_id),
                    message.text,
                    message.ooc,
                )
            })
            .collect();
        insert_messages(&mut *tx, &copied_messages).await?;

        let copied = Adventure::new(
            new_id,
            title.clone(),
            source.headline.clone(),
            Narrator::new(
                narrator_id,
                new_id,
                source.narrator.name.clone(),
                source.narrator.instructions.clone(),
            ),
            source.tone.clone(),
            lore,
            AdventureStatus::Draft,
            chrono::Utc::now(),
            chrono::Utc::now(),
        )
        .with_provenance(crate::backend::domain::adventure::Provenance {
            author,
            license: source.provenance.license.clone(),
        });
        update_adventure(&mut *tx, &copied).await?;

        tx.commit().await.map_err(PersistenceError::from)?;

        if let Err(err) = self
            .adventure_gallery
            .copy_adventure_gallery(&source.title, &title)
        {
            log::warn!(
                "could not copy the gallery of '{}' to '{}': {err}",
                source.title,
                title
            );
        }

        log::info!("adventure duplicated: {adventure_id} -> {new_id} '{title}'");
        Ok(new_id)
    }
}

fn imported_character(adventure_id: Uuid, cast: &DocumentCharacter) -> Character {
    let mut character = Character::new(
        Uuid::new_v4(),
        cast.name.clone(),
        cast.gender.clone(),
        adventure_id,
        cast.headline.clone(),
        cast.backstory.clone(),
        cast.status,
        cast.is_player,
    );

    character.lore = cast.lore.clone();
    character.loras = cast.adapters.clone();
    character.traits = cast.traits.clone();
    character.tags = cast.tags.clone();
    character.relations = cast.relations.clone();
    character.message_example = cast.message_example.clone();
    character.appearance = cast.appearance.clone();
    character.appearance_current_outfit = cast.outfit.clone();

    character
}

#[derive(Debug, Clone, Default)]
pub struct MemorySnapshot {
    pub current_adventure: Option<Adventure>,
    pub current_session_id: Option<Uuid>,
    pub current_act: Option<Act>,
    pub current_state: Option<State>,
    pub current_facts: Vec<Fact>,
    pub player: Option<Character>,
}

impl MemorySnapshot {
    fn from_state(state: &AppState) -> Self {
        Self {
            current_adventure: state.current_adventure.clone(),
            current_session_id: state.current_session_id,
            current_act: state.current_act.clone(),
            current_state: state.current_state.clone(),
            current_facts: state.current_facts.clone(),
            player: state.player.clone(),
        }
    }
}

impl AdventureManager {
    pub async fn get_all_existing_sessions(
        &self,
        adventure_id: Uuid,
    ) -> Result<Vec<Uuid>, AdventureManagerError> {
        let mut conn = self.pool.acquire().await.map_err(PersistenceError::from)?;
        Ok(get_all_sessions(&mut conn, adventure_id).await?)
    }

    /// Wipes the given session and copies the authored rows again.
    pub async fn reset_session(
        &self,
        adventure_id: Uuid,
        session_id: Uuid,
    ) -> Result<(), AdventureManagerError> {
        let mut conn = self.pool.begin().await.map_err(PersistenceError::from)?;
        prune_session(&mut conn, session_id).await?;
        seed_session(&mut conn, session_id, adventure_id).await?;
        conn.commit().await.map_err(PersistenceError::from)?;

        let is_current = {
            let guard = self.state.read()?;
            guard.current_session_id == Some(session_id)
                && guard
                    .current_adventure
                    .as_ref()
                    .is_some_and(|adventure| adventure.id == adventure_id)
        };
        if is_current {
            self.load_adventure(adventure_id, session_id).await?;
        }
        Ok(())
    }

    pub async fn get_session_acts(
        &self,
        session_id: Uuid,
    ) -> Result<Vec<Act>, AdventureManagerError> {
        let mut conn = self.pool.acquire().await.map_err(PersistenceError::from)?;
        let mut acts = get_session_acts(&mut conn, session_id).await?;
        acts.sort_by_key(|act| act.ordinal);
        Ok(acts)
    }

    pub async fn get_session_messages(
        &self,
        session_id: Uuid,
        limit: usize,
    ) -> Result<Vec<Message>, AdventureManagerError> {
        let mut conn = self.pool.acquire().await.map_err(PersistenceError::from)?;
        Ok(fetch_session_last_n(&mut conn, session_id, limit as u16).await?)
    }

    pub async fn get_session_state(
        &self,
        session_id: Uuid,
    ) -> Result<Option<State>, AdventureManagerError> {
        let mut conn = self.pool.acquire().await.map_err(PersistenceError::from)?;
        Ok(get_session_state(&mut conn, session_id).await?)
    }

    pub async fn get_session_facts(
        &self,
        session_id: Uuid,
    ) -> Result<Vec<Fact>, AdventureManagerError> {
        let mut conn = self.pool.acquire().await.map_err(PersistenceError::from)?;
        Ok(get_session_facts(&mut conn, session_id).await?)
    }

    pub async fn upsert_session_state(
        &self,
        session_id: Uuid,
        state: &State,
    ) -> Result<(), AdventureManagerError> {
        let mut conn = self.pool.acquire().await.map_err(PersistenceError::from)?;
        upsert_session_state(&mut conn, session_id, state).await?;

        match self.state.write() {
            Ok(mut guard) => {
                if guard.current_session_id == Some(session_id)
                    && guard
                        .current_adventure
                        .as_ref()
                        .is_some_and(|adventure| adventure.id == state.adventure_id)
                {
                    guard.current_state = Some(state.clone());
                }
            }
            Err(err) => log::warn!(
                "could not update in-memory state for {}: {err}",
                state.adventure_id
            ),
        }

        Ok(())
    }

    pub async fn upsert_session_facts(
        &self,
        session_id: Uuid,
        adventure_id: Uuid,
        facts: &[Fact],
    ) -> Result<(), AdventureManagerError> {
        let mut conn = self.pool.acquire().await.map_err(PersistenceError::from)?;
        upsert_session_facts(&mut conn, session_id, adventure_id, facts).await?;

        match self.state.write() {
            Ok(mut guard) => {
                if guard.current_session_id == Some(session_id)
                    && guard
                        .current_adventure
                        .as_ref()
                        .is_some_and(|adventure| adventure.id == adventure_id)
                {
                    guard.current_facts = facts.to_vec();
                }
            }
            Err(err) => log::warn!("could not update in-memory facts for {adventure_id}: {err}"),
        }

        Ok(())
    }
}
