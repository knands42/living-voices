use std::path::Path;

use crate::backend::domain::adventure::{AdventureStatus, AdventureSummary, OngoingAdventure};
use crate::ui::pages::main_hub::{Message, State};
use crate::ui::{common, theme};
use iced::border::Radius;
use iced::widget::text::Wrapping;
use iced::widget::{
    Space, button, column, container, image, mouse_area, row, stack, text, text_input,
};
use iced::{Alignment, ContentFit, Element, Length};

const RAIL_LENGTH: f32 = 320.0;
const SHELF_ITEM_HEIGHT: f32 = 96.0;
const SHELF_MENU_EXTRA: f32 = 40.0;
const SHELF_THUMB_WIDTH: f32 = 96.0;
const SHELF_STRIP_CARD_WIDTH: f32 = 300.0;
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

    if !rail_shown(home_state.window_width) {
        let main = column![shelf(home_state, ShelfLayout::Strip), catalogue(home_state)]
            .spacing(18.0)
            .width(Length::Fill);

        return common::scroll_body(main)
            .height(Length::Fill)
            .width(Length::Fill)
            .into();
    }

    let main = column![catalogue(home_state)]
        .spacing(18.0)
        .width(Length::Fill);

    let rail = column![
        create_card(),
        stats(home_state),
        shelf(home_state, ShelfLayout::Column)
    ]
    .spacing(14.0)
    .width(Length::Fill);

    row![
        common::scroll_body(main)
            .height(Length::Fill)
            .width(Length::Fill),
        common::scroll_body(rail)
            .height(Length::Fill)
            .width(Length::Fixed(RAIL_LENGTH)),
    ]
    .spacing(14.0)
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

fn rail_shown(window_width: f32) -> bool {
    window_width >= super::RAIL_HIDDEN_BELOW
}

// --- what you already have open -------------------------------------------

#[derive(Clone, Copy)]
enum ShelfLayout {
    Column,
    Strip,
}

fn shelf(home_state: &State, layout: ShelfLayout) -> Element<'_, Message> {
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
    .align_y(Alignment::Center)
    .width(Length::Fill);

    let entries: Element<'_, Message> = match layout {
        ShelfLayout::Column => {
            let mut cards = column![].spacing(10.0).width(Length::Fill);
            for entry in &home_state.catalogue.shelf {
                cards = cards.push(shelf_card(
                    entry,
                    home_state.catalogue.lore_image(entry.adventure.id),
                    layout,
                    home_state.session_menu == Some(entry.session_id),
                ));
            }
            cards.into()
        }
        ShelfLayout::Strip => {
            let mut cards = row![].spacing(12.0);
            for entry in &home_state.catalogue.shelf {
                cards = cards.push(shelf_card(
                    entry,
                    home_state.catalogue.lore_image(entry.adventure.id),
                    layout,
                    home_state.session_menu == Some(entry.session_id),
                ));
            }
            common::scroll_strip(container(cards).padding(iced::Padding::ZERO.bottom(10.0)))
                .width(Length::Fill)
                .height(Length::Shrink)
                .into()
        }
    };

    column![header, entries]
        .spacing(10.0)
        .width(Length::Fill)
        .into()
}

