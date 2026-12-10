use crate::backend::domain::character::Character;
use crate::backend::domain::message::Message;
use crate::config::DirectorSettings;

/// Decides who answers a player's turn, with no model call.
#[derive(Clone, Debug)]
pub struct Director {
    director_settings: DirectorSettings,
}

impl Director {
    const FOLLOW_UP_CHANCE_AFTER_NARRATION: f32 = 0.80;

    pub fn new(director_settings: DirectorSettings) -> Self {
        Self { director_settings }
    }
    pub fn should_narrator_speak(
        &self,
        candidates: &[&Character],
        is_ooc: bool,
        messages_since_narration: Option<u8>,
    ) -> bool {
        // No cast to speak => narrator by necessity.
        if candidates.is_empty() {
            return true;
        }

        if !self.narrator_gap_met(messages_since_narration) {
            return false;
        }

        let roll = rand::random::<f32>();
        // If the incoming message is OOC, the narrator has a chance to speak.
        if is_ooc {
            return roll < self.director_settings.narrator_change_if_ooc;
        }

        roll < self.narrator_chance(messages_since_narration.unwrap_or(u8::MAX))
    }

    pub fn narrator_gap_met(&self, messages_since_narration: Option<u8>) -> bool {
        !messages_since_narration
            .is_some_and(|since| since < self.director_settings.narrator_min_gap)
    }

    pub fn pick_character<'a>(&self, candidates: &'a [&Character]) -> Option<&'a Character> {
        if candidates.is_empty() {
            return None;
        }

        if candidates.len() == 1 {
            return Some(candidates[0]);
        }

        let roll = rand::random::<f32>();
        if roll < self.director_settings.targeted_pick_chance {
            let pick = rand::random_range(0..candidates.len());
            Some(candidates[pick])
        } else {
            None
        }

        // TODO: pick among multiple candidates without targets (CPU embedding)
    }

    pub fn pick_follow_up_speaker<'a>(
        &self,
        candidates: &[&'a Character],
        previous_speaker: &str,
    ) -> Option<&'a Character> {
        let others: Vec<&'a Character> = candidates
            .iter()
            .copied()
            .filter(|character| character.name != previous_speaker)
            .collect();

        if others.is_empty() {
            return None;
        }

        Some(others[rand::random_range(0..others.len())])
    }

    pub fn should_a_conversation_follow_up(
        &self,
        candidates: &[&Character],
        steps_taken: u8,
        last_message: &Message,
    ) -> bool {
        if candidates.len() < 2 {
            log::debug!("Not enough candidates to follow up");
            return false;
        }

        if steps_taken >= self.director_settings.follow_up_max_chain {
            log::debug!("Max follow up chain reached");
            return false;
        }

        let rand = rand::random::<f32>();
        if last_message.narrator_id.is_some() {
            let chance = rand < Self::FOLLOW_UP_CHANCE_AFTER_NARRATION;
            if !chance {
                log::debug!("Follow up chance after narration failed");
            }
            return chance;
        }

        let chance = self.director_settings.follow_up_chance / (steps_taken as f32 + 1.0);
        rand < chance
    }

    pub fn should_request_pacing_prompt(&self, messages_in_act: u16) -> bool {
        messages_in_act >= self.director_settings.act_max_messages / 3
    }

    pub fn should_request_closure_prompt(&self, messages_in_act: u16) -> bool {
        messages_in_act >= self.director_settings.act_max_messages / 3 * 2
    }

    pub fn get_max_act_messages(&self) -> u16 {
        self.director_settings.act_max_messages
    }

    fn narrator_chance(&self, messages_since_narration: u8) -> f32 {
        let (min, max) = self
            .director_settings
            .narrator_pick_chance_after_message_threshold_range
            .normalized();
        if messages_since_narration < min {
            return 0.0;
        }
        if messages_since_narration >= max {
            return 1.0;
        }

        let span = (max - min) as f32;
        (messages_since_narration - min) as f32 / span
    }
}
