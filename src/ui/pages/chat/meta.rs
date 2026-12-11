use iced::widget::text::Wrapping;
use iced::widget::{Space, column, container, row, scrollable, text};
use iced::{Alignment, Element, Length};

use crate::backend::domain::memory::{CharacterCondition, Fact, State as SceneState};
use crate::ui::pages::chat::{Message, OngoingAdventure};
use crate::ui::{common, theme};

const META_LENGTH: f32 = 300.0;

pub fn meta_rail(chat_state: &OngoingAdventure) -> Element<'_, Message> {
    let scene = &chat_state.scene_state;

    let conditions = scene
        .character_conditions
        .iter()
        .map(CharacterCondition::to_string)
        .collect();

    let threads = scene.open_threads.clone();
    let thread_count = threads.len();

    let head = row![
        common::heading("What's going on"),
        Space::new().width(Length::Fill),
        thread_badge(thread_count),
    ]
    .align_y(Alignment::Center);

    let mut notes = column![head, common::divider()]
        .spacing(12.0)
        .width(Length::Fill);

    notes = notes.push(note_card("Conditions", conditions));
    notes = notes.push(note_card("Open threads", threads));

    if !chat_state.facts.is_empty() {
        let mut facts = column![common::subheading("Facts")].spacing(8.0);

        for fact in &chat_state.facts {
            facts = facts.push(fact_row(fact));
        }

        notes = notes.push(facts);
    }

    let rail = column![
        scrollable(notes)
            .style(theme::chat_scrollbar)
            .height(Length::Fill),
        time_and_place(scene)
    ]
    .spacing(14.0)
    .width(Length::Fill);

    container(rail)
        .padding(16.0)
        .width(Length::Fixed(META_LENGTH))
        .height(Length::Fill)
        .style(theme::rail)
        .into()
}

fn thread_badge(count: usize) -> Element<'static, Message> {
    container(
        text(format!("{count} open"))
            .size(10.0)
            .color(theme::AMBER)
            .font(common::semibold()),
    )
    .padding([2.0, 8.0])
    .style(theme::badge(theme::AMBER))
    .into()
}

fn time_and_place(scene_state: &SceneState) -> Element<'_, Message> {
    let mut card = column![
        text(scene_state.place.as_str())
            .size(13.5)
            .color(theme::BRONZE)
            .font(common::semibold())
            .wrapping(Wrapping::Word)
    ];

    if scene_state.place_description != SceneState::UNKNOWN {
        card = card.push(
            text(scene_state.place_description.as_str())
                .size(13.5)
                .color(theme::TEXT_MUTED)
                .wrapping(Wrapping::Word),
        );
    }

    let card = card.push(
        row![
            common::dot(4.0, theme::alpha(theme::GOLD, 0.85)),
            text(scene_state.day.as_str())
                .size(12.5)
                .color(theme::TEXT_MUTED)
                .width(Length::Fill)
                .wrapping(Wrapping::Word),
        ]
        .spacing(7.0)
        .align_y(Alignment::Center),
    );

    let card = container(card.spacing(6.0).width(Length::Fill))
        .padding([10.0, 12.0])
        .width(Length::Fill)
        .style(theme::inset);

    column![common::subheading("Scene"), card]
        .spacing(8.0)
        .width(Length::Fill)
        .into()
}

fn note_card(title: &str, items: Vec<String>) -> Element<'_, Message> {
    if items.is_empty() {
        return Space::new().into();
    }

    let mut rows = column![].spacing(6.0);

    for item in items {
        rows = rows.push(
            row![
                container(
                    Space::new()
                        .width(Length::Fixed(4.0))
                        .height(Length::Fixed(4.0)),
                )
                .style(|_theme| theme::accent(theme::AMBER, 0.75)),
                text(item)
                    .size(13.5)
                    .color(theme::TEXT_MUTED)
                    .width(Length::Fill)
                    .wrapping(Wrapping::Word),
            ]
            .spacing(8.0)
            .align_y(Alignment::Start),
        );
    }

    let card = container(rows)
        .padding([10.0, 12.0])
        .width(Length::Fill)
        .style(theme::inset);

    column![common::subheading(title), card].spacing(8.0).into()
}

fn fact_row(fact: &Fact) -> Element<'_, Message> {
    let spine = container(Space::new().width(Length::Fixed(3.0)).height(Length::Fill))
        .style(|_theme| theme::accent(theme::BRONZE, 0.85));

    container(
        row![
            spine,
            column![
                text(fact.subject.as_str())
                    .size(13.5)
                    .color(theme::BRONZE)
                    .font(common::semibold()),
                text(fact.fact.as_str())
                    .size(13.5)
                    .color(theme::TEXT_MUTED)
                    .width(Length::Fill)
                    .wrapping(Wrapping::Word),
            ]
            .spacing(3.0),
        ]
        .spacing(10.0),
    )
    .padding([9.0, 11.0])
    .width(Length::Fill)
    .style(theme::inset)
    .into()
}