fn shelf_card<'a>(
    entry: &'a OngoingAdventure,
    lore: Option<&'a image::Handle>,
    layout: ShelfLayout,
    menu_open: bool,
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
            .height(Length::Fill)
            .content_fit(ContentFit::Cover)
            .border_radius(left_radius(10.0))
            .into(),
        None => container(
            text(monogram(&adventure.title))
                .size(28.0)
                .color(theme::alpha(theme::TEXT_LIGHT, 0.30))
                .font(common::brand()),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(theme::cover(hue))
        .into(),
    };

    let thumb = container(art)
        .width(Length::Fixed(SHELF_THUMB_WIDTH))
        .height(Length::Fill)
        .clip(true);

    let title = text(adventure.title.as_str())
        .size(13.5)
        .color(theme::TEXT_LIGHT)
        .font(common::semibold())
        .width(Length::Fill)
        .wrapping(Wrapping::Word);

    let meta = row![
        text(format!(
            "{} · act {} of {}",
            entry.session_name, entry.current_act, entry.total_acts
        ))
        .size(9.5)
        .color(theme::TEXT_DIM),
        Space::new().width(Length::Fill),
        text(entry.last_played.format("%b %d").to_string())
            .size(10.0)
            .color(theme::TEXT_DIM),
    ]
    .width(Length::Fill)
    .align_y(Alignment::Center);

    let foot = row![
        common::meter(
            progress,
            theme::alpha(accent, 0.95),
            theme::alpha(theme::BRONZE_DIM, 0.55),
            2.5,
        ),
        text(format!("{:.0}%", progress * 100.0))
            .size(9.5)
            .color(theme::TEXT_DIM),
    ]
    .spacing(8.0)
    .align_y(Alignment::Center);

    let body = column![title, meta, foot]
        .spacing(6.0)
        .padding([9.0, 11.0])
        .width(Length::Fill)
        .height(Length::Fill);

    let card = mouse_area(
        container(row![thumb, body])
            .width(Length::Fill)
            .height(Length::Fill)
            .clip(true)
            .style(theme::shelf_card(hue, 0.0)),
    )
    .on_press(Message::OpenSession {
        adventure_id: adventure.id,
        session_id: entry.session_id,
    });

    let mut controls = column![
        button(text("⋯").size(14.0))
            .padding([2.0, 7.0])
            .style(theme::back_button)
            .on_press(Message::SessionMenuToggled(entry.session_id))
    ]
    .spacing(4.0)
    .align_x(Alignment::End);

    if menu_open {
        controls = controls.push(session_menu(entry));
    }

    let overlay = container(controls)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::End)
        .align_y(Alignment::Start)
        .padding([5.0, 6.0]);

    let height = if menu_open {
        SHELF_ITEM_HEIGHT + SHELF_MENU_EXTRA
    } else {
        SHELF_ITEM_HEIGHT
    };

    container(stack([card.into(), overlay.into()]))
        .width(match layout {
            ShelfLayout::Column => Length::Fill,
            ShelfLayout::Strip => Length::Fixed(SHELF_STRIP_CARD_WIDTH),
        })
        .height(Length::Fixed(height))
        .into()
}

fn session_menu(entry: &OngoingAdventure) -> Element<'_, Message> {
    dropdown(vec![
        menu_option(
            "Reset session",
            Message::SessionReset {
                adventure_id: entry.adventure.id,
                session_id: entry.session_id,
            },
        ),
        menu_option(
            "Delete session",
            Message::SessionDelete {
                adventure_id: entry.adventure.id,
                session_id: entry.session_id,
            },
        ),
    ])
}

fn adventure_menu(adventure: &AdventureSummary, can_export: bool) -> Element<'_, Message> {
    let mut options = Vec::new();
    if adventure.status != AdventureStatus::Draft {
        options.push(menu_option(
            "Duplicate & edit",
            Message::EditAdventure(adventure.id),
        ));
    }
    if can_export {
        options.push(menu_option(
            "Export",
            Message::ExportAdventure(adventure.id),
        ));
    }
    options.push(menu_option(
        "Delete adventure",
        Message::AdventureDelete(adventure.id),
    ));
    dropdown(options)
}

fn dropdown<'a>(items: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    mouse_area(
        container(column(items).spacing(4.0).width(Length::Fill))
            .padding(iced::Padding {
                top: 6.0,
                right: 0.0,
                bottom: 10.0,
                left: 0.0,
            })
            .width(Length::Fixed(156.0))
            .style(theme::menu),
    )
    .on_press(Message::Noop)
    .into()
}

fn menu_option<'a>(label: &'a str, message: Message) -> Element<'a, Message> {
    button(
        text(label)
            .size(11.5)
            .width(Length::Fill)
            .align_x(Alignment::Start),
    )
    .padding([8.0, 12.0])
    .width(Length::Fill)
    .style(theme::menu_item)
    .on_press(message)
    .into()
}

fn left_radius(radius: f32) -> Radius {
    Radius {
        top_left: radius,
        bottom_left: radius,
        ..Radius::default()
    }
}

