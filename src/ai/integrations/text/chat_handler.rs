use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::ai::integrations::text::open_api_client::{
    JsonSchema, OpenAiCompatibleClient, ResponseFormat,
};
use crate::ai::types::ChatMessage;
use crate::backend::application::port::chat_port::{
    ChatPort, ChatReply, ChatResponseError, PromptPort, PromptTurn,
};
use crate::config::{ConfigHandle, TextModel};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ChatHandler {
    #[serde(skip)]
    config: ConfigHandle,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatCompletion {
    pub replier: String,
    pub reply: String,
    #[serde(default)]
    pub act_closure: Option<u8>,
}

impl ChatCompletion {
    pub fn from_reply(raw: &str) -> Result<Self, ChatResponseError> {
        serde_json::from_str(raw).map_err(|e| ChatResponseError::Provider(e.to_string()))
    }
}

pub fn chat_reply_schema(repliers: &[&str]) -> JsonSchema {
    JsonSchema {
        name: "chat_reply".to_string(),
        schema: json!({
            "type": "object",
            "properties": {
                "replier": replier_property(repliers),
                "reply": { "type": "string" },
                "act_closure": { "type": ["integer", "null"], "minimum": 0, "maximum": 5 }
            },
            "required": ["replier", "reply", "act_closure"],
            "additionalProperties": false
        }),
    }
}

pub fn character_reply_schema(repliers: &[&str]) -> JsonSchema {
    JsonSchema {
        name: "character_reply".to_string(),
        schema: json!({
            "type": "object",
            "properties": {
                "replier": replier_property(repliers),
                "reply": { "type": "string" }
            },
            "required": ["replier", "reply"],
            "additionalProperties": false
        }),
    }
}

/// The grammar only lets the model name a voice the caller already approved.
fn replier_property(repliers: &[&str]) -> serde_json::Value {
    if repliers.is_empty() {
        return json!({ "type": "string" });
    }

    json!({ "type": "string", "enum": repliers })
}

impl ChatHandler {
    fn config(&self) -> TextModel {
        self.config.text()
    }

    pub fn new(config: ConfigHandle) -> Self {
        Self { config }
    }

    fn client(&self) -> Result<OpenAiCompatibleClient, ChatResponseError> {
        OpenAiCompatibleClient::with_timeout(
            &self.config().base_url,
            std::time::Duration::from_secs(self.config().request_timeout_secs as u64),
        )
        .map_err(|e| ChatResponseError::Provider(e.to_string()))
    }
}

impl ChatPort for ChatHandler {
    async fn character_respond(
        &self,
        context: &[PromptTurn],
        replier: &str,
    ) -> Result<ChatReply, ChatResponseError> {
        let client = self.client()?;
        let prompt = context
            .iter()
            .cloned()
            .map(ChatMessage::from)
            .collect::<Vec<ChatMessage>>();

        let format = ResponseFormat::JsonSchema {
            json_schema: &character_reply_schema(&[replier]),
        };

        let raw = client
            .send(
                self.config().model.as_str(),
                &prompt,
                self.config().temperature,
                Some(format),
                super::keep_alive(&self.config()),
            )
            .await
            .map_err(|e| ChatResponseError::Provider(e.to_string()))?;

        let completion = ChatCompletion::from_reply(&raw)?;

        Ok(ChatReply {
            replier: completion.replier,
            reply: completion.reply,
            act_closure: None,
        })
    }

    async fn autonomous_respond(
        &self,
        context: &[PromptTurn],
        repliers: &[&str],
    ) -> Result<ChatReply, ChatResponseError> {
        let client = self.client()?;
        let prompt = context
            .iter()
            .cloned()
            .map(ChatMessage::from)
            .collect::<Vec<ChatMessage>>();

        let format = ResponseFormat::JsonSchema {
            json_schema: &chat_reply_schema(repliers),
        };

        let raw = client
            .send(
                self.config().model.as_str(),
                &prompt,
                self.config().temperature,
                Some(format),
                super::keep_alive(&self.config()),
            )
            .await
            .map_err(|e| ChatResponseError::Provider(e.to_string()))?;

        let completion = ChatCompletion::from_reply(&raw)?;

        Ok(ChatReply {
            replier: completion.replier,
            reply: completion.reply,
            act_closure: completion.act_closure,
        })
    }

    async fn follow_up_respond(
        &self,
        context: &[PromptTurn],
        replier: &str,
    ) -> Result<ChatReply, ChatResponseError> {
        let client = self.client()?;
        let prompt = context
            .iter()
            .cloned()
            .map(ChatMessage::from)
            .collect::<Vec<ChatMessage>>();

        let format = ResponseFormat::JsonSchema {
            json_schema: &character_reply_schema(&[replier]),
        };

        let raw = client
            .send(
                self.config().model.as_str(),
                &prompt,
                self.config().temperature,
                Some(format),
                super::keep_alive(&self.config()),
            )
            .await
            .map_err(|e| ChatResponseError::Provider(e.to_string()))?;

        let completion = ChatCompletion::from_reply(&raw)?;

        Ok(ChatReply {
            replier: completion.replier,
            reply: completion.reply,
            act_closure: None,
        })
    }
}

impl PromptPort for ChatHandler {
    async fn handle_prompt(&self, context: &[PromptTurn]) -> Result<String, ChatResponseError> {
        let client = self.client()?;
        let prompt = context
            .iter()
            .cloned()
            .map(ChatMessage::from)
            .collect::<Vec<ChatMessage>>();

        client
            .send(
                self.config().model.as_str(),
                &prompt,
                self.config().temperature,
                None,
                super::keep_alive(&self.config()),
            )
            .await
            .map_err(|e| ChatResponseError::Provider(e.to_string()))
    }
}
