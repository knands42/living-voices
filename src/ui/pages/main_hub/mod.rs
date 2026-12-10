mod body;
mod header;
mod preview;

use iced::widget::image;
use iced::widget::{Stack, column, container};
use iced::{Element, Length, Task};
use uuid::Uuid;

use crate::backend::application::adventure_manager::{AdventureManager, AdventureManagerError};
use crate::backend::application::gallery::adventure_gallery::AdventureGallery;
use crate::backend::application::gallery::character_gallery::CharacterGallery;
use crate::backend::domain::adventure::{
    Adventure, AdventureStatus, AdventureSummary, OngoingAdventure,
};
use crate::backend::domain::character::ImageFraming;
use crate::ui::layout;
use crate::ui::pages::main_hub::body::{body, new_adventure_popup};
use crate::ui::pages::main_hub::header::header;
use crate::ui::pages::main_hub::preview::{
    AdventurePreview, PreviewCast, PreviewState, adventure_preview_popup,
};
use crate::ui::pages::{Event, Page};
use crate::ui::task::on_tokio;
use crate::ui::{common, theme};

#[derive(Debug, Clone, Default)]
pub struct AdventureCreationDraft {
    title: String,
    headline: String,
}

#[derive(Debug, Clone)]
pub enum Message {
    Refresh,
    AdventuresLoaded(Vec<AdventureSummary>),
    ShelfLoaded(Vec<OngoingAdventure>),
    SetupRequested,
    OpenAdventurePreview(Uuid),
    OpenAdventure(Uuid),
    SearchChanged(String),
    TagSelected(Option<String>),
    AdventureDraftRequested,
    AdventureDraftTitleChanged(String),
    AdventureDraftHeadlineChanged(String),
    AdventureDraftCancelled,
    AdventureDraftSubmitted,
    AdventureDraftCreated(Result<Adventure, String>),
    AdventurePreviewLoaded {
        token: u64,
        preview: Result<AdventurePreview, String>,
    },
    AdventurePreviewClosed,
    Noop,
}

#[derive(Debug, Clone, Default)]
pub struct Catalogue {
    adventures: Vec<AdventureSummary>,
    shelf: Vec<OngoingAdventure>,
}

pub struct State {
    catalogue: Catalogue,
    handle: tokio::runtime::Handle,
    adventure_manager: AdventureManager,
    adventure_gallery: AdventureGallery,
    character_gallery: CharacterGallery,
    query: String,
    active_tag: Option<String>,
    adventure_draft_open: bool,
    new_adventure_draft: AdventureCreationDraft,
    preview: Option<PreviewState>,
    preview_token: u64,
    window_width: f32,
    window_height: f32,
}

impl State {
    pub fn boot(
        adventure_manager: AdventureManager,
        adventure_gallery: AdventureGallery,
        character_gallery: CharacterGallery,
        handle: tokio::runtime::Handle,
    ) -> (Self, Task<Message>) {
        let state = Self {
            catalogue: Catalogue::default(),
            handle,
            adventure_manager,
            adventure_gallery,
            character_gallery,
            query: String::new(),
            active_tag: None,
            adventure_draft_open: false,
            new_adventure_draft: AdventureCreationDraft::default(),
            preview: None,
            preview_token: 0,
            window_width: layout::DEFAULT_WINDOW.width,
            window_height: layout::DEFAULT_WINDOW.height,
        };
        let task = state.load();
        (state, task)
    }

    pub fn set_window_size(&mut self, window_width: f32, window_height: f32) {
        self.window_width = window_width;
        self.window_height = window_height;
    }

    pub fn update(&mut self, message: Message) -> (Task<Message>, Event) {
        match message {
            Message::Refresh => return (self.load(), Event::None),
            Message::AdventuresLoaded(adventures) => self.catalogue.adventures = adventures,
            Message::ShelfLoaded(shelf) => self.catalogue.shelf = shelf,
            Message::SetupRequested => return (Task::none(), Event::Show(Page::Setup)),
            Message::OpenAdventurePreview(adventure_id) => {
                self.preview_token += 1;
                self.preview = Some(PreviewState::Loading);
                return (
                    self.load_preview(self.preview_token, adventure_id),
                    Event::None,
                );
            }
            Message::OpenAdventure(adventure_id) => {
                self.preview = None;
                self.preview_token += 1;
                return (Task::none(), self.opened(adventure_id));
            }
            Message::AdventurePreviewLoaded { token, preview } => {
                if token != self.preview_token {
                    return (Task::none(), Event::None);
                }
                self.preview = Some(match preview {
                    Ok(preview) => PreviewState::Ready(preview),
                    Err(error) => PreviewState::Failed(error),
                });
            }
            Message::AdventurePreviewClosed => {
                self.preview = None;
                self.preview_token += 1;
            }
            Message::SearchChanged(query) => self.query = query,
            Message::TagSelected(tag) => self.active_tag = tag,
            Message::AdventureDraftRequested => {
                self.adventure_draft_open = true;
                self.new_adventure_draft = AdventureCreationDraft::default();
            }
            Message::AdventureDraftTitleChanged(title) => self.new_adventure_draft.title = title,
            Message::AdventureDraftHeadlineChanged(headline) => {
                self.new_adventure_draft.headline = headline;
            }
            Message::AdventureDraftCancelled => {
                self.adventure_draft_open = false;
                self.new_adventure_draft = AdventureCreationDraft::default();
            }
            Message::AdventureDraftSubmitted => {
                let draft = std::mem::take(&mut self.new_adventure_draft);
                self.adventure_draft_open = false;
                return (self.create_adventure(draft), Event::None);
            }
            Message::AdventureDraftCreated(result) => match result {
                Ok(adventure) => return (self.load(), Event::OpenBuilder(adventure.id)),
                Err(err) => log::error!("could not create adventure: {err}"),
            },
            Message::Noop => {}
        }

        (Task::none(), Event::None)
    }

