use crate::backend::domain::adventure::{AdventureStatus, AdventureSummary, OngoingAdventure};
use crate::ui::pages::main_hub::{Catalogue, Message, State};
use crate::ui::{common, theme};
use iced::widget::text::Wrapping;
use iced::widget::{
    Space, button, column, container, image, mouse_area, row, scrollable, stack, text, text_input,
};
use iced::{Alignment, ContentFit, Element, Length};

const RAIL_LENGTH: f32 = 320.0;
const PLATE_LENGTH: f32 = 292.0;
const PLATE_ASPECT: f32 = 232.0 / 292.0;
const FEATURED_BUTTON_HEIGHT: f32 = 40.0;
const FEATURED_COMPACT_BELOW: f32 = 1200.0;
const SHELF_CARD_WIDTH: f32 = 280.0;
const SHELF_CARD_HEIGHT: f32 = 180.0;
const SHELF_BANNER_HEIGHT: f32 = 120.0;
const GRID_CARD_WIDTH: f32 = 224.0;
const GRID_CARD_HEIGHT: f32 = 328.0;
const GRID_BANNER_HEIGHT: f32 = 178.0;
const GRID_SPACING: f32 = 12.0;
const PAGE_PADDING: f32 = 44.0;
const MAX_COLUMNS: usize = 8;
const MIN_COLUMNS: usize = 1;

pub fn body(home_state: &State) -> Element<'_, Message> {
    if home_state.catalogue.adventures.is_empty() {
        return empty_state();
    }

    let main = column![
        featured(home_state),
        shelf(home_state),
        catalogue(home_state)
    ]
    .spacing(18.0)
    .width(Length::Fill);

    if !rail_shown(home_state.window_width) {
        return scrollable(main)
            .height(Length::Fill)
            .width(Length::Fill)
            .into();
    }

    let rail = column![create_card(), stats(home_state)]
        .spacing(14.0)
        .width(Length::Fixed(RAIL_LENGTH));

    row![
        scrollable(main).height(Length::Fill).width(Length::Fill),
        container(rail)
            .width(Length::Fixed(RAIL_LENGTH))
            .height(Length::Fill)
            .align_y(Alignment::Start),
    ]
    .spacing(14.0)
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

fn rail_shown(window_width: f32) -> bool {
    window_width >= super::RAIL_HIDDEN_BELOW
}

/// The featured card has two sizes only: full and the one it keeps below 1200.
fn featured_plate(window_width: f32) -> f32 {
    if window_width >= FEATURED_COMPACT_BELOW {
        PLATE_LENGTH
    } else {
        240.0
    }
}

// --- the story of the week ------------------------------------------------

