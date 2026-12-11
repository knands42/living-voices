use std::collections::HashMap;
use std::time::Instant;

use iced::animation::Animation;
use iced::widget::image;
use iced::widget::operation::{AbsoluteOffset, scroll_to};
use iced::widget::text::Wrapping;
use iced::widget::{Space, button, column, container, mouse_area, row, scrollable, text};
use iced::{Alignment, Element, Length, Task};
use uuid::Uuid;

use crate::backend::domain::adventure::Adventure;
use crate::backend::domain::character::{Character, CharacterStatus};
use crate::ui::pages::chat::look::CAST_AVATAR;
use crate::ui::{common, theme};

pub const CAST_LENGTH: f32 = 335.0;

const CAST_PADDING: f32 = 16.0;
const CAST_PANE: f32 = CAST_LENGTH - CAST_PADDING * 2.0;
const CAST_SCROLL_ID: &str = "cast-slide";

#[derive(Debug, Clone)]
pub enum Message {
    Picked(Uuid),
    Back,
}

pub struct State {
    selected: Option<Uuid>,
    slide: Animation<bool>,
    moving: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            selected: None,
            slide: Animation::new(false).quick(),
            moving: false,
        }
    }
}

impl State {
    pub fn select(&mut self, character_id: Uuid) {
        self.selected = Some(character_id);
    }

    pub fn update(&mut self, message: Message) -> Option<Task<Message>> {
        match message {
            Message::Picked(character_id) => {
                self.selected = Some(character_id);
                let now = Instant::now();
                self.slide.go_mut(true, now);
                self.moving = true;
                Some(self.slide_to(now))
            }
            Message::Back => {
                self.selected = None;
                let now = Instant::now();
                self.slide.go_mut(false, now);
                self.moving = true;
                Some(self.slide_to(now))
            }
        }
    }

    pub fn tick(&mut self, now: Instant) -> Option<Task<Message>> {
        if !self.moving {
            return None;
        }

        let task = self.slide_to(now);
        if !self.slide.is_animating(now) {
            self.moving = false;
        }

        Some(task)
    }

    pub fn is_animating(&self) -> bool {
        self.moving
    }

    fn slide_to(&self, now: Instant) -> Task<Message> {
        let offset = self.slide.interpolate(0.0, CAST_PANE, now);
        scroll_to(
            CAST_SCROLL_ID,
            AbsoluteOffset {
                x: Some(offset),
                y: None,
            },
        )
    }

    pub fn view<'a>(
        &self,
        adventure: &'a Adventure,
        portraits: &'a HashMap<Uuid, image::Handle>,
    ) -> Element<'a, Message> {
        let cast = self.cast_pane(adventure, portraits);
        let preview = preview_pane();

        container(
            scrollable(
                row![cast, preview]
                    .width(Length::Fixed(CAST_PANE * 2.0))
                    .height(Length::Fill),
            )
            .direction(scrollable::Direction::Horizontal(
                scrollable::Scrollbar::hidden(),
            ))
            .id(CAST_SCROLL_ID)
            .width(Length::Fill)
            .height(Length::Fill),
        )
        .padding(CAST_PADDING)
        .width(Length::Fixed(CAST_LENGTH))
        .height(Length::Fill)
        .style(theme::rail)
        .into()
    }

    fn cast_pane<'a>(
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
        .width(Length::Fixed(CAST_PANE))
        .height(Length::Fill)
        .into()
    }
}

fn preview_pane() -> Element<'static, Message> {
    let head = row![
        button(text("←").size(13.0))
            .padding([6.0, 10.0])
            .style(theme::back_button)
            .on_press(Message::Back),
        text("Character")
            .size(15.0)
            .color(theme::GOLD)
            .font(common::semibold()),
        Space::new().width(Length::Fill),
    ]
    .spacing(8.0)
    .align_y(Alignment::Center);

    let placeholder = container(
        text("The character preview will live here.")
            .size(12.0)
            .color(theme::TEXT_DIM)
            .font(common::italic())
            .width(Length::Fill)
            .align_x(Alignment::Center),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .align_x(Alignment::Center)
    .align_y(Alignment::Center);

    container(
        column![head, common::divider(), placeholder]
            .spacing(12.0)
            .height(Length::Fill),
    )
    .width(Length::Fixed(CAST_PANE))
    .height(Length::Fill)
    .into()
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
