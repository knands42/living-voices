use crate::backend::application::port::chat_port::{PromptTurn, Role as RolePort};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    System,
    User,
    Assistant,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: Role,
    pub content: String,
}

impl ChatMessage {
    pub fn system(content: impl Into<String>) -> Self {
        Self::new(Role::System, content)
    }

    pub fn user(content: impl Into<String>) -> Self {
        Self::new(Role::User, content)
    }

    pub fn assistant(content: impl Into<String>) -> Self {
        Self::new(Role::Assistant, content)
    }

    fn new(role: Role, content: impl Into<String>) -> Self {
        Self {
            role,
            content: content.into(),
        }
    }
}

impl From<PromptTurn> for ChatMessage {
    fn from(value: PromptTurn) -> Self {
        match value.role {
            RolePort::System => ChatMessage::system(value.text.as_str()),
            RolePort::User => ChatMessage::user(value.text.as_str()),
            RolePort::Assistant => ChatMessage::assistant(value.text.as_str()),
        }
    }
}