fn featured(home_state: &State) -> Element<'_, Message> {
    let Some(newest) = home_state
        .catalogue
        .adventures
        .iter()
        .max_by_key(|adventure| adventure.created_at)
    else {
        return empty_state();
    };

    let hue = common::title_hue(&newest.title);
    let accent = theme::hsv(hue, 0.45, 0.82);
    let compact = home_state.window_width < FEATURED_COMPACT_BELOW;
    let plate_length = featured_plate(home_state.window_width);
    let title_size = if compact { 29.0 } else { 32.0 };

    let plate_height = plate_length * PLATE_ASPECT;
    let plate_lore = home_state.catalogue.lore_image(newest.id);

    let art: Element<'_, Message> = match plate_lore {
        Some(handle) => image(handle.clone())
            .width(Length::Fill)
            .height(Length::Fixed(plate_height))
            .content_fit(ContentFit::Cover)
            .border_radius(theme::top_radius(12.0))
            .into(),
        None => container(common::initials(
            monogram(&newest.title),
            hue,
            (plate_length * 0.19).max(34.0),
            0.7,
        ))
        .width(Length::Fill)
        .height(Length::Fixed(plate_height))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(theme::cover(hue))
        .into(),
    };

    let marks = container(
        column![
            container(
                text("FEATURED")
                    .size(9.0)
                    .color(theme::GOLD)
                    .font(common::semibold()),
            )
            .padding([2.0, 7.0])
            .style(theme::badge(theme::GOLD)),
            Space::new().height(Length::Fill),
            status_badge(newest.status),
        ]
        .spacing(10.0)
        .width(Length::Fill)
        .height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding(16.0)
    .style(theme::scrim);

    let plate = container(stack([art, marks.into()]))
        .width(Length::Fixed(plate_length))
        .height(Length::Fixed(plate_height))
        .clip(true)
        .style(theme::cover(hue));

    let facts = row![
        text(newest.status.as_str().to_uppercase())
            .size(9.5)
            .color(accent)
            .font(common::semibold()),
        common::dot(4.0, theme::alpha(accent, 0.7)),
        text(newest.updated_at.format("%b %d, %Y").to_string())
            .size(10.5)
            .color(theme::TEXT_DIM),
    ]
    .spacing(8.0)
    .align_y(Alignment::Center);

    let title = text(newest.title.as_str())
        .size(title_size)
        .color(theme::GOLD)
        .font(common::brand());
    let headline = text(newest.headline.as_str())
        .size(14.0)
        .color(theme::TEXT_MUTED)
        .width(Length::Fill)
        .wrapping(Wrapping::Word);
    let tone = text(format!("Tone: {}", newest.tone.as_str()))
        .size(12.5)
        .color(theme::alpha(theme::TEXT_MUTED, 0.92))
        .width(Length::Fill)
        .wrapping(Wrapping::Word);
    let started = home_state.catalogue.is_started(newest.id);
    let action = if newest.status == AdventureStatus::Draft {
        button(text("Edit the adventure").size(13.0))
            .padding([11.0, 20.0])
            .height(Length::Fixed(FEATURED_BUTTON_HEIGHT))
            .style(theme::send_button)
            .on_press(Message::EditAdventure(newest.id))
    } else {
        button(
            text(if started {
                "Continue the story"
            } else {
                "Begin the story"
            })
            .size(13.0),
        )
        .padding([11.0, 20.0])
        .height(Length::Fixed(FEATURED_BUTTON_HEIGHT))
        .style(theme::send_button)
        .on_press(if started {
            Message::OpenAdventure(newest.id)
        } else {
            Message::OpenAdventurePreview(newest.id)
        })
    };

    let body = if compact {
        column![
            facts,
            title,
            headline,
            common::divider(),
            row![tone, action]
                .spacing(12.0)
                .align_y(Alignment::Center)
                .width(Length::Fill),
        ]
        .spacing(9.0)
        .width(Length::Fill)
        .height(Length::Fill)
    } else {
        column![
            facts,
            title,
            headline,
            common::divider(),
            tone,
            Space::new().height(Length::Fill),
            row![action, Space::new().width(Length::Fill)]
                .spacing(12.0)
                .align_y(Alignment::Center)
                .width(Length::Fill),
        ]
        .spacing(9.0)
        .width(Length::Fill)
        .height(Length::Fill)
    };

    common::panel(
        row![
            plate,
            container(body).width(Length::Fill).padding([2.0, 0.0]),
        ]
        .spacing(20.0)
        .width(Length::Fill),
        16.0,
    )
    .into()
}

// --- what you already have open -------------------------------------------

fn shelf(home_state: &State) -> Element<'_, Message> {
    if home_state.catalogue.shelf.is_empty() {
        return column![].spacing(10.0).width(Length::Fill).into();
    }

    let header = row![
        common::heading("Pick up where you left off"),
        Space::new().width(Length::Fill),
        text(format!("{} open", home_state.catalogue.shelf.len()))
            .size(10.5)
            .color(theme::TEXT_DIM),
    ]
    .align_y(Alignment::Center);

    let mut cards = row![].spacing(12.0);
    for entry in &home_state.catalogue.shelf {
        cards = cards.push(shelf_card(
            entry,
            home_state.catalogue.lore_image(entry.adventure.id),
        ));
    }

    let strip = scrollable(container(cards).padding(iced::Padding::ZERO.bottom(10.0)))
        .horizontal()
        .width(Length::Fill);

    column![header, strip]
        .spacing(10.0)
        .width(Length::Fill)
        .into()
}

