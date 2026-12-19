use iced::widget::image;
use iced::widget::text::Wrapping;
use iced::widget::{Space, button, column, container, mouse_area, row, scrollable, text};
use iced::{Alignment, ContentFit, Element, Length};

use crate::backend::domain::adventure::{Adventure, AdventureStatus};
use crate::ui::pages::main_hub::body::status_badge;
use crate::ui::pages::main_hub::{Message, State};
use crate::ui::{common, theme};

const CARD_WIDTH: f32 = 860.0;
const MIN_CARD_HEIGHT: f32 = 560.0;
const MAX_CARD_HEIGHT: f32 = 940.0;
const HEADER_HEIGHT: f32 = 253.0;
const CAST_COLUMNS: usize = 3;
const CAST_ART_HEIGHT: f32 = 280.0;
const COMPANION_WIDTH: f32 = 280.0;
const COMPANION_ART_HEIGHT: f32 = 280.0;

#[derive(Clone)]
pub struct AdventurePreview {
    pub adventure: Adventure,
    pub lore_image: Option<image::Handle>,
    pub cast: Vec<PreviewCast>,
}

#[derive(Clone)]
pub struct PreviewCast {
    pub name: String,
    pub headline: String,
    pub is_player: bool,
    pub portrait: Option<image::Handle>,
}

pub enum PreviewState {
    Loading,
    Ready(AdventurePreview),
    Failed(String),
}

impl std::fmt::Debug for AdventurePreview {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AdventurePreview")
            .field("adventure", &self.adventure)
            .field("cast", &self.cast)
            .finish_non_exhaustive()
    }
}

impl std::fmt::Debug for PreviewCast {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PreviewCast")
            .field("name", &self.name)
            .field("is_player", &self.is_player)
            .finish_non_exhaustive()
    }
}

pub fn adventure_preview_popup(home_state: &State) -> Element<'_, Message> {
    let card_width = (home_state.window_width - 96.0).clamp(560.0, CARD_WIDTH);
    let card_height = (home_state.window_height - 72.0).clamp(MIN_CARD_HEIGHT, MAX_CARD_HEIGHT);

    let content = match home_state.preview.as_ref() {
        Some(PreviewState::Ready(preview)) => ready(preview, home_state, card_width, card_height),
        Some(PreviewState::Failed(error)) => failed(error),
        _ => loading(),
    };

    let card = mouse_area(content).on_press(Message::Noop);

    mouse_area(
        container(card)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .style(theme::lightbox),
    )
    .on_press(Message::AdventurePreviewClosed)
    .into()
}

fn ready<'a>(
    preview: &'a AdventurePreview,
    home_state: &'a State,
    width: f32,
    height: f32,
) -> Element<'a, Message> {
    let adventure = &preview.adventure;
    let hue = common::title_hue(&adventure.title);

    container(
        column![
            header(preview, hue),
            scrollable(
                container(body(preview))
                    .padding([16.0, 22.0])
                    .width(Length::Fill),
            )
            .height(Length::Fill),
            common::divider(),
            footer(adventure, home_state),
        ]
        .width(Length::Fill)
        .height(Length::Fill),
    )
    .width(Length::Fixed(width))
    .height(Length::Fixed(height))
    .clip(true)
    .style(theme::lightbox_card)
    .into()
}

fn header(preview: &AdventurePreview, hue: f32) -> Element<'_, Message> {
    let adventure = &preview.adventure;

    common::banner(
        preview.lore_image.as_ref(),
        hue,
        status_badge(adventure.status),
        adventure.title.as_str(),
        adventure.headline.as_str(),
        HEADER_HEIGHT,
    )
}

fn lore<'a>(adventure: &'a Adventure, heading: &'a str) -> Element<'a, Message> {
    let words = if adventure.lore.text.trim().is_empty() {
        "No lore has been written yet."
    } else {
        adventure.lore.text.as_str()
    };

    column![
        common::subheading(heading),
        text(words)
            .size(13.5)
            .color(theme::TEXT_LIGHT)
            .width(Length::Fill)
            .wrapping(Wrapping::Word),
    ]
    .spacing(8.0)
    .width(Length::Fill)
    .into()
}

