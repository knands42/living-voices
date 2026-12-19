use crate::ui::pages::main_hub::{Message, State};
use crate::ui::{assets, common, theme};
use iced::widget::{button, column, container, image, mouse_area, row, text, text_input};
use iced::{Alignment, ContentFit, Element, Length};

const WIDE_HEADER_FROM: f32 = 1120.0;
const SIDE: f32 = 320.0;
const COMPACT_SIDE: f32 = 220.0;
const NARROW_SIDE: f32 = 54.0;
const COMPACT_SEARCH: f32 = 340.0;
const SEARCH: f32 = 380.0;

pub fn header(home_state: &State) -> Element<'_, Message> {
    let width = home_state.window_width;
    let compact = width < WIDE_HEADER_FROM;
    let narrow = width < super::RAIL_HIDDEN_BELOW;

    let search = text_input("Search adventures, people, worlds", &home_state.query)
        .on_input(Message::SearchChanged)
        .padding([10.0, 14.0])
        .size(13.0)
        .style(theme::composer);

    let search = match (narrow, compact) {
        (true, _) => container(search).width(Length::Fill),
        (false, true) => container(container(search).width(Length::Fixed(COMPACT_SEARCH)))
            .width(Length::Fill)
            .align_x(Alignment::Center),
        (false, false) => container(container(search).width(Length::Fixed(SEARCH)))
            .width(Length::Fill)
            .align_x(Alignment::Center),
    };

    let setup = button(text("Setup").size(11.5))
        .padding([7.0, 13.0])
        .style(theme::back_button)
        .on_press(Message::SetupRequested);

    let import = button(text("Import").size(11.5))
        .padding([7.0, 13.0])
        .style(theme::back_button)
        .on_press(Message::ImportRequested);

    let mut actions = row![].spacing(8.0).align_y(Alignment::Center);

    actions = actions.push(import);

    if narrow {
        actions = actions.push(
            button(text("+ New").size(11.5))
                .padding([7.0, 13.0])
                .style(theme::back_button)
                .on_press(Message::AdventureDraftRequested),
        );
    }

    let side = if narrow {
        NARROW_SIDE
    } else if compact {
        COMPACT_SIDE
    } else {
        SIDE
    };
    let actions_side = if narrow { COMPACT_SIDE } else { side };

    let mark = image(assets::logo())
        .width(Length::Fixed(42.0))
        .height(Length::Fixed(42.0))
        .content_fit(ContentFit::Contain)
        .border_radius(9);

    let identity: Element<'_, Message> = if narrow {
        mark.into()
    } else {
        let words = if compact {
            column![
                text("Living Voices")
                    .size(19.0)
                    .color(theme::GOLD)
                    .font(common::brand())
            ]
            .spacing(1.0)
        } else {
            column![
                text("Living Voices")
                    .size(21.0)
                    .color(theme::GOLD)
                    .font(common::brand()),
                text("stories that answer back")
                    .size(10.5)
                    .color(theme::TEXT_DIM),
            ]
            .spacing(1.0)
        };

        row![mark, words]
            .spacing(10.0)
            .align_y(Alignment::Center)
            .into()
    };

    let username = home_state.username.trim();
    let initials = if username.is_empty() {
        "?".to_string()
    } else {
        common::initials_of(username)
    };
    let avatar = mouse_area(common::initials(
        &initials,
        common::name_hue(username),
        42.0,
        0.55,
    ))
    .on_press(Message::UsernameRequested);

    let who = row![setup, avatar].spacing(10.0).align_y(Alignment::Center);

    row![
        container(identity)
            .width(Length::Fixed(side))
            .align_x(Alignment::Start),
        search,
        container(row![actions, who].spacing(10.0).align_y(Alignment::Center))
            .width(Length::Fixed(actions_side))
            .align_x(Alignment::End),
    ]
    .spacing(16.0)
    .width(Length::Fill)
    .align_y(Alignment::Center)
    .into()
}