fn shelf_card<'a>(
    entry: &'a OngoingAdventure,
    lore: Option<&'a image::Handle>,
) -> Element<'a, Message> {
    let adventure = &entry.adventure;
    let hue = common::title_hue(&adventure.title);
    let accent = theme::hsv(hue, 0.42, 0.80);
    let progress = if entry.total_acts > 0 {
        entry.current_act as f32 / entry.total_acts as f32
    } else {
        0.0
    };

    let art: Element<'_, Message> = match lore {
        Some(handle) => image(handle.clone())
            .width(Length::Fill)
            .height(Length::Fixed(SHELF_BANNER_HEIGHT))
            .content_fit(ContentFit::Cover)
            .border_radius(theme::top_radius(14.0))
            .into(),
        None => container(
            text(monogram(&adventure.title))
                .size(34.0)
                .color(theme::alpha(theme::TEXT_LIGHT, 0.30))
                .font(common::brand()),
        )
        .width(Length::Fill)
        .height(Length::Fixed(SHELF_BANNER_HEIGHT))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(theme::cover(hue))
        .into(),
    };

    let overlay = container(
        column![
            Space::new().height(Length::Fill),
            text(adventure.title.as_str())
                .size(14.0)
                .color(theme::TEXT_LIGHT)
                .font(common::semibold())
                .width(Length::Fill)
                .wrapping(Wrapping::Word),
        ]
        .width(Length::Fill)
        .height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding([10.0, 12.0])
    .style(theme::scrim);

    let banner = container(stack([art, overlay.into()]))
        .width(Length::Fill)
        .height(Length::Fixed(SHELF_BANNER_HEIGHT));

    let meta = row![
        text(format!("act {} of {}", entry.current_act, entry.total_acts))
            .size(10.5)
            .color(theme::TEXT_DIM),
        Space::new().width(Length::Fill),
        text(entry.last_played.format("%b %d").to_string())
            .size(10.5)
            .color(theme::TEXT_DIM),
    ]
    .width(Length::Fill)
    .align_y(Alignment::Center);

    let foot = row![
        common::meter(
            progress,
            theme::alpha(accent, 0.95),
            theme::alpha(theme::BRONZE_DIM, 0.55),
            3.0,
        ),
        text(format!("{:.0}%", progress * 100.0))
            .size(10.0)
            .color(theme::TEXT_DIM),
    ]
    .spacing(9.0)
    .align_y(Alignment::Center);

    let body = column![meta, foot]
        .spacing(8.0)
        .padding([10.0, 12.0])
        .width(Length::Fill)
        .height(Length::Fill);

    mouse_area(
        container(column![banner, body])
            .width(Length::Fixed(SHELF_CARD_WIDTH))
            .height(Length::Fixed(SHELF_CARD_HEIGHT))
            .clip(true)
            .style(theme::shelf_card(hue, 0.0)),
    )
    .on_press(Message::OpenAdventure(adventure.id))
    .into()
}

// --- the catalogue --------------------------------------------------------

