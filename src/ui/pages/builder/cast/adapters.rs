use iced::widget::{button, column, container, row, text};
use iced::{Alignment, Element, Length};

use crate::backend::domain::character::Character;
use crate::backend::domain::lora::{Lora, LoraKind};
use crate::ui::pages::builder::widgets::{caption, hinted};
use crate::ui::{common, theme};

const TEXT_ADAPTER_HINT: &str = "GGUF LoRA for the chat engine: pick one of the provided voices or search a file from your desktop; it is copied into llama/loras when you save. Meant for a solo adventure (one companion): the adapter loads into the engine, so in a bigger cast it would tint every voice — the narrator included while it has no engine of its own.";
const IMAGE_ADAPTER_HINT: &str =
    "LoRA for the image model: image adapters are still in development and cannot be changed yet.";

#[derive(Debug, Clone, Default)]
pub enum AdapterChoice {
    #[default]
    Untouched,
    Cleared,
    Picked(String),
}

#[derive(Debug, Clone, Default)]
pub struct Adapters {
    pub text: AdapterChoice,
    pub image: AdapterChoice,
}

#[derive(Debug, Clone)]
pub enum Message {
    Edited {
        kind: LoraKind,
        source: String,
    },
    Search {
        kind: LoraKind,
    },
    Picked {
        kind: LoraKind,
        source: Option<String>,
    },
}

#[derive(Debug, Clone, Default)]
pub struct State {
    adapters: Adapters,
}

impl State {
    pub fn update(&mut self, message: Message) -> Option<LoraKind> {
        match message {
            Message::Edited { kind, source } => {
                let choice = if source.trim().is_empty() {
                    AdapterChoice::Cleared
                } else {
                    AdapterChoice::Picked(source)
                };
                self.set(kind, choice);
                None
            }
            Message::Search { kind } => Some(kind),
            Message::Picked { kind, source } => {
                if let Some(source) = source.filter(|source| !source.trim().is_empty()) {
                    self.set(kind, AdapterChoice::Picked(source));
                }
                None
            }
        }
    }

    fn set(&mut self, kind: LoraKind, choice: AdapterChoice) {
        match kind {
            LoraKind::Text => self.adapters.text = choice,
            LoraKind::Image => self.adapters.image = choice,
        }
    }

    pub fn reset(&mut self) {
        self.adapters = Adapters::default();
    }

    pub fn take(&mut self) -> Adapters {
        std::mem::take(&mut self.adapters)
    }

    pub fn view<'a>(
        &'a self,
        character: &'a Character,
        provided: &'a [Lora],
    ) -> Element<'a, Message> {
        container(
            column![
                common::subheading("Adapters"),
                text_adapter(character, &self.adapters.text, provided),
                common::divider(),
                image_adapter(character, &self.adapters.image),
            ]
            .spacing(16.0)
            .width(Length::Fill),
        )
        .padding(16.0)
        .width(Length::Fill)
        .style(theme::inset)
        .into()
    }
}

fn text_adapter<'a>(
    character: &'a Character,
    choice: &'a AdapterChoice,
    provided: &'a [Lora],
) -> Element<'a, Message> {
    let selected = selected_name(character, choice, LoraKind::Text);
    let chips: Vec<Element<'a, Message>> = provided
        .iter()
        .filter(|lora| lora.kind == LoraKind::Text)
        .map(|lora| {
            let is_selected = selected == Some(lora.name.as_str());
            let source = if is_selected {
                String::new()
            } else {
                lora.name.clone()
            };
            let label = lora.name.strip_suffix(".gguf").unwrap_or(&lora.name);

            button(text(label).size(11.0))
                .padding([5.0, 10.0])
                .style(theme::chip(is_selected))
                .on_press(Message::Edited {
                    kind: LoraKind::Text,
                    source,
                })
                .into()
        })
        .collect();

    let custom = selected.filter(|name| {
        !provided
            .iter()
            .any(|lora| lora.kind == LoraKind::Text && lora.name == *name)
    });

    let mut choose = row![
        button(text("Search from desktop…").size(12.0))
            .padding([7.0, 12.0])
            .style(theme::back_button)
            .on_press(Message::Search {
                kind: LoraKind::Text
            })
    ]
    .spacing(10.0)
    .align_y(Alignment::Center);

    if let Some(name) = custom {
        let file = std::path::Path::new(name)
            .file_name()
            .and_then(|file| file.to_str())
            .unwrap_or(name);
        choose = choose
            .push(
                text(format!("Selected: {file}"))
                    .size(11.0)
                    .color(theme::TEXT_MUTED),
            )
            .push(
                button(text("Clear").size(11.0))
                    .padding([5.0, 10.0])
                    .style(theme::back_button)
                    .on_press(Message::Edited {
                        kind: LoraKind::Text,
                        source: String::new(),
                    }),
            );
    }

    let mut content = column![].spacing(10.0).width(Length::Fill);
    if !chips.is_empty() {
        content = content
            .push(caption("PROVIDED VOICE ADAPTERS"))
            .push(row(chips).spacing(8.0).wrap());
    }
    content = content.push(choose);

    hinted("TEXT ADAPTER", TEXT_ADAPTER_HINT, content.into())
}

fn image_adapter<'a>(character: &'a Character, choice: &'a AdapterChoice) -> Element<'a, Message> {
    let label = selected_name(character, choice, LoraKind::Image)
        .map(|name| format!("Current: {name}"))
        .unwrap_or_else(|| "In development — coming soon".to_string());

    hinted(
        "IMAGE ADAPTER",
        IMAGE_ADAPTER_HINT,
        column![
            caption("IN DEVELOPMENT"),
            container(text(label).size(13.5).color(theme::TEXT_DIM))
                .padding([10.0, 14.0])
                .width(Length::Fill)
                .style(theme::inset),
        ]
        .spacing(8.0)
        .width(Length::Fill)
        .into(),
    )
}

fn selected_name<'a>(
    character: &'a Character,
    choice: &'a AdapterChoice,
    kind: LoraKind,
) -> Option<&'a str> {
    match choice {
        AdapterChoice::Picked(source) => Some(source.as_str()),
        AdapterChoice::Cleared => None,
        AdapterChoice::Untouched => character
            .loras
            .iter()
            .find(|lora| lora.kind == kind)
            .map(|lora| lora.name.as_str()),
    }
}
