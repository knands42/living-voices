use iced::keyboard::{Key, key::Named};
use iced::widget::text::Wrapping;
use iced::widget::text_editor::{Binding, KeyPress, Status};
use iced::widget::{Space, button, column, container, row, text, text_editor};
use iced::{Alignment, Element, Length};

use crate::ui::pages::chat::markup::{Look, has_markup, rich};
use crate::ui::pages::chat::{Message, OngoingAdventure};
use crate::ui::{common, theme};

const PREVIEW_SIZE: f32 = 13.5;
const INPUT_MIN_HEIGHT: f32 = 44.0;

pub fn composer(chat_state: &OngoingAdventure) -> Element<'_, Message> {
    let ready = !chat_state.warming;
    let draft = chat_state.input_message.as_str();
    let can_send = ready && !draft.trim().is_empty() && !chat_state.awaiting_reply;

    let input = text_editor(&chat_state.draft)
        .placeholder(placeholder(chat_state))
        .on_action(Message::InputEdited)
        .key_binding(input_key)
        .padding([13.0, 15.0])
        .size(14.5)
        .min_height(INPUT_MIN_HEIGHT)
        .wrapping(Wrapping::Word)
        .style(theme::composer_editor);

    let send = button(text("Send  ↵").size(14.0).font(common::semibold()))
        .padding([12.0, 20.0])
        .style(theme::send_button)
        .on_press_maybe(can_send.then_some(Message::Send));

    let mut stack = column![].spacing(8.0);

    // Always push a slot: a conditional child shifts the input's position in the
    // widget tree and iced drops its focus state.
    stack = stack.push(if has_markup(draft) {
        preview(draft)
    } else {
        Space::new().into()
    });

    stack
        .push(row![input, send].spacing(9.0).align_y(Alignment::End))
        .into()
}

fn input_key(press: KeyPress) -> Option<Binding<Message>> {
    let focused = matches!(press.status, Status::Focused { .. });
    let enter = matches!(press.key, Key::Named(Named::Enter));

    if focused && enter && !press.modifiers.shift() {
        Some(Binding::Custom(Message::Send))
    } else {
        Binding::from_key_press(press)
    }
}

fn placeholder(chat_state: &OngoingAdventure) -> &'static str {
    if chat_state.warming {
        "Waiting for the text engine…"
    } else {
        "Speak, or do something…"
    }
}

fn preview(draft: &str) -> Element<'_, Message> {
    container(rich::<Message>(draft, &Look::preview(PREVIEW_SIZE)))
        .padding([7.0, 14.0])
        .width(Length::Fill)
        .style(theme::inset)
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::keyboard::Modifiers;
    use iced::keyboard::key::{Code, Physical};

    fn press(status: Status, modifiers: Modifiers) -> KeyPress {
        KeyPress {
            key: Key::Named(Named::Enter),
            modified_key: Key::Named(Named::Enter),
            physical_key: Physical::Code(Code::Enter),
            modifiers,
            text: None,
            status,
        }
    }

    #[test]
    fn bare_enter_sends_instead_of_breaking_the_line() {
        // given
        let focused = Status::Focused { is_hovered: false };
        // when
        let binding = input_key(press(focused, Modifiers::NONE));
        // then
        assert!(matches!(binding, Some(Binding::Custom(Message::Send))));
    }

    #[test]
    fn shift_enter_breaks_the_line() {
        // given
        let focused = Status::Focused { is_hovered: false };
        // when
        let binding = input_key(press(focused, Modifiers::SHIFT));
        // then
        assert!(matches!(binding, Some(Binding::Enter)));
    }

    #[test]
    fn enter_elsewhere_leaves_the_key_alone() {
        // given
        let active = Status::Active;
        // when
        let binding = input_key(press(active, Modifiers::NONE));
        // then
        assert!(binding.is_none());
    }
}