fn body(preview: &AdventurePreview) -> Element<'_, Message> {
    let adventure = &preview.adventure;

    match preview.cast.as_slice() {
        [] => lore(adventure, common::lore_heading(false)),
        [companion] => solo_body(adventure, companion),
        _ => group_body(adventure, preview),
    }
}

fn group_body<'a>(adventure: &'a Adventure, preview: &'a AdventurePreview) -> Element<'a, Message> {
    column![
        lore(adventure, common::lore_heading(false)),
        common::divider(),
        cast_grid(preview),
    ]
    .spacing(16.0)
    .width(Length::Fill)
    .into()
}

/// One companion is a two-hander: the lone voice gets a spotlight beside the world.
fn solo_body<'a>(adventure: &'a Adventure, companion: &'a PreviewCast) -> Element<'a, Message> {
    row![
        companion_spotlight(companion),
        column![lore(adventure, common::lore_heading(true))].width(Length::Fill),
    ]
    .spacing(18.0)
    .align_y(Alignment::Start)
    .width(Length::Fill)
    .into()
}

fn companion_spotlight(companion: &PreviewCast) -> Element<'_, Message> {
    let hue = common::name_hue(&companion.name);

    container(
        column![
            common::eyebrow("your companion"),
            portrait_art(companion, COMPANION_ART_HEIGHT),
            text(companion.name.as_str())
                .size(19.0)
                .color(theme::hsv(hue, 0.45, 0.95))
                .font(common::semibold())
                .width(Length::Fill)
                .wrapping(Wrapping::Word),
            text(companion.headline.as_str())
                .size(12.5)
                .color(theme::TEXT_MUTED)
                .width(Length::Fill)
                .wrapping(Wrapping::Word),
            Space::new().height(Length::Fixed(2.0)),
            text("One voice beside yours.")
                .size(11.0)
                .color(theme::TEXT_DIM)
                .font(common::italic()),
        ]
        .spacing(9.0)
        .width(Length::Fill),
    )
    .padding(12.0)
    .width(Length::Fixed(COMPANION_WIDTH))
    .style(theme::inset)
    .into()
}

fn cast_grid(preview: &AdventurePreview) -> Element<'_, Message> {
    if preview.cast.is_empty() {
        return Space::new().into();
    }

    let mut grid = column![common::subheading("The cast")]
        .spacing(10.0)
        .width(Length::Fill);

    for chunk in preview.cast.chunks(CAST_COLUMNS) {
        let mut line = row![].spacing(10.0).width(Length::Fill);

        for member in chunk {
            line = line.push(cast_card(member));
        }
        for _ in chunk.len()..CAST_COLUMNS {
            line = line.push(Space::new().width(Length::FillPortion(1)));
        }

        grid = grid.push(line);
    }

    grid.into()
}

fn cast_card(member: &PreviewCast) -> Element<'_, Message> {
    let hue = common::name_hue(&member.name);

    let mut name = row![
        text(member.name.as_str())
            .size(13.5)
            .color(theme::hsv(hue, 0.45, 0.95))
            .font(common::semibold())
    ];

    if member.is_player {
        name = name.push(chip("You", theme::GOLD));
    }

    container(
        column![
            portrait_art(member, CAST_ART_HEIGHT),
            name.spacing(6.0).align_y(Alignment::Center),
            text(member.headline.as_str())
                .size(11.0)
                .color(theme::TEXT_MUTED)
                .width(Length::Fill)
                .wrapping(Wrapping::Word),
        ]
        .spacing(7.0)
        .width(Length::Fill),
    )
    .padding(10.0)
    .width(Length::FillPortion(1))
    .style(theme::inset)
    .into()
}

fn portrait_art(member: &PreviewCast, height: f32) -> Element<'_, Message> {
    let hue = common::name_hue(&member.name);

    match &member.portrait {
        Some(handle) => image(handle.clone())
            .width(Length::Fill)
            .height(Length::Fixed(height))
            .content_fit(ContentFit::Cover)
            .border_radius(10)
            .into(),
        None => container(common::initials(
            &common::initials_of(&member.name),
            hue,
            height * 0.52,
            0.55,
        ))
        .width(Length::Fill)
        .height(Length::Fixed(height))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(theme::cover(hue))
        .into(),
    }
}