// --- the catalogue --------------------------------------------------------

fn catalogue(home_state: &State) -> Element<'_, Message> {
    let query = home_state.query.trim().to_lowercase();
    let tags = collect_tags(home_state);

    let library: Vec<&AdventureSummary> = home_state
        .catalogue
        .adventures
        .iter()
        .filter(|adventure| !adventure.origin.is_local())
        .filter(|adventure| matches_query(adventure, &query))
        .filter(|adventure| matches_tag(adventure, home_state.active_tag.as_deref()))
        .collect();
    let library_total = home_state
        .catalogue
        .adventures
        .iter()
        .filter(|adventure| !adventure.origin.is_local())
        .count();

    let mine: Vec<&AdventureSummary> = home_state
        .catalogue
        .adventures
        .iter()
        .filter(|adventure| adventure.origin.is_local())
        .collect();

    let mut content = column![].spacing(12.0).width(Length::Fill);

    if library_total > 0 {
        content = content.push(
            row![
                common::heading("The library"),
                text(format!("{} of {}", library.len(), library_total))
                    .size(10.5)
                    .color(theme::TEXT_DIM),
                Space::new().width(Length::Fill),
            ]
            .spacing(10.0)
            .align_y(Alignment::Center),
        );
        if !tags.is_empty() {
            content = content.push(filter_bar(home_state.active_tag.as_deref(), &tags));
        }
        let list = if library.is_empty() {
            no_matches()
        } else {
            grid(&library, columns_for(home_state.window_width), home_state)
        };
        content = content.push(list);
    }

    if !mine.is_empty() {
        content = content.push(own_slider(home_state, &mine));
    }

    content.into()
}

