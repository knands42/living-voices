use std::time::Instant;

use iced::animation::Animation;
use iced::widget::image;
use iced::widget::operation::{AbsoluteOffset, scroll_to};
use iced::widget::text::Wrapping;
use iced::widget::{Space, button, column, container, mouse_area, row, scrollable, text};
use iced::{Alignment, ContentFit, Element, Length, Task};

use crate::backend::domain::character::{Character, CharacterStatus};
use crate::ui::pages::chat::look::CAST_AVATAR;
use crate::ui::pages::chat::{Message, OngoingAdventure};
use crate::ui::{common, theme};

pub const CAST_LENGTH: f32 = 335.0;

const CAST_PADDING: f32 = 16.0;
const CAST_PANE: f32 = CAST_LENGTH - CAST_PADDING * 2.0;
const CAST_SCROLL_ID: &str = "cast-slide";
const PORTRAIT_HEIGHT: f32 = 240.0;
const GALLERY_COLUMNS: usize = 2;
const GALLERY_VISIBLE: usize = 4;
const GALLERY_THUMB_HEIGHT: f32 = 92.0;
const GALLERY_GAP: f32 = 6.0;

pub struct Slide {
    open: Animation<bool>,
    moving: bool,
}

impl Default for Slide {
    fn default() -> Self {
        Self {
            open: Animation::new(false).quick(),
            moving: false,
        }
    }
}

impl Slide {
    pub fn open(&mut self, now: Instant) {
        self.open.go_mut(true, now);
        self.moving = true;
    }

    pub fn close(&mut self, now: Instant) {
        self.open.go_mut(false, now);
        self.moving = true;
    }

    pub fn advance(&mut self, now: Instant) {
        if !self.open.is_animating(now) {
            self.moving = false;
        }
    }

    pub fn offset(&self, now: Instant) -> f32 {
        self.open.interpolate(0.0, CAST_PANE, now)
    }

    pub fn is_moving(&self) -> bool {
        self.moving
    }

    pub fn is_open(&self) -> bool {
        self.open.value()
    }
}

pub fn slide_to(offset: f32) -> Task<Message> {
    scroll_to(
        CAST_SCROLL_ID,
        AbsoluteOffset {
            x: Some(offset),
            y: None,
        },
    )
}

pub fn view<'a>(scene: &'a OngoingAdventure) -> Element<'a, Message> {
    let preview = preview_pane(scene);

    container(
        scrollable(
            row![cast_pane(scene), preview]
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

fn cast_pane<'a>(scene: &'a OngoingAdventure) -> Element<'a, Message> {
    let adventure = &scene.adventure;
    let present = adventure
        .characters
        .iter()
        .filter(|character| !character.is_player && character.status == CharacterStatus::Present)
        .count();

    let mut rows = column![].spacing(7.0).width(Length::Fill);

    for (_, character) in common::cast_order(&adventure.characters) {
        let selected = scene.cast_selected == Some(character.id);
        rows = rows.push(cast_row(
            character,
            selected,
            scene.portraits.get(&character.id),
        ));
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
            common::scroll_body(rows).height(Length::Fill),
        ]
        .spacing(12.0)
        .height(Length::Fill),
    )
    .width(Length::Fixed(CAST_PANE))
    .height(Length::Fill)
    .into()
}

fn preview_pane(scene: &OngoingAdventure) -> Element<'_, Message> {
    let selected = scene.cast_selected.and_then(|id| {
        scene
            .adventure
            .characters
            .iter()
            .find(|character| character.id == id)
    });

    let body = match selected {
        Some(character) => character_page(
            character,
            scene.portraits.get(&character.id),
            scene
                .galleries
                .get(&character.id)
                .map(Vec::as_slice)
                .unwrap_or(&[]),
        ),
        None => placeholder(),
    };

    container(
        column![
            preview_head(),
            common::divider(),
            common::scroll_body(container(body).width(Length::Fill)).height(Length::Fill),
        ]
        .spacing(12.0)
        .height(Length::Fill),
    )
    .width(Length::Fixed(CAST_PANE))
    .height(Length::Fill)
    .into()
}

fn preview_head() -> Element<'static, Message> {
    row![
        button(text("←").size(14.0))
            .padding([6.0, 10.0])
            .style(theme::back_button)
            .on_press(Message::CastPreviewClosed),
        text("Character")
            .size(16.0)
            .color(theme::GOLD)
            .font(common::semibold()),
        Space::new().width(Length::Fill),
    ]
    .spacing(8.0)
    .align_y(Alignment::Center)
    .into()
}

