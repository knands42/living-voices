use std::fmt::Display;

use chrono::{DateTime, Utc};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ActStatus {
    #[default]
    Unstarted,
    Active,
    Resolved,
    Failed,
    Bypassed,
}

impl ActStatus {
    pub const ALL: [ActStatus; 5] = [
        ActStatus::Unstarted,
        ActStatus::Active,
        ActStatus::Resolved,
        ActStatus::Failed,
        ActStatus::Bypassed,
    ];

    pub fn from_str(s: &str) -> Option<ActStatus> {
        match s {
            "unstarted" => Some(ActStatus::Unstarted),
            "active" => Some(ActStatus::Active),
            "resolved" => Some(ActStatus::Resolved),
            "failed" => Some(ActStatus::Failed),
            "bypassed" => Some(ActStatus::Bypassed),
            _ => None,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            ActStatus::Unstarted => "unstarted",
            ActStatus::Active => "active",
            ActStatus::Resolved => "resolved",
            ActStatus::Failed => "failed",
            ActStatus::Bypassed => "bypassed",
        }
    }
}

impl Display for ActStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            ActStatus::Unstarted => "unstarted",
            ActStatus::Active => "active",
            ActStatus::Resolved => "resolved",
            ActStatus::Failed => "failed",
            ActStatus::Bypassed => "bypassed",
        })
    }
}

/// A story movement: the only story unit, lasting roughly 200-600 messages.
#[derive(Clone, Debug)]
pub struct Act {
    pub id: Uuid,
    pub adventure_id: Uuid,
    pub ordinal: u16,
    pub goal: String,
    pub trigger: Option<String>,
    pub status: ActStatus,
    pub index_line: Option<String>,
    pub digest: Option<String>,
    pub running_digest: Option<String>,
    /// the last message seq folded into `running_digest`.
    pub digested_up_to_seq: u16,
    pub from_seq: u16,
    pub to_seq: u16,
    /// the most recent act_closure score (0-5) the autonomous model judged.
    pub last_closure_score: u16,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl Act {
    pub const DEFAULT_ACT_GOAL: &str = "PENDING GOAL";
    pub fn new(adventure_id: Uuid, ordinal: u16, goal: impl Into<String>) -> Self {
        let now = Utc::now();
        Self {
            id: Uuid::new_v4(),
            adventure_id,
            ordinal,
            goal: goal.into(),
            trigger: None,
            status: ActStatus::default(),
            index_line: None,
            digest: None,
            running_digest: None,
            digested_up_to_seq: 0,
            from_seq: 0,
            to_seq: 0,
            last_closure_score: 0,
            created_at: now,
            updated_at: now,
        }
    }

    pub fn is_valid_act(&self) -> bool {
        !self.goal.is_empty() && self.goal != Self::DEFAULT_ACT_GOAL
    }

    pub fn with_trigger(mut self, trigger: impl Into<String>) -> Self {
        self.trigger = Some(trigger.into());
        self
    }

    pub fn with_status(mut self, status: ActStatus) -> Self {
        self.status = status;
        self
    }

    pub fn close(
        &mut self,
        index_line: impl Into<String>,
        digest: impl Into<String>,
        status: ActStatus,
        from_seq: u16,
        to_seq: u16,
    ) {
        self.index_line = Some(index_line.into());
        self.digest = Some(digest.into());
        self.status = status;
        self.from_seq = from_seq;
        self.to_seq = to_seq;
    }

    pub fn render_index(&self) -> String {
        match &self.index_line {
            Some(line) => format!(
                "Act {}\ngoal: {}\nstatus: {}\nsummary: {}",
                self.ordinal, self.goal, self.status, line
            ),
            None => format!(
                "Act {}\ngoal: {}\nstatus: {}",
                self.ordinal, self.goal, self.status
            ),
        }
    }

    pub fn render_running_digest(&self) -> String {
        self.running_digest.clone().unwrap_or_default()
    }

    pub fn render_digest_entry(&self) -> String {
        match &self.digest {
            Some(digest) => format!(
                "Act {}\ngoal: {}\nstatus: {}\ndigest: {}",
                self.ordinal, self.goal, self.status, digest
            ),
            None => format!(
                "Act {}\ngoal: {}\nstatus: {}",
                self.ordinal, self.goal, self.status
            ),
        }
    }

    pub fn render_index_line(&self) -> String {
        match &self.index_line {
            Some(line) => line.clone(),
            None => format!("Act {} — {} ({})", self.ordinal, self.goal, self.status),
        }
    }

    pub fn render_digest(acts: &[&Act]) -> String {
        acts.iter()
            .filter(|act| act.digest.is_some())
            .map(|act| act.render_digest_entry())
            .collect::<Vec<_>>()
            .join("\n")
    }
}