/// A horizontal shelf under the catalogue, only for the stories this player owns.
fn own_slider<'a>(home_state: &'a State, mine: &[&'a AdventureSummary]) -> Element<'a, Message> {
    let mut cards = row![].spacing(GRID_SPACING);
    for adventure in mine {
        cards = cards.push(grid_card(
            adventure,
            home_state.catalogue.lore_image(adventure.id),
            home_state.adventure_menu == Some(adventure.id),
            home_state.shows_export(&adventure.provenance.author),
        ));
    }

    column![
        row![
            common::heading("Your adventures"),
            Space::new().width(Length::Fill),
            text(format!("{} yours", mine.len()))
                .size(10.5)
                .color(theme::TEXT_DIM),
        ]
        .align_y(Alignment::Center)
        .width(Length::Fill),
        common::scroll_strip(container(cards).padding(iced::Padding::ZERO.bottom(10.0)))
            .width(Length::Fill)
            .height(Length::Shrink),
    ]
    .spacing(10.0)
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
    home_state: &'a State,
) -> Element<'a, Message> {
    let mut rows = column![].spacing(GRID_SPACING).width(Length::Fill);

    for chunk in adventures.chunks(columns) {
        let mut line = row![].spacing(GRID_SPACING).width(Length::Fill);

        for adventure in chunk {
            line = line.push(grid_card(
                adventure,
                home_state.catalogue.lore_image(adventure.id),
                home_state.adventure_menu == Some(adventure.id),
                home_state.shows_export(&adventure.provenance.author),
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
    menu_open: bool,
    can_export: bool,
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

    let card = mouse_area(
        container(column![banner, body])
            .width(Length::Fill)
            .height(Length::Fill)
            .clip(true)
            .style(theme::shelf_card(hue, 0.0)),
    )
    .on_press(Message::OpenAdventurePreview(adventure.id));

    let mut controls = column![
        button(text("⋯").size(14.0))
            .padding([2.0, 7.0])
            .style(theme::back_button)
            .on_press(Message::AdventureMenuToggled(adventure.id))
    ]
    .spacing(4.0)
    .align_x(Alignment::End);

    if menu_open {
        controls = controls.push(adventure_menu(adventure, can_export));
    }

    let overlay = container(controls)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::End)
        .align_y(Alignment::Start)
        .padding([5.0, 6.0]);

    container(stack([card.into(), overlay.into()]))
        .width(Length::Fixed(GRID_CARD_WIDTH))
        .height(Length::Fixed(GRID_CARD_HEIGHT))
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

// --- update notice ---------------------------------------------------------

pub fn update_banner(home_state: &State) -> Element<'_, Message> {
    let mut line = row![].spacing(10.0).align_y(Alignment::Center);

    if home_state.update_installed {
        line = line.push(
            text("Update installed")
                .size(11.5)
                .color(theme::GOLD)
                .font(common::semibold()),
        );
        line = line.push(
            text("Restart to apply.")
                .size(11.5)
                .color(theme::TEXT_MUTED),
        );
        line = line.push(Space::new().width(Length::Fill));
        line = line.push(
            button(text("Restart").size(11.5))
                .padding([4.0, 12.0])
                .style(theme::send_button)
                .on_press(Message::RestartRequested),
        );
    } else if home_state.updating_update {
        line = line.push(
            text("Updating Living Voices…")
                .size(11.5)
                .color(theme::GOLD)
                .font(common::semibold()),
        );
    } else if let Some(error) = home_state.update_error.as_deref() {
        line = line.push(
            text("Update failed")
                .size(11.5)
                .color(theme::ROSE)
                .font(common::semibold()),
        );
        line = line.push(text(error).size(11.5).color(theme::TEXT_MUTED));
        line = line.push(Space::new().width(Length::Fill));
        line = line.push(
            button(text("Retry").size(11.5))
                .padding([4.0, 12.0])
                .style(theme::back_button)
                .on_press(Message::UpdateRequested),
        );
        line = line.push(dismiss_update_button());
    } else if let Some(update) = home_state.available_update.as_ref() {
        let changes = update
            .changes()
            .iter()
            .map(|change| change.label())
            .collect::<Vec<_>>()
            .join(", ");
        let detail = if update.app_changed {
            format!("Living Voices {} — {changes}", update.manifest.app.version)
        } else {
            format!("New engines — {changes}")
        };
        line = line.push(
            text("Update available")
                .size(11.5)
                .color(theme::GOLD)
                .font(common::semibold()),
        );
        line = line.push(text(detail).size(11.5).color(theme::TEXT_MUTED));
        line = line.push(Space::new().width(Length::Fill));
        line = line.push(
            button(text("Update").size(11.5))
                .padding([4.0, 12.0])
                .style(theme::send_button)
                .on_press(Message::UpdateRequested),
        );
        line = line.push(dismiss_update_button());
    }

    container(line)
        .padding([7.0, 12.0])
        .width(Length::Fill)
        .style(move |_theme| theme::callout(theme::GOLD, 0.75))
        .into()
}

fn dismiss_update_button() -> Element<'static, Message> {
    button(text("×").size(14.0))
        .padding([2.0, 8.0])
        .style(theme::back_button)
        .on_press(Message::UpdateDismissed)
        .into()
}

// --- the username pop-up --------------------------------------------------

pub fn username_popup(home_state: &State) -> Element<'_, Message> {
    let card = container(
        column![
            common::eyebrow("your name"),
            text("Who is telling the story?")
                .size(26.0)
                .color(theme::GOLD)
                .font(common::brand()),
            text("This name signs the adventures you build. Change it whenever you like.")
                .size(12.0)
                .color(theme::TEXT_MUTED)
                .width(Length::Fill)
                .wrapping(Wrapping::Word),
            text_input("Your name", &home_state.username_draft)
                .on_input(Message::UsernameChanged)
                .on_submit(Message::UsernameSubmitted)
                .padding([11.0, 13.0])
                .size(13.0)
                .style(theme::composer),
            row![
                button(text("Cancel").size(12.5))
                    .padding([9.0, 16.0])
                    .style(theme::back_button)
                    .on_press(Message::UsernameCancelled),
                Space::new().width(Length::Fill),
                button(text("Save").size(13.0))
                    .padding([10.0, 22.0])
                    .style(theme::send_button)
                    .on_press(Message::UsernameSubmitted),
            ]
            .width(Length::Fill)
            .align_y(Alignment::Center),
        ]
        .spacing(12.0)
        .width(Length::Fill),
    )
    .padding(24.0)
    .width(Length::Fixed(460.0))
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
    .on_press(Message::UsernameCancelled)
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

// --- the import package pop-up ---------------------------------------------

// TODO: improve readability
pub fn import_popup(home_state: &State) -> Element<'_, Message> {
    let loading = home_state.import_loading_name;
    let importing = home_state.importing;
    let taken = home_state.import_name_taken;
    let status = home_state.import_status.as_deref();
    let package = Path::new(&home_state.import_path)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| home_state.import_path.clone());

    let heading = if importing {
        "Importing the package"
    } else if loading {
        "Reading the package"
    } else {
        "Import an adventure"
    };

    let mut card = column![
        common::eyebrow("an imported tale"),
        text(heading)
            .size(26.0)
            .color(theme::GOLD)
            .font(common::brand()),
        text(format!("Package: {package}"))
            .size(12.5)
            .color(theme::TEXT_MUTED)
            .width(Length::Fill)
            .wrapping(Wrapping::Word),
    ]
    .spacing(12.0)
    .width(Length::Fill);

    if loading {
        card = card.push(
            text("Reading the adventure's title from the package…")
                .size(12.0)
                .color(theme::TEXT_DIM)
                .width(Length::Fill)
                .wrapping(Wrapping::Word),
        );
    } else {
        card = card.push(
            text("Name")
                .size(12.0)
                .color(theme::TEXT_MUTED)
                .width(Length::Fill)
                .wrapping(Wrapping::Word),
        );
        card = card.push(
            text_input("The imported adventure's title", &home_state.import_name)
                .on_input(Message::ImportNameChanged)
                .on_submit(Message::ImportSubmitted)
                .padding([11.0, 13.0])
                .size(13.0)
                .style(move |style_theme, input_status| {
                    if taken {
                        theme::invalid_composer(style_theme, input_status)
                    } else {
                        theme::composer(style_theme, input_status)
                    }
                }),
        );
        if taken {
            card = card.push(
                text("That name is already in your library. Pick a different one to import.")
                    .size(11.5)
                    .color(theme::ROSE)
                    .width(Length::Fill)
                    .wrapping(Wrapping::Word),
            );
        }
    }

    if importing {
        card = card.push(
            text("Unpacking the cast, lore and pages…")
                .size(12.0)
                .color(theme::TEXT_DIM)
                .width(Length::Fill)
                .wrapping(Wrapping::Word),
        );
    }

    if let Some(status) = status {
        card = card.push(
            text(status.to_string())
                .size(11.5)
                .color(theme::ROSE)
                .width(Length::Fill)
                .wrapping(Wrapping::Word),
        );
    }

    if importing {
        card = card.push(
            row![
                Space::new().width(Length::Fill),
                button(text("Importing…").size(13.0))
                    .padding([10.0, 22.0])
                    .style(theme::send_button),
            ]
            .width(Length::Fill)
            .align_y(Alignment::Center),
        );
    } else if loading {
        card = card.push(
            row![
                button(text("Close").size(12.5))
                    .padding([9.0, 16.0])
                    .style(theme::back_button)
                    .on_press(Message::ImportCancelled),
                Space::new().width(Length::Fill),
            ]
            .width(Length::Fill)
            .align_y(Alignment::Center),
        );
    } else {
        let confirm = if !taken && !home_state.import_name.trim().is_empty() {
            button(text("Import").size(13.0))
                .padding([10.0, 22.0])
                .style(theme::send_button)
                .on_press(Message::ImportSubmitted)
        } else {
            button(text("Import").size(13.0))
                .padding([10.0, 22.0])
                .style(theme::send_button)
        };
        card = card.push(
            row![
                button(text("Close").size(12.5))
                    .padding([9.0, 16.0])
                    .style(theme::back_button)
                    .on_press(Message::ImportCancelled),
                Space::new().width(Length::Fill),
                confirm,
            ]
            .width(Length::Fill)
            .align_y(Alignment::Center),
        );
    }

    let card = container(card.padding(24.0).width(Length::Fill))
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
    .on_press(Message::ImportCancelled)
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