fn catalogue(home_state: &State) -> Element<'_, Message> {
    let query = home_state.query.trim().to_lowercase();
    let tags = collect_tags(home_state);

    let filtered: Vec<&AdventureSummary> = home_state
        .catalogue
        .adventures
        .iter()
        .filter(|adventure| matches_query(adventure, &query))
        .filter(|adventure| matches_tag(adventure, home_state.active_tag.as_deref()))
        .collect();

    let header = row![
        common::heading("The library"),
        text(format!(
            "{} of {}",
            filtered.len(),
            home_state.catalogue.adventures.len()
        ))
        .size(10.5)
        .color(theme::TEXT_DIM),
        Space::new().width(Length::Fill),
    ]
    .spacing(10.0)
    .align_y(Alignment::Center);

    let list = if filtered.is_empty() {
        no_matches()
    } else {
        grid(
            &filtered,
            columns_for(home_state.window_width),
            &home_state.catalogue,
        )
    };

    if tags.is_empty() {
        return column![header, list]
            .spacing(12.0)
            .width(Length::Fill)
            .into();
    }

    column![
        header,
        filter_bar(home_state.active_tag.as_deref(), &tags),
        list
    ]
    .spacing(12.0)
    .width(Length::Fill)
    .into()
}

fn columns_for(window_width: f32) -> usize {
    let rail = if rail_shown(window_width) {
        RAIL_LENGTH + 14.0
    } else {
        0.0
    };
    let area = window_width - PAGE_PADDING - rail;
    let fitting = ((area + GRID_SPACING) / (GRID_CARD_WIDTH + GRID_SPACING)) as usize;

    fitting.clamp(MIN_COLUMNS, MAX_COLUMNS)
}

fn grid<'a>(
    adventures: &[&'a AdventureSummary],
    columns: usize,
    catalogue: &'a Catalogue,
) -> Element<'a, Message> {
    let mut rows = column![].spacing(GRID_SPACING).width(Length::Fill);

    for chunk in adventures.chunks(columns) {
        let mut line = row![].spacing(GRID_SPACING).width(Length::Fill);

        for adventure in chunk {
            line = line.push(grid_card(
                adventure,
                catalogue.lore_image(adventure.id),
                catalogue.is_started(adventure.id),
            ));
        }
        line = line.push(Space::new().width(Length::Fill));

        rows = rows.push(line);
    }

    rows.into()
}

fn grid_card<'a>(
    adventure: &'a AdventureSummary,
    lore: Option<&'a image::Handle>,
    started: bool,
) -> Element<'a, Message> {
    let hue = common::title_hue(&adventure.title);

    let art: Element<'a, Message> = match lore {
        Some(handle) => image(handle.clone())
            .width(Length::Fill)
            .height(Length::Fixed(GRID_BANNER_HEIGHT))
            .content_fit(ContentFit::Cover)
            .border_radius(theme::top_radius(14.0))
            .into(),
        None => container(
            text(monogram(&adventure.title))
                .size(40.0)
                .color(theme::alpha(theme::TEXT_LIGHT, 0.30))
                .font(common::brand()),
        )
        .width(Length::Fill)
        .height(Length::Fixed(GRID_BANNER_HEIGHT))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(theme::cover(hue))
        .into(),
    };

    let overlay = container(
        column![
            status_badge(adventure.status),
            Space::new().height(Length::Fill),
            text(adventure.title.as_str())
                .size(15.0)
                .color(theme::TEXT_LIGHT)
                .font(common::semibold())
                .width(Length::Fill)
                .wrapping(Wrapping::Word),
        ]
        .spacing(5.0)
        .width(Length::Fill)
        .height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding([10.0, 12.0])
    .style(theme::scrim);

    let banner = container(stack([art, overlay.into()]))
        .width(Length::Fill)
        .height(Length::Fixed(GRID_BANNER_HEIGHT));

    let body = column![
        text(adventure.headline.as_str())
            .size(11.5)
            .color(theme::TEXT_MUTED)
            .width(Length::Fill)
            .wrapping(Wrapping::Word),
        Space::new().height(Length::Fill),
        text(meta_line(adventure))
            .size(9.5)
            .color(theme::TEXT_DIM)
            .width(Length::Fill),
    ]
    .spacing(6.0)
    .padding([10.0, 12.0])
    .width(Length::Fill)
    .height(Length::Fill);

    mouse_area(
        container(column![banner, body])
            .width(Length::Fixed(GRID_CARD_WIDTH))
            .height(Length::Fixed(GRID_CARD_HEIGHT))
            .clip(true)
            .style(theme::shelf_card(hue, 0.0)),
    )
    .on_press(if started {
        Message::OpenAdventure(adventure.id)
    } else {
        Message::OpenAdventurePreview(adventure.id)
    })
    .into()
}

