use fixtures::*;
use living_voices::ai::ChatHandler;
use living_voices::backend::application::port::chat_port::{ChatPort, PromptTurn};
use living_voices::config::TextModel;

#[tokio::test]
#[ignore = "requires a running Ollama server"]
async fn character_respond_returns_a_replier_and_a_reply() {
    // The character call is schema-constrained to the one character the caller names.
    let reply = chat()
        .character_respond(&prompt(), "Mira")
        .await
        .expect("character_respond");

    assert_eq!(reply.replier, "Mira");
    assert!(
        !reply.reply.trim().is_empty(),
        "character reply carried no body"
    );
}

#[tokio::test]
#[ignore = "requires a running Ollama server"]
async fn autonomous_respond_returns_a_replier_and_a_reply() {
    // The autonomous call is schema-constrained to the candidates the caller approves,
    // so the replier can only come back as one of them.
    let candidates = ["Mira", "Kael", "NARRATOR"];
    let reply = chat()
        .autonomous_respond(&prompt(), &candidates)
        .await
        .expect("autonomous_respond");

    assert!(
        candidates.contains(&reply.replier.as_str()),
        "replier `{}` is not one of the approved candidates",
        reply.replier
    );
    assert!(
        !reply.reply.trim().is_empty(),
        "autonomous reply carried no body"
    );
}

mod fixtures {
    use super::*;

    pub(super) fn chat() -> ChatHandler {
        ChatHandler::new(crate::support::cast_config(TextModel {
            enabled: true,
            base_url: OLLAMA_URL.to_string(),
            model: CHAT_MODEL.to_string(),
            temperature: 0.5,
            request_timeout_secs: 120,
            keep_alive: "5m".to_string(),
        }))
    }
    /// A minimal roleplay prompt that ends on the player's turn, so the model has
    /// something to answer.
    pub(super) fn prompt() -> Vec<PromptTurn> {
        vec![
            PromptTurn::system(
                "You are Mira, a diver exploring a drowned city. Answer in one short line, \
                 in character.",
            ),
            PromptTurn::player("Mira, is the way ahead clear?"),
        ]
    }

    pub(super) const OLLAMA_URL: &str = "http://localhost:11434/v1";
    pub(super) const CHAT_MODEL: &str = "llama3.1:8b";
}
