use crate::backend::application::port::chat_port::PromptTurn;
use crate::backend::domain::memory::{ActStatus, CharacterCondition, Fact, State};
use thiserror::Error;
use uuid::Uuid;

/// One atomic fact destined for a `facts` row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DistilledFact {
    pub subject: String,
    pub fact: String,
}

impl DistilledFact {
    pub fn into_facts(facts: Vec<Self>) -> Vec<Fact> {
        facts.into_iter().map(Self::into_fact).collect()
    }

    fn into_fact(self) -> Fact {
        Fact::new(self.subject, self.fact)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DistilledState {
    pub day: String,
    pub place: String,
    pub place_description: String,
    pub characters_present: Vec<String>,
    pub open_threads: Vec<String>,
    pub character_conditions: Vec<CharacterCondition>,
}

impl DistilledState {
    /// Build the live `State`. Removing leftovers from the LLM where the player is listed among the NPCs.
    pub fn into_state(self, adventure_id: Uuid, player_name: Option<&str>) -> State {
        let characters_present = self
            .characters_present
            .into_iter()
            .filter(|name| match player_name {
                Some(player) => !name.eq_ignore_ascii_case(player),
                None => true,
            })
            .collect();

        State::new(Uuid::new_v4(), adventure_id)
            .with_character_conditions(self.character_conditions)
            .with_characters_present(characters_present)
            .with_open_threads(self.open_threads)
            .with_day(self.day)
            .with_place(self.place)
            .with_place_description(self.place_description)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DistilledMemory {
    pub facts: Vec<DistilledFact>,
    pub state: DistilledState,
    pub running_digest: String,
}

#[derive(Error, Debug)]
pub enum DistillError {
    #[error("the memory provider failed: {0}")]
    Provider(String),
}

pub trait MemoryDistillerPort: Send + Sync {
    fn distill(
        &self,
        context: &[PromptTurn],
    ) -> impl Future<Output = Result<DistilledMemory, DistillError>> + Send;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClosedActStatus {
    Resolved,
    Failed,
    Bypassed,
}

impl From<ClosedActStatus> for ActStatus {
    fn from(value: ClosedActStatus) -> Self {
        match value {
            ClosedActStatus::Resolved => ActStatus::Resolved,
            ClosedActStatus::Failed => ActStatus::Failed,
            ClosedActStatus::Bypassed => ActStatus::Bypassed,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClosedAct {
    pub index_line: String,
    pub digest: String,
    pub status: ClosedActStatus,
}

#[derive(Error, Debug)]
pub enum ClosedActError {
    #[error("the act closer failed: {0}")]
    Provider(String),
}

pub trait ActCloserPort: Send + Sync {
    fn close_act(
        &self,
        context: &[PromptTurn],
    ) -> impl Future<Output = Result<ClosedAct, ClosedActError>> + Send;
}