fn no_matches() -> Element<'static, Message> {
    container(
        column![
            text("Nothing matches").size(13.5).color(theme::TEXT_LIGHT),
            text("Try a different word.")
                .size(11.5)
                .color(theme::TEXT_DIM),
        ]
        .spacing(8.0)
        .align_x(Alignment::Center),
    )
    .padding(26.0)
    .width(Length::Fill)
    .align_x(Alignment::Center)
    .style(theme::inset)
    .into()
}

// --- the rail -------------------------------------------------------------

fn create_card() -> Element<'static, Message> {
    container(
        column![
            common::eyebrow("your own story"),
            text("Nothing here is written yet")
                .size(19.0)
                .color(theme::GOLD)
                .font(common::brand())
                .width(Length::Fill)
                .wrapping(Wrapping::Word),
            button(text("Build an adventure").size(13.0))
                .padding([10.0, 16.0])
                .width(Length::Fill)
                .style(theme::send_button)
                .on_press(Message::AdventureDraftRequested),
        ]
        .spacing(11.0)
        .width(Length::Fill),
    )
    .padding(16.0)
    .width(Length::Fixed(RAIL_LENGTH))
    .style(theme::create_card)
    .into()
}

fn stats(home_state: &State) -> Element<'_, Message> {
    let drafts = home_state
        .catalogue
        .adventures
        .iter()
        .filter(|adventure| adventure.status == AdventureStatus::Draft)
        .count();

    column![
        common::eyebrow("your shelf"),
        row![
            stat_cell("stories", home_state.catalogue.adventures.len().to_string()),
            stat_cell("drafts", drafts.to_string()),
            stat_cell("open", home_state.catalogue.shelf.len().to_string()),
        ]
        .spacing(7.0)
        .width(Length::Fill),
    ]
    .spacing(8.0)
    .width(Length::Fill)
    .into()
}

fn stat_cell(label: &'static str, value: String) -> Element<'static, Message> {
    container(
        column![
            common::eyebrow(label),
            text(value)
                .size(14.0)
                .color(theme::TEXT_LIGHT)
                .font(common::semibold()),
        ]
        .spacing(3.0),
    )
    .padding([9.0, 11.0])
    .width(Length::Fill)
    .style(theme::stat)
    .into()
}

fn empty_state() -> Element<'static, Message> {
    let panel = common::panel(
        column![
            text("Nothing here is written yet")
                .size(24.0)
                .color(theme::GOLD)
                .font(common::brand()),
            text("Build your first adventure and the library will grow around it.")
                .size(13.0)
                .color(theme::TEXT_MUTED)
                .width(Length::Fill)
                .wrapping(Wrapping::Word),
            button(text("Build an adventure").size(13.0))
                .padding([11.0, 20.0])
                .style(theme::send_button)
                .on_press(Message::AdventureDraftRequested),
        ]
        .spacing(12.0)
        .width(Length::Fill)
        .align_x(Alignment::Center),
        28.0,
    );

    container(panel)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .into()
}

// --- the create adventure pop-up ------------------------------------------

