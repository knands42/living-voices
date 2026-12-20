use std::future::Future;

use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    System,
    User,
    Assistant,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PromptTurn {
    pub role: Role,
    pub text: String,
}

impl PromptTurn {
    pub fn system(text: impl Into<String>) -> Self {
        Self::new(Role::System, text)
    }

    pub fn player(text: impl Into<String>) -> Self {
        Self::new(Role::User, text)
    }

    pub fn cast(text: impl Into<String>) -> Self {
        Self::new(Role::Assistant, text)
    }

    fn new(speaker: Role, text: impl Into<String>) -> Self {
        Self {
            role: speaker,
            text: text.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatReply {
    pub replier: String,
    pub reply: String,
    pub act_closure: Option<u8>,
}

#[derive(Error, Debug)]
pub enum ChatResponseError {
    #[error("the chat provider failed: {0}")]
    Provider(String),
}

pub trait ChatPort: Send + Sync {
    fn character_respond(
        &self,
        context: &[PromptTurn],
        replier: &str,
    ) -> impl Future<Output = Result<ChatReply, ChatResponseError>> + Send;

    fn autonomous_respond(
        &self,
        context: &[PromptTurn],
        repliers: &[&str],
    ) -> impl Future<Output = Result<ChatReply, ChatResponseError>> + Send;

    /// One NPC-to-NPC follow-up beat
    fn follow_up_respond(
        &self,
        context: &[PromptTurn],
        replier: &str,
    ) -> impl Future<Output = Result<ChatReply, ChatResponseError>> + Send;
}

pub trait NarratorPort: Send + Sync {
    fn narrator_respond(
        &self,
        context: &[PromptTurn],
    ) -> impl Future<Output = Result<String, ChatResponseError>> + Send;

    fn narrator_chat_respond(
        &self,
        context: &[PromptTurn],
    ) -> impl Future<Output = Result<ChatReply, ChatResponseError>> + Send;
}

pub trait PromptPort: Send + Sync {
    fn handle_prompt(
        &self,
        context: &[PromptTurn],
    ) -> impl Future<Output = Result<String, ChatResponseError>> + Send;
}
