use iced::widget::text_editor;
use iced::widget::{Space, column, row, text};
use iced::{Alignment, Element, Length};

use crate::backend::domain::adventure::Adventure;
use crate::ui::pages::builder::Effect;
use crate::ui::pages::builder::widgets::{
    caption, editor, field, hinted, pill, section_header, surface,
};
use crate::ui::{common, theme};

const LORE_PARAGRAPHS: usize = 2;
const LORE_HINT: &str = "Two paragraphs at most: what the world is, and what is about to \
                         go wrong. The narrator reads this every beat, so a long lore eats \
                         the room the story needs.";

#[derive(Debug, Clone)]
pub enum Message {
    TitleChanged(String),
    HeadlineChanged(String),
    NarratorChanged(String),
    ToneChanged(String),
    LoreEdited(text_editor::Action),
    SaveRequested,
    Saved(Result<Adventure, String>),
}

pub struct State {
    lore: text_editor::Content,
    changed: bool,
    ready: bool,
}

impl State {
    pub fn load(adventure: &Adventure) -> Self {
        Self {
            lore: text_editor::Content::with_text(&adventure.lore.text),
            changed: false,
            ready: saved_story_is_ready(adventure),
        }
    }

    pub fn update(&mut self, message: Message, adventure: &mut Adventure) -> Option<Effect> {
        match message {
            Message::TitleChanged(title) => {
                adventure.title = title;
                self.changed = true;
            }
            Message::HeadlineChanged(headline) => {
                adventure.headline = headline;
                self.changed = true;
            }
            Message::NarratorChanged(name) => {
                adventure.narrator.name = name;
                self.changed = true;
            }
            Message::ToneChanged(tone) => {
                adventure.tone = tone;
                self.changed = true;
            }
            Message::LoreEdited(action) => self.lore.perform(action),
            Message::SaveRequested => return Some(Effect::SaveStory),
            Message::Saved(Ok(saved)) => {
                *adventure = saved;
                self.changed = false;
                self.ready = saved_story_is_ready(adventure);
            }
            Message::Saved(Err(err)) => log::error!("could not save the story: {err}"),
        }

        None
    }

    pub fn view<'a>(&'a self, adventure: &'a Adventure) -> Element<'a, Message> {
        let saved = if self.is_dirty(adventure) {
            ("Unsaved changes", theme::AMBER)
        } else {
            ("All changes saved", theme::TEXT_MUTED)
        };

        let head = row![
            section_header(
                "The Story",
                "Title, headline, lore, narrator voice and the adventure's tone."
            ),
            text(saved.0).size(12.0).color(saved.1),
            pill(
                "Save story",
                130.0,
                self.can_save(adventure),
                Message::SaveRequested
            ),
        ]
        .spacing(16.0)
        .align_y(Alignment::Center);

        let form = column![
            column![
                caption("TITLE"),
                field(
                    adventure.title.as_str(),
                    "Name your adventure…",
                    Message::TitleChanged
                ),
            ]
            .spacing(8.0),
            column![
                caption("HEADLINE"),
                field(
                    adventure.headline.as_str(),
                    "A one-line hook…",
                    Message::HeadlineChanged
                ),
            ]
            .spacing(8.0),
            row![
                column![
                    caption("NARRATOR"),
                    field(
                        adventure.narrator.name.as_str(),
                        "Who tells the story?",
                        Message::NarratorChanged
                    ),
                ]
                .spacing(8.0)
                .width(Length::FillPortion(1)),
                column![
                    caption("TONE"),
                    field(
                        adventure.tone.as_str(),
                        "grim, whimsical, tense…",
                        Message::ToneChanged
                    ),
                ]
                .spacing(8.0)
                .width(Length::FillPortion(1)),
            ]
            .spacing(24.0),
            column![
                hinted(
                    "LORE",
                    LORE_HINT,
                    editor(&self.lore, 220.0, Message::LoreEdited),
                ),
                lore_length(&self.lore),
            ]
            .spacing(8.0)
            .height(Length::FillPortion(2)),
        ]
        .spacing(22.0)
        .height(Length::Fill)
        .width(Length::Fill);

        column![head, surface(form)]
            .spacing(20.0)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    pub fn lore_text(&self) -> String {
        self.lore.text()
    }

    pub fn is_ready(&self) -> bool {
        self.ready
    }

    pub fn can_save(&self, adventure: &Adventure) -> bool {
        self.is_dirty(adventure) && !adventure.title.trim().is_empty()
    }

    fn is_dirty(&self, adventure: &Adventure) -> bool {
        self.changed || self.lore.text() != adventure.lore.text
    }
}

fn saved_story_is_ready(adventure: &Adventure) -> bool {
    !adventure.title.trim().is_empty()
        && !adventure.headline.trim().is_empty()
        && !adventure.tone.trim().is_empty()
        && !adventure.narrator.name.trim().is_empty()
        && !adventure.lore.text.trim().is_empty()
}

fn lore_length(content: &text_editor::Content) -> Element<'_, Message> {
    let written = paragraphs(&content.text());

    if written <= LORE_PARAGRAPHS {
        return Space::new().into();
    }

    text(format!(
        "{written} paragraphs. Trim it to max of {LORE_PARAGRAPHS} if possible, since every message beat this will be read."
    ))
    .size(11.0)
    .color(theme::AMBER)
    .font(common::italic())
    .width(Length::Fill)
    .into()
}

fn paragraphs(body: &str) -> usize {
    body.lines()
        .map(str::trim)
        .fold((0, false), |(count, inside), line| match line.is_empty() {
            true => (count, false),
            false => (count + usize::from(!inside), true),
        })
        .0
}

#[cfg(test)]
mod tests {
    use super::paragraphs;

    #[test]
    fn paragraphs_count_blocks_of_text_not_lines() {
        // given a lore written as two paragraphs, with slack lines between them
        let body =
            "\nThe harbour drowned in one night.\n\n\n   \nThose who came back cannot leave.\n";

        // when
        let count = paragraphs(body);

        // then only the blocks of text count
        assert_eq!(count, 2);
        assert_eq!(paragraphs(""), 0);
        assert_eq!(paragraphs("one line"), 1);
    }
}