fn footer<'a>(adventure: &'a Adventure, home_state: &'a State) -> Element<'a, Message> {
    let started = home_state.catalogue.is_started(adventure.id);
    let (label, action) = match adventure.status {
        AdventureStatus::Draft => ("Edit the adventure", Message::EditAdventure(adventure.id)),
        _ if started => ("Enter the adventure", Message::OpenAdventure(adventure.id)),
        _ => ("Start a new session", Message::OpenAdventure(adventure.id)),
    };

    let tone = if adventure.tone.trim().is_empty() {
        "not set".to_string()
    } else {
        adventure.tone.clone()
    };

    let notice: Element<'a, Message> = match home_state.export_status.as_deref() {
        Some(status) => text(status.to_string())
            .size(11.0)
            .color(theme::TEXT_MUTED)
            .width(Length::Fill)
            .wrapping(Wrapping::Word)
            .into(),
        None => Space::new().height(Length::Shrink).into(),
    };

    let mut buttons = row![].spacing(10.0).align_y(Alignment::Center);
    if home_state.shows_export(&adventure.provenance.author) {
        buttons = buttons.push(
            button(text("Export").size(12.5))
                .padding([8.0, 16.0])
                .style(theme::back_button)
                .on_press(Message::ExportAdventure(adventure.id)),
        );
    }
    if adventure.status != AdventureStatus::Draft {
        buttons = buttons.push(
            button(text("Duplicate & edit").size(12.5))
                .padding([8.0, 16.0])
                .style(theme::back_button)
                .on_press(Message::EditAdventure(adventure.id)),
        );
    }
    buttons = buttons
        .push(
            button(text("Close").size(12.5))
                .padding([8.0, 16.0])
                .style(theme::back_button)
                .on_press(Message::AdventurePreviewClosed),
        )
        .push(
            button(text(label).size(13.0))
                .padding([10.0, 20.0])
                .style(theme::send_button)
                .on_press(action),
        );

    container(
        column![
            notice,
            row![
                text(format!("Tone: {tone}"))
                    .size(12.0)
                    .color(theme::TEXT_DIM),
                Space::new().width(Length::Fill),
                buttons,
            ]
            .spacing(10.0)
            .align_y(Alignment::Center)
            .width(Length::Fill),
        ]
        .spacing(6.0)
        .width(Length::Fill),
    )
    .padding([12.0, 22.0])
    .width(Length::Fill)
    .into()
}

fn loading() -> Element<'static, Message> {
    container(
        column![
            common::eyebrow("opening"),
            text("Reading the world…")
                .size(15.0)
                .color(theme::TEXT_LIGHT)
                .font(common::italic()),
        ]
        .spacing(8.0),
    )
    .padding(26.0)
    .width(Length::Fixed(320.0))
    .style(theme::lightbox_card)
    .into()
}

fn failed(error: &str) -> Element<'_, Message> {
    container(
        column![
            common::eyebrow("could not open"),
            text("The story did not load.")
                .size(16.0)
                .color(theme::TEXT_LIGHT),
            text(error.to_string())
                .size(12.0)
                .color(theme::TEXT_MUTED)
                .width(Length::Fill)
                .wrapping(Wrapping::Word),
            row![
                Space::new().width(Length::Fill),
                button(text("Close").size(12.5))
                    .padding([8.0, 16.0])
                    .style(theme::back_button)
                    .on_press(Message::AdventurePreviewClosed),
            ]
            .width(Length::Fill),
        ]
        .spacing(10.0),
    )
    .padding(26.0)
    .width(Length::Fixed(440.0))
    .style(theme::lightbox_card)
    .into()
}

fn chip(label: &'static str, tint: iced::Color) -> Element<'static, Message> {
    container(text(label).size(9.5).color(tint).font(common::semibold()))
        .padding([2.0, 7.0])
        .style(theme::badge(tint))
        .into()
}
