use std::collections::HashMap;

use iced::widget::image;
use iced::widget::text::Wrapping;
use iced::widget::{Space, column, container, mouse_area, row, scrollable, text};
use iced::{Alignment, Element, Length};
use uuid::Uuid;

use crate::backend::domain::adventure::Adventure;
use crate::backend::domain::character::{Character, CharacterStatus};
use crate::ui::pages::chat::look::CAST_AVATAR;
use crate::ui::{common, theme};

pub const CAST_LENGTH: f32 = 330.0;

#[derive(Debug, Clone)]
pub enum Message {
    Picked(Uuid),
}

pub enum Effect {
    LoadGallery(Uuid),
}

#[derive(Default)]
pub struct State {
    selected: Option<Uuid>,
}

impl State {
    pub fn update(&mut self, message: Message) -> Option<Effect> {
        match message {
            Message::Picked(character_id) => {
                if self.selected == Some(character_id) {
                    self.selected = None;
                    return None;
                }

                self.selected = Some(character_id);
                Some(Effect::LoadGallery(character_id))
            }
        }
    }

    pub fn view<'a>(
        &self,
        adventure: &'a Adventure,
        portraits: &'a HashMap<Uuid, image::Handle>,
    ) -> Element<'a, Message> {
        let present = adventure
            .characters
            .iter()
            .filter(|character| {
                !character.is_player && character.status == CharacterStatus::Present
            })
            .count();

        let mut rows = column![].spacing(7.0).width(Length::Fill);

        for (_, character) in common::cast_order(&adventure.characters) {
            let selected = self.selected == Some(character.id);
            rows = rows.push(cast_row(character, selected, portraits.get(&character.id)));
        }

        let head = row![
            common::heading("Cast"),
            Space::new().width(Length::Fill),
            count_badge(present),
        ]
        .align_y(Alignment::Center);

        container(
            column![
                head,
                common::divider(),
                scrollable(rows).height(Length::Fill),
            ]
            .spacing(12.0)
            .height(Length::Fill),
        )
        .padding(16.0)
        .width(Length::Fixed(CAST_LENGTH))
        .height(Length::Fill)
        .style(theme::rail)
        .into()
    }
}

fn count_badge(count: usize) -> Element<'static, Message> {
    container(
        text(format!("{count} present"))
            .size(10.0)
            .color(theme::SEA)
            .font(common::semibold()),
    )
    .padding([2.0, 8.0])
    .style(theme::badge(theme::SEA))
    .into()
}

fn cast_row<'a>(
    character: &'a Character,
    selected: bool,
    portrait: Option<&'a image::Handle>,
) -> Element<'a, Message> {
    let hue = common::name_hue(character.name.as_str());
    let avatar = match portrait {
        Some(handle) => common::portrait(handle, hue, CAST_AVATAR, 0.55),
        None => common::initials(
            &common::initials_of(character.name.as_str()),
            hue,
            CAST_AVATAR,
            0.55,
        ),
    };

    let mut name = row![
        text(character.name.as_str())
            .size(15.5)
            .color(theme::hsv(hue, 0.45, 0.95))
            .font(common::semibold())
    ];

    if character.is_player {
        name = name.push(mark("You", theme::GOLD));
    }

    let name = name
        .push(common::dot(5.0, status_color(character.status)))
        .push(
            text(character.status.as_str())
                .size(11.5)
                .color(theme::TEXT_DIM),
        )
        .spacing(7.0)
        .align_y(Alignment::Center);

    let identity = column![
        name,
        text(character.headline.as_str())
            .size(14)
            .color(theme::TEXT_MUTED)
            .width(Length::Fill)
            .wrapping(Wrapping::Word),
    ]
    .spacing(4.0)
    .width(Length::Fill);

    let spine = container(Space::new().width(Length::Fixed(3.0)).height(Length::Fill)).style(
        move |_theme| {
            theme::accent(
                theme::hsv(hue, 0.45, 0.85),
                if selected { 0.95 } else { 0.0 },
            )
        },
    );

    let body = row![spine, avatar, identity]
        .spacing(10.0)
        .align_y(Alignment::Start);

    let is_player = character.is_player;
    let card = container(body)
        .padding([10.0, 12.0])
        .width(Length::Fill)
        .style(move |theme| {
            if is_player && !selected {
                crate::ui::theme::player_card(theme)
            } else {
                crate::ui::theme::cast_row(0.0, selected, hue)
            }
        });

    mouse_area(card)
        .on_press(Message::Picked(character.id))
        .into()
}

fn mark(label: &'static str, tint: iced::Color) -> Element<'static, Message> {
    container(text(label).size(9.5).color(tint).font(common::semibold()))
        .padding([2.0, 7.0])
        .style(theme::badge(tint))
        .into()
}

fn status_color(status: CharacterStatus) -> iced::Color {
    match status {
        CharacterStatus::Present => theme::SEA,
        CharacterStatus::Away => theme::AMBER,
        CharacterStatus::Unavailable => theme::TEXT_DIM,
    }
}