pub fn new_adventure_popup(home_state: &State) -> Element<'_, Message> {
    let draft = &home_state.new_adventure_draft;

    let card = container(
        column![
            common::eyebrow("a new story"),
            text("Begin your own")
                .size(26.0)
                .color(theme::GOLD)
                .font(common::brand()),
            text("Title")
                .size(12.0)
                .color(theme::TEXT_MUTED)
                .width(Length::Fill)
                .wrapping(Wrapping::Word),
            text_input("The Falling Stars", &draft.title)
                .on_input(Message::AdventureDraftTitleChanged)
                .on_submit(Message::AdventureDraftSubmitted)
                .padding([11.0, 13.0])
                .size(13.0)
                .style(theme::composer),
            text("Headline - one true sentence about the world is enough to start")
                .size(12.0)
                .color(theme::TEXT_MUTED)
                .width(Length::Fill)
                .wrapping(Wrapping::Word),
            text_input(
                "A harbour town where the tide keeps the debts",
                &draft.headline
            )
            .on_input(Message::AdventureDraftHeadlineChanged)
            .on_submit(Message::AdventureDraftSubmitted)
            .padding([11.0, 13.0])
            .size(13.0)
            .style(theme::composer),
            row![
                button(text("Cancel").size(12.5))
                    .padding([9.0, 16.0])
                    .style(theme::back_button)
                    .on_press(Message::AdventureDraftCancelled),
                Space::new().width(Length::Fill),
                button(text("Begin").size(13.0))
                    .padding([10.0, 22.0])
                    .style(theme::send_button)
                    .on_press(Message::AdventureDraftSubmitted),
            ]
            .width(Length::Fill)
            .align_y(Alignment::Center),
        ]
        .spacing(12.0)
        .width(Length::Fill),
    )
    .padding(24.0)
    .width(Length::Fixed(540.0))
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
    .on_press(Message::AdventureDraftCancelled)
    .into()
}

// --- small things ---------------------------------------------------------

pub(super) fn status_badge(status: AdventureStatus) -> Element<'static, Message> {
    let (label, color) = match status {
        AdventureStatus::Draft => ("draft", theme::TEXT_DIM),
        AdventureStatus::Private => ("private", theme::SEA),
        AdventureStatus::Public => ("public", theme::AMBER),
    };
    badge(label, color)
}

fn badge(label: &'static str, color: iced::Color) -> Element<'static, Message> {
    container(text(label).size(9.0).color(color).font(common::semibold()))
        .padding([2.0, 7.0])
        .style(theme::badge(color))
        .into()
}

fn monogram(title: &str) -> &str {
    title.get(..1).unwrap_or("·")
}

fn filter_bar(active_tag: Option<&str>, tags: &[String]) -> Element<'static, Message> {
    let mut chips = row![].spacing(7.0);
    chips = chips.push(tag_chip(None, "All".to_string(), active_tag.is_none()));
    for tag in tags {
        let selected = active_tag == Some(tag.as_str());
        chips = chips.push(tag_chip(Some(tag.as_str()), tag.clone(), selected));
    }
    chips.into()
}

fn tag_chip(tag: Option<&str>, label: String, selected: bool) -> Element<'static, Message> {
    button(text(label).size(12.0))
        .padding([7.0, 13.0])
        .style(theme::chip(selected))
        .on_press(Message::TagSelected(tag.map(str::to_owned)))
        .into()
}

fn collect_tags(home_state: &State) -> Vec<String> {
    let mut tags: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for adventure in &home_state.catalogue.adventures {
        tags.extend(adventure.tags.iter().cloned());
    }
    tags.into_iter().collect()
}

fn matches_query(adventure: &AdventureSummary, query: &str) -> bool {
    query.is_empty()
        || adventure.title.to_lowercase().contains(query)
        || adventure.headline.to_lowercase().contains(query)
}

fn matches_tag(adventure: &AdventureSummary, active_tag: Option<&str>) -> bool {
    match active_tag {
        None => true,
        Some(tag) => adventure.tags.iter().any(|candidate| candidate == tag),
    }
}

fn meta_line(adventure: &AdventureSummary) -> String {
    let updated = adventure.updated_at.format("%b %d, %Y").to_string();
    if adventure.tags.is_empty() {
        format!("updated {updated}")
    } else {
        format!("{} · updated {updated}", adventure.tags.join(" · "))
    }
}
