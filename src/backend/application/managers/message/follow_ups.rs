use crate::backend::application::context::ContextBuilder;
use crate::backend::application::message_manager::{TurnEvent, TurnSink};
use crate::backend::application::port::chat_port::{ChatPort, NarratorPort};
use crate::backend::application::port::memory_port::{ActCloserPort, MemoryDistillerPort};
use crate::backend::domain::message::Message;
use uuid::Uuid;

use super::message_manager::{MessageManager, MessageManagerError};

impl<
    CHAT: ChatPort,
    NARRATOR: NarratorPort,
    MEMORY: MemoryDistillerPort + Clone + 'static,
    ACT: ActCloserPort + Clone + 'static,
> MessageManager<CHAT, NARRATOR, MEMORY, ACT>
{
    pub(super) async fn run_follow_ups(
        &self,
        adventure_id: Uuid,
        session_id: Uuid,
        mut last_message: Message,
        sink: &TurnSink,
    ) -> Result<(), MessageManagerError> {
        let mut steps_taken = 0;

        loop {
            let input = self.gather_data(adventure_id, session_id).await?;
            let candidates = input.adventure.active_characters(&input.present_names);

            if !self.director.should_a_conversation_follow_up(
                &candidates,
                steps_taken,
                &last_message,
            ) {
                return Ok(());
            }

            let previous_speaker = input.adventure.speaker_name(&last_message);
            let Some(replier) = self
                .director
                .pick_follow_up_speaker(&candidates, previous_speaker)
            else {
                log::debug!("no other present cast member to follow up");
                return Ok(());
            };

            let data = self.load_context(session_id).await?;
            let prompt = ContextBuilder::build_follow_up_prompt(
                &input.adventure,
                &data,
                &input.uncovered_messages,
                &replier.name,
            );
            let reply = self
                .chat_handler
                .follow_up_respond(&prompt, &replier.name)
                .await?;

            let Some(message) = input
                .adventure
                .message_from_reply(&reply.replier, &reply.reply)
            else {
                log::debug!(
                    "follow-up from {} had no body; stopping the follow-ups",
                    reply.replier
                );
                return Ok(());
            };
            let stored_message = self.create_message(session_id, message).await?;
            log::info!(
                "follow-up from {}",
                input.adventure.speaker_name(&stored_message)
            );
            sink(TurnEvent::Beat(stored_message.clone()));

            last_message = stored_message;
            steps_taken += 1;
        }
    }
}