fn placeholder() -> Element<'static, Message> {
    container(
        text("Pick a character to read their page.")
            .size(13.0)
            .color(theme::TEXT_DIM)
            .font(common::italic())
            .width(Length::Fill)
            .align_x(Alignment::Center),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .align_x(Alignment::Center)
    .align_y(Alignment::Center)
    .into()
}

fn character_page<'a>(
    character: &'a Character,
    portrait: Option<&'a image::Handle>,
    gallery: &'a [image::Handle],
) -> Element<'a, Message> {
    let hue = common::name_hue(character.name.as_str());
    let art: Element<'a, Message> = match portrait {
        Some(handle) => mouse_area(
            container(
                image(handle.clone())
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .content_fit(ContentFit::Cover)
                    .border_radius(12),
            )
            .width(Length::Fill)
            .height(Length::Fixed(PORTRAIT_HEIGHT)),
        )
        .on_press(Message::PortraitOpened(character.id))
        .into(),
        None => container(common::initials(
            &common::initials_of(character.name.as_str()),
            hue,
            PORTRAIT_HEIGHT * 0.36,
            0.55,
        ))
        .width(Length::Fill)
        .height(Length::Fixed(PORTRAIT_HEIGHT))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(theme::cover(hue))
        .into(),
    };

    let mut name = row![
        text(character.name.as_str())
            .size(22.0)
            .color(theme::hsv(hue, 0.45, 0.95))
            .font(common::brand())
    ];

    if character.is_player {
        name = name.push(mark("You", theme::GOLD));
    }

    let gender = character.gender.trim();
    if !gender.is_empty() {
        name = name
            .push(Space::new().width(Length::Fill))
            .push(mark(gender, theme::TEXT_MUTED));
    }

    let name = name
        .spacing(7.0)
        .align_y(Alignment::Center)
        .width(Length::Fill);

    let mut story = column![
        art,
        name,
        text(character.headline.as_str())
            .size(14.5)
            .color(theme::TEXT_MUTED)
            .width(Length::Fill)
            .wrapping(Wrapping::Word),
    ]
    .spacing(9.0)
    .width(Length::Fill);

    if !character.backstory.trim().is_empty() {
        story = story.push(
            text(character.backstory.as_str())
                .size(14)
                .color(theme::TEXT_LIGHT)
                .width(Length::Fill)
                .wrapping(Wrapping::Word),
        );
    }

    story
        .push(section_divider())
        .push(gallery_section(gallery, character.id))
        .push(section_divider())
        .push(metadata(character))
        .into()
}

fn section_divider() -> Element<'static, Message> {
    container(common::divider()).padding([8.0, 0.0]).into()
}

fn gallery_section<'a>(
    images: &'a [image::Handle],
    character_id: uuid::Uuid,
) -> Element<'a, Message> {
    let body: Element<'a, Message> = if images.is_empty() {
        container(
            text("No images generated yet.")
                .size(13.0)
                .color(theme::TEXT_DIM)
                .font(common::italic())
                .width(Length::Fill)
                .align_x(Alignment::Center),
        )
        .padding([16.0, 12.0])
        .width(Length::Fill)
        .style(theme::inset)
        .into()
    } else {
        let has_more = images.len() > GALLERY_VISIBLE;
        let shown = images.len().min(GALLERY_VISIBLE);

        let mut grid = column![].spacing(GALLERY_GAP).width(Length::Fill);
        let mut index = 0;

        while index < shown {
            let mut line = row![].spacing(GALLERY_GAP).width(Length::Fill);

            for _ in 0..GALLERY_COLUMNS {
                if index < shown {
                    let faded = has_more && index == GALLERY_VISIBLE - 1;
                    line = line.push(gallery_thumb(&images[index], faded, character_id, index));
                    index += 1;
                } else {
                    line = line.push(Space::new().width(Length::FillPortion(1)));
                }
            }

            grid = grid.push(line);
        }

        grid.into()
    };

    column![section_label("Gallery"), body]
        .spacing(8.0)
        .width(Length::Fill)
        .into()
}

fn gallery_thumb(
    handle: &image::Handle,
    faded: bool,
    character_id: uuid::Uuid,
    index: usize,
) -> Element<'_, Message> {
    mouse_area(
        container(
            image(handle.clone())
                .width(Length::Fill)
                .height(Length::Fill)
                .content_fit(ContentFit::Cover)
                .border_radius(8)
                .opacity(if faded { 0.35 } else { 1.0_f32 }),
        )
        .width(Length::FillPortion(1))
        .height(Length::Fixed(GALLERY_THUMB_HEIGHT)),
    )
    .on_press(Message::GalleryImageOpened(character_id, index))
    .into()
}

