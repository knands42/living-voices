use iced::widget::{Space, button, column, container, mouse_area, row, scrollable, text};
use iced::{Alignment, Element, Length};

use crate::backend::domain::message::Message as MessageLine;
use crate::ui::pages::chat::composer::composer;
use crate::ui::pages::chat::look::AVATAR;
use crate::ui::pages::chat::markup::{Look, rich};
use crate::ui::pages::chat::top::top;
use crate::ui::pages::chat::{Message, OngoingAdventure};
use crate::ui::{common, theme};

const BUBBLE_LENGTH: f32 = 460.0;
const NARRATOR_LENGTH: f32 = 560.0;
const SPEECH_SIZE: f32 = 13.8;
const NARRATOR_SIZE: f32 = 13.2;

pub fn transcript(chat_state: &OngoingAdventure, show_act: bool) -> Element<'_, Message> {
    let mut lines = column![].spacing(16.0).width(Length::Fill);

    if chat_state.messages.is_empty() && !chat_state.awaiting_reply && !chat_state.warming {
        lines = lines.push(blank_page());
    }

    for message in &chat_state.messages {
        lines = lines.push(line(chat_state, message));
    }

    if chat_state.warming {
        lines = lines.push(working("warming the text engine…"));
    }

    if chat_state.awaiting_reply {
        lines = lines.push(working("writing…"));
    }

    let history = scrollable(container(lines).padding([4.0, 8.0]))
        .direction(scrollable::Direction::Vertical(
            scrollable::Scrollbar::new()
                .width(8.0)
                .scroller_width(6.0)
                .margin(2.0),
        ))
        .style(theme::chat_scrollbar)
        .height(Length::Fill)
        .anchor_bottom();

    let mut thread = column![].spacing(12.0).height(Length::Fill);

    if show_act {
        thread = thread.push(top(chat_state));
    }

    common::panel(
        thread
            .push(history)
            .push(retry_prompt(chat_state))
            .push(composer(chat_state)),
        16.0,
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

fn retry_prompt(chat_state: &OngoingAdventure) -> Element<'_, Message> {
    if chat_state.awaiting_reply || chat_state.warming {
        return Space::new().into();
    }

    let unanswered = chat_state
        .messages
        .last()
        .is_some_and(|last| chat_state.adventure.spoken_by_player(last));
    let failed = chat_state.reply_error.is_some();

    if !failed && !unanswered {
        return Space::new().into();
    }

    let (words, action) = match failed {
        true => ("The reply did not arrive.", "Ask again"),
        false => ("Your last line is still unanswered.", "Ask for a reply"),
    };

    row![
        text(words)
            .size(11.5)
            .color(theme::TEXT_DIM)
            .font(common::italic()),
        Space::new().width(Length::Fill),
        button(text(action).size(11.5).font(common::semibold()))
            .padding([6.0, 12.0])
            .style(theme::back_button)
            .on_press(Message::RequestNewMessage),
    ]
    .spacing(10.0)
    .align_y(Alignment::Center)
    .into()
}

fn blank_page() -> Element<'static, Message> {
    container(
        column![
            text("◆").size(12.0).color(theme::alpha(theme::GOLD, 0.55)),
            text("The page is blank. Say what you do.")
                .size(12.5)
                .color(theme::TEXT_DIM)
                .font(common::italic()),
        ]
        .spacing(6.0)
        .align_x(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([48.0, 0.0])
    .align_x(Alignment::Center)
    .into()
}

fn line<'a>(chat_state: &'a OngoingAdventure, message: &'a MessageLine) -> Element<'a, Message> {
    if message.narrator_id.is_some() {
        return narrator(message);
    }

    speech(chat_state, message)
}

fn narrator(message: &MessageLine) -> Element<'_, Message> {
    let card = container(
        column![
            text("◆").size(13.0).color(theme::alpha(theme::AMBER, 0.9)),
            rich::<Message>(message.text.as_str(), &Look::narrator(NARRATOR_SIZE)),
        ]
        .spacing(5.0)
        .align_x(Alignment::Center),
    )
    .padding([10.0, 16.0])
    .max_width(NARRATOR_LENGTH)
    .style(move |_theme| theme::narrator(1.0));

    container(card)
        .width(Length::Fill)
        .align_x(Alignment::Center)
        .into()
}

fn speech<'a>(chat_state: &'a OngoingAdventure, message: &'a MessageLine) -> Element<'a, Message> {
    let speaker_name = chat_state.adventure.speaker_name(message);
    let hue = common::name_hue(speaker_name);
    let is_player = chat_state.adventure.spoken_by_player(message);

    let mut heading = row![
        text(speaker_name)
            .size(14.5)
            .color(theme::hsv(hue, 0.45, 0.95))
            .font(common::semibold()),
        text(message.created_at.format("%H:%M").to_string())
            .size(11.5)
            .color(theme::TEXT_DIM),
    ]
    .spacing(7.0)
    .align_y(Alignment::Center);

    if message.ooc {
        heading = heading.push(
            text("ooc")
                .size(10.0)
                .color(theme::AMBER)
                .font(common::semibold()),
        );
    }

    let words = rich::<Message>(message.text.as_str(), &Look::bubble(SPEECH_SIZE));

    let bubble = container(words)
        .padding([10.0, 14.0])
        .max_width(BUBBLE_LENGTH)
        .style(move |_theme| theme::bubble(hue, is_player, 1.0));

    let avatar: Element<'a, Message> = match message.character_id {
        Some(character_id) => match chat_state.portraits.get(&character_id) {
            Some(handle) => mouse_area(common::portrait(handle, hue, AVATAR, 0.55))
                .on_press(Message::PortraitOpened(character_id))
                .into(),
            None => common::initials(&common::initials_of(speaker_name), hue, AVATAR, 0.55).into(),
        },
        None => common::initials(&common::initials_of(speaker_name), hue, AVATAR, 0.55).into(),
    };

    if is_player {
        row![
            Space::new().width(Length::Fill),
            column![
                container(heading)
                    .width(Length::Fill)
                    .align_x(Alignment::End),
                bubble,
            ]
            .spacing(4.0)
            .align_x(Alignment::End),
            avatar,
        ]
        .spacing(9.0)
        .align_y(Alignment::Start)
        .into()
    } else {
        row![
            avatar,
            column![heading, bubble].spacing(4.0).width(Length::Fill),
        ]
        .spacing(9.0)
        .align_y(Alignment::Start)
        .into()
    }
}

fn working(label: &'static str) -> Element<'static, Message> {
    let mut dots = row![].spacing(4.0).align_y(Alignment::Center);

    for fade in [0.85, 0.55, 0.30] {
        dots = dots.push(common::dot(5.0, theme::alpha(theme::GOLD, fade)));
    }

    row![
        dots,
        text(label)
            .size(11)
            .color(theme::TEXT_DIM)
            .font(common::italic()),
    ]
    .spacing(8.0)
    .align_y(Alignment::Center)
    .into()
}