    pub fn view(&self) -> Element<'_, Message> {
        let page = container(
            column![header(self), body(self)]
                .spacing(14.0)
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .padding([18.0, 22.0])
        .width(Length::Fill)
        .height(Length::Fill)
        .style(theme::page)
        .into();

        if self.adventure_draft_open {
            Stack::with_children([page, new_adventure_popup(self)]).into()
        } else if self.preview.is_some() {
            Stack::with_children([page, adventure_preview_popup(self)]).into()
        } else {
            page
        }
    }

    fn opened(&self, adventure_id: Uuid) -> Event {
        match self
            .catalogue
            .adventures
            .iter()
            .find(|adventure| adventure.id == adventure_id)
        {
            Some(adventure) if adventure.status == AdventureStatus::Draft => {
                Event::OpenBuilder(adventure_id)
            }
            _ => Event::OpenChat(adventure_id),
        }
    }

    fn load(&self) -> Task<Message> {
        let handle = self.handle.clone();
        let adventure_manager = self.adventure_manager.clone();

        Task::batch([
            Task::perform(
                on_tokio(handle.clone(), {
                    let adventure_manager = adventure_manager.clone();
                    async move { adventure_manager.get_adventures_summaries().await }
                }),
                |result| Message::AdventuresLoaded(loaded(result, "adventure summaries")),
            ),
            Task::perform(
                on_tokio(handle, async move {
                    adventure_manager.get_ongoing_adventures().await
                }),
                |result| Message::ShelfLoaded(loaded(result, "ongoing adventures")),
            ),
        ])
    }

    fn create_adventure(&self, draft: AdventureCreationDraft) -> Task<Message> {
        let handle = self.handle.clone();
        let adventure_manager = self.adventure_manager.clone();

        Task::perform(
            on_tokio(handle, async move {
                adventure_manager
                    .create_adventure(draft.title, draft.headline, String::new())
                    .await
            }),
            |result| {
                let created = match result {
                    Some(Ok(adventure)) => Ok(adventure),
                    Some(Err(err)) => Err(err.to_string()),
                    None => Err("adventure creation task failed".to_string()),
                };
                Message::AdventureDraftCreated(created)
            },
        )
    }

    fn load_preview(&self, token: u64, adventure_id: Uuid) -> Task<Message> {
        let handle = self.handle.clone();
        let adventure_manager = self.adventure_manager.clone();
        let adventure_gallery = self.adventure_gallery.clone();
        let character_gallery = self.character_gallery.clone();

        Task::perform(
            on_tokio(handle, async move {
                let adventure = adventure_manager
                    .get_adventure(adventure_id)
                    .await
                    .map_err(|err| err.to_string())?;

                let lore_image = adventure_gallery
                    .lore_image(&adventure)
                    .map(image::Handle::from_path);

                let cast = common::cast_order(&adventure.characters)
                    .into_iter()
                    .filter(|(_, character)| !character.is_player)
                    .map(|(_, character)| PreviewCast {
                        name: character.name.clone(),
                        headline: character.headline.clone(),
                        is_player: character.is_player,
                        portrait: character_gallery
                            .latest(&adventure.title, character, ImageFraming::Portrait)
                            .map(image::Handle::from_path),
                    })
                    .collect();

                Ok(AdventurePreview {
                    adventure,
                    lore_image,
                    cast,
                })
            }),
            move |result| Message::AdventurePreviewLoaded {
                token,
                preview: match result {
                    Some(Ok(preview)) => Ok(preview),
                    Some(Err(error)) => Err(error),
                    None => Err("adventure preview task failed".to_string()),
                },
            },
        )
    }
}

fn loaded<T: Default>(result: Option<Result<T, AdventureManagerError>>, what: &'static str) -> T {
    match result {
        Some(Ok(items)) => items,
        Some(Err(err)) => {
            log::error!("could not load {what}: {err}");
            T::default()
        }
        None => T::default(),
    }
}