/// A single gallery image blown up and centred over a dimmed page, with the
/// neighbouring images one click away on the side rails.
pub fn lightbox<'a>(
    handle: &'a image::Handle,
    index: usize,
    total: usize,
    window_width: f32,
    window_height: f32,
) -> Element<'a, Message> {
    let width = (window_width - 120.0).clamp(320.0, 1180.0);
    let height = (window_height - 180.0).clamp(240.0, 860.0);

    let previous: Element<'a, Message> = if total > 1 {
        button(text("‹").size(28.0).font(common::brand()))
            .padding([14.0, 15.0])
            .style(theme::back_button)
            .on_press(Message::GalleryImageStepped(-1))
            .into()
    } else {
        Space::new().width(Length::Fixed(54.0)).into()
    };

    let next: Element<'a, Message> = if total > 1 {
        button(text("›").size(28.0).font(common::brand()))
            .padding([14.0, 15.0])
            .style(theme::back_button)
            .on_press(Message::GalleryImageStepped(1))
            .into()
    } else {
        Space::new().width(Length::Fixed(54.0)).into()
    };

    let counter: Element<'a, Message> = if total > 1 {
        text(format!("{} / {}", index + 1, total))
            .size(12.0)
            .color(theme::TEXT_MUTED)
            .into()
    } else {
        Space::new().width(0.0).into()
    };

    let card = container(
        column![
            row![
                previous,
                container(
                    image(handle.clone())
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .content_fit(ContentFit::Contain)
                        .border_radius(10),
                )
                .width(Length::Fill)
                .height(Length::Fill),
                next,
            ]
            .spacing(10.0)
            .align_y(Alignment::Center)
            .width(Length::Fill)
            .height(Length::Fill),
            common::divider(),
            container(
                row![
                    counter,
                    Space::new().width(Length::Fill),
                    button(text("Close").size(12.5).font(common::semibold()))
                        .padding([9.0, 18.0])
                        .style(theme::back_button)
                        .on_press(Message::CloseImage),
                ]
                .width(Length::Fill)
                .align_y(Alignment::Center),
            )
            .padding([12.0, 18.0])
            .width(Length::Fill),
        ]
        .width(Length::Fill)
        .height(Length::Fill),
    )
    .padding(12.0)
    .width(Length::Fixed(width))
    .height(Length::Fixed(height))
    .clip(true)
    .style(theme::lightbox_card);

    let card = mouse_area(card).on_press(Message::Noop);

    mouse_area(
        container(card)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .style(theme::lightbox),
    )
    .on_press(Message::CloseImage)
    .into()
}

fn metadata(character: &Character) -> Element<'_, Message> {
    let mut fields = column![].spacing(15.0).width(Length::Fill);

    let look = character
        .current_body_or_default()
        .map(str::trim)
        .filter(|look| !look.is_empty());
    let outfit = character.appearance_current_outfit.trim();

    if let Some(look) = look {
        fields = fields.push(field("Appearance", look));
    }
    if !outfit.is_empty() {
        fields = fields.push(field("Current clothing", outfit));
    }

    if look.is_none() && outfit.is_empty() {
        fields = fields.push(
            text("No appearance details yet.")
                .size(14.5)
                .color(theme::TEXT_DIM)
                .font(common::italic()),
        );
    }

    fields.into()
}

fn field<'a>(label: &'a str, value: &'a str) -> Element<'a, Message> {
    column![
        section_label(label),
        text(value)
            .size(13.0)
            .color(theme::TEXT_LIGHT)
            .width(Length::Fill)
            .wrapping(Wrapping::Word),
    ]
    .spacing(5.0)
    .width(Length::Fill)
    .into()
}

fn section_label<'a>(label: &'a str) -> Element<'a, Message> {
    text(label)
        .size(14.0)
        .color(theme::AMBER)
        .font(common::semibold())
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
    let avatar: Element<'a, Message> = match portrait {
        Some(handle) => mouse_area(common::portrait(handle, hue, CAST_AVATAR, 0.55))
            .on_press(Message::PortraitOpened(character.id))
            .into(),
        None => common::initials(
            &common::initials_of(character.name.as_str()),
            hue,
            CAST_AVATAR,
            0.55,
        )
        .into(),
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
        .on_press(Message::CharacterPicked(character.id))
        .into()
}

fn mark<'a>(label: &'a str, tint: iced::Color) -> Element<'a, Message> {
    container(text(label).size(10.5).color(tint).font(common::semibold()))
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
