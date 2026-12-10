use iced::widget::image;
use iced::widget::text::Wrapping;
use iced::widget::{Space, button, column, container, mouse_area, row, scrollable, text};
use iced::{Alignment, Element, Length};

use crate::ui::pages::chat::{Message, OngoingAdventure};
use crate::ui::{common, theme};

const CARD_WIDTH: f32 = 760.0;
const CARD_HEIGHT: f32 = 560.0;
const HEADER_HEIGHT: f32 = 210.0;

pub fn lightbox<'a>(
    scene: &'a OngoingAdventure,
    art: Option<&'a image::Handle>,
) -> Element<'a, Message> {
    let adventure = &scene.adventure;
    let hue = common::title_hue(&adventure.title);

    let words = if adventure.lore.text.trim().is_empty() {
        "No lore has been written yet."
    } else {
        adventure.lore.text.as_str()
    };

    let body = column![
        common::subheading(common::lore_heading(adventure.solo_companion().is_some())),
        text(words)
            .size(13.5)
            .color(theme::TEXT_LIGHT)
            .width(Length::Fill)
            .wrapping(Wrapping::Word),
    ]
    .spacing(8.0)
    .width(Length::Fill);

    let footer = container(
        row![
            Space::new().width(Length::Fill),
            button(text("Close").size(12.5).font(common::semibold()))
                .padding([9.0, 18.0])
                .style(theme::back_button)
                .on_press(Message::CloseLore),
        ]
        .width(Length::Fill)
        .align_y(Alignment::Center),
    )
    .padding([12.0, 22.0])
    .width(Length::Fill);

    let card = container(
        column![
            common::banner(
                art,
                hue,
                common::eyebrow("what this world is"),
                adventure.title.as_str(),
                adventure.headline.as_str(),
                HEADER_HEIGHT,
            ),
            scrollable(container(body).padding([16.0, 22.0]).width(Length::Fill))
                .height(Length::Fill),
            common::divider(),
            footer,
        ]
        .width(Length::Fill)
        .height(Length::Fill),
    )
    .width(Length::Fixed(CARD_WIDTH))
    .height(Length::Fixed(CARD_HEIGHT))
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
    .on_press(Message::CloseLore)
    .into()
}
