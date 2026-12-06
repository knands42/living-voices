use iced::widget::text::Wrapping;
use iced::widget::{Space, button, column, container, image, mouse_area, row, scrollable, text};
use iced::{Alignment, ContentFit, Element, Length};

use crate::ui::pages::chat::{Message, OngoingAdventure};
use crate::ui::{common, theme};

const CARD_WIDTH: f32 = 560.0;
const CARD_HEIGHT: f32 = 520.0;
const IMAGE_HEIGHT: f32 = 220.0;

pub fn lightbox<'a>(
    scene: &'a OngoingAdventure,
    art: Option<&'a image::Handle>,
) -> Element<'a, Message> {
    let mut body = column![
        common::eyebrow("what this world is"),
        text(scene.adventure.title.as_str())
            .size(23.0)
            .color(theme::GOLD)
            .font(common::brand()),
    ]
    .spacing(6.0)
    .width(Length::Fill);

    if let Some(handle) = art {
        body = body.push(
            image(handle.clone())
                .width(Length::Fill)
                .height(Length::Fixed(IMAGE_HEIGHT))
                .content_fit(ContentFit::Cover)
                .border_radius(12.0),
        );
    }

    body = body.push(
        text(scene.adventure.lore.text.as_str())
            .size(14.0)
            .color(theme::TEXT_LIGHT)
            .width(Length::Fill)
            .wrapping(Wrapping::Word),
    );

    let close = row![
        Space::new().width(Length::Fill),
        button(text("Close").size(12.5).font(common::semibold()))
            .padding([9.0, 18.0])
            .style(theme::back_button)
            .on_press(Message::CloseLore),
    ]
    .width(Length::Fill)
    .align_y(Alignment::Center);

    // a fixed card height is what lets the scrollable own the leftover space
    let card = container(
        column![scrollable(body).height(Length::Fill), close]
            .spacing(16.0)
            .height(Length::Fill),
    )
    .padding(24.0)
    .width(Length::Fixed(CARD_WIDTH))
    .height(Length::Fixed(CARD_HEIGHT))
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
