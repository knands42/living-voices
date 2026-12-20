mod body;
mod header;
mod preview;

use std::collections::HashMap;
use std::path::PathBuf;

use iced::futures::SinkExt;
use iced::futures::channel::mpsc::Sender;
use iced::widget::image;
use iced::widget::{Stack, column, container, text};
use iced::{Element, Length, Task};
use uuid::Uuid;

use crate::backend::application::adventure_manager::{AdventureManager, AdventureManagerError};
use crate::backend::application::document::schema_exporter::SchemaExporter;
use crate::backend::application::document::schema_importer::SchemaImporter;
use crate::backend::application::engines::EnginesHandle;
use crate::backend::application::gallery::adventure_gallery::AdventureGallery;
use crate::backend::application::gallery::character_gallery::CharacterGallery;
use crate::backend::application::managers::user_manager::UserManager;
use crate::backend::domain::adventure::{
    Adventure, AdventureStatus, AdventureSummary, OngoingAdventure,
};
use crate::backend::domain::character::ImageFraming;
use crate::provision::manifest::update::{CHECK_INTERVAL, UpdateAvailable, UpdateCoordinator};
use crate::ui::layout;
use crate::ui::pages::main_hub::body::{
    body, import_popup, new_adventure_popup, update_banner, username_popup,
};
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
    AdventuresLoaded {
        adventures: Vec<AdventureSummary>,
        lore_images: Vec<(Uuid, PathBuf)>,
    },
    ShelfLoaded(Vec<OngoingAdventure>),
    AdventureMenuToggled(Uuid),
    AdventureDelete(Uuid),
    AdventureDeleted(Result<(), String>),
    SessionMenuToggled(Uuid),
    SessionReset {
        adventure_id: Uuid,
        session_id: Uuid,
    },
    SessionDelete {
        adventure_id: Uuid,
        session_id: Uuid,
    },
    SessionResetDone(Result<(), String>),
    SessionDeleted(Result<(), String>),
    PlayerLoaded(String),
    SetupRequested,
    OpenAdventurePreview(Uuid),
    OpenAdventure(Uuid),
    OpenSession {
        adventure_id: Uuid,
        session_id: Uuid,
    },
    EditAdventure(Uuid),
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
    AdventureDuplicated(Result<Uuid, String>),
    ExportAdventure(Uuid),
    AdventureExported(Result<PathBuf, String>),
    ImportRequested,
    ImportFilePicked(Option<String>),
    ImportNameLoaded(Result<String, String>),
    ImportNameChanged(String),
    ImportNameChecked {
        token: u64,
        taken: Result<bool, String>,
    },
    ImportNameTaken,
    ImportSubmitted,
    ImportCancelled,
    ImportFinished(Result<Uuid, String>),
    UsernameRequested,
    UsernameChanged(String),
    UsernameSubmitted,
    UsernameCancelled,
    UsernameSaved(Result<String, String>),
    CheckForUpdate,
    UpdateChecked(Result<Option<UpdateAvailable>, String>),
    UpdateRequested,
    UpdateFinished(Result<(), String>),
    UpdateDismissed,
    RestartRequested,
    Escape,
    Noop,
}

enum SubmitImport {
    Imported(Uuid),
    NameTaken,
    Failed(String),
}

#[derive(Clone, Default)]
pub struct Catalogue {
    adventures: Vec<AdventureSummary>,
    shelf: Vec<OngoingAdventure>,
    lore_images: HashMap<Uuid, image::Handle>,
}

impl Catalogue {
    pub(super) fn lore_image(&self, adventure_id: Uuid) -> Option<&image::Handle> {
        self.lore_images.get(&adventure_id)
    }

    pub(super) fn is_started(&self, adventure_id: Uuid) -> bool {
        self.shelf
            .iter()
            .any(|entry| entry.adventure.id == adventure_id)
    }
}

/// Below this the hub drops the side rail and folds its action into the header.
pub(super) const RAIL_HIDDEN_BELOW: f32 = 1024.0;

pub struct State {
    catalogue: Catalogue,
    handle: tokio::runtime::Handle,
    adventure_manager: AdventureManager,
    user_manager: UserManager,
    schema_exporter: SchemaExporter,
    schema_importer: SchemaImporter,
    adventure_gallery: AdventureGallery,
    character_gallery: CharacterGallery,
    query: String,
    active_tag: Option<String>,
    adventure_draft_open: bool,
    new_adventure_draft: AdventureCreationDraft,
    preview: Option<PreviewState>,
    preview_token: u64, // TODO: Why this token is needed?
    adventure_menu: Option<Uuid>,
    session_menu: Option<Uuid>,
    username: String,
    username_open: bool,
    username_draft: String,
    export_status: Option<String>,
    import_open: bool,
    import_path: String,
    import_name: String,
    import_name_taken: bool,
    import_loading_name: bool,
    import_name_token: u64,
    import_status: Option<String>,
    importing: bool,
    updater: UpdateCoordinator,
    engines: EnginesHandle,
    checking_update: bool,
    available_update: Option<UpdateAvailable>,
    updating_update: bool,
    update_installed: bool,
    update_error: Option<String>,
    update_dismissed: bool,
    window_width: f32,
    window_height: f32,
}

impl State {
    pub fn boot(
        adventure_manager: AdventureManager,
        user_manager: UserManager,
        schema_exporter: SchemaExporter,
        schema_importer: SchemaImporter,
        adventure_gallery: AdventureGallery,
        character_gallery: CharacterGallery,
        updater: UpdateCoordinator,
        engines: EnginesHandle,
        handle: tokio::runtime::Handle,
    ) -> (Self, Task<Message>) {
        let state = Self {
            catalogue: Catalogue::default(),
            handle,
            adventure_manager,
            user_manager,
            schema_exporter,
            schema_importer,
            adventure_gallery,
            character_gallery,
            query: String::new(),
            active_tag: None,
            adventure_draft_open: false,
            new_adventure_draft: AdventureCreationDraft::default(),
            preview: None,
            preview_token: 0,
            adventure_menu: None,
            session_menu: None,
            username: String::new(),
            username_open: false,
            username_draft: String::new(),
            export_status: None,
            import_open: false,
            import_path: String::new(),
            import_name: String::new(),
            import_name_taken: false,
            import_loading_name: false,
            import_name_token: 0,
            import_status: None,
            importing: false,
            updater,
            engines,
            checking_update: false,
            available_update: None,
            updating_update: false,
            update_installed: false,
            update_error: None,
            update_dismissed: false,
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
            Message::AdventuresLoaded {
                adventures,
                lore_images,
            } => {
                if let Some(open) = self.adventure_menu
                    && !adventures.iter().any(|adventure| adventure.id == open)
                {
                    self.adventure_menu = None;
                }
                self.catalogue.adventures = adventures;
                self.catalogue.lore_images = lore_images
                    .into_iter()
                    .map(|(id, path)| (id, image::Handle::from_path(path)))
                    .collect();
            }
            Message::ShelfLoaded(shelf) => {
                if let Some(open) = self.session_menu
                    && !shelf.iter().any(|entry| entry.session_id == open)
                {
                    self.session_menu = None;
                }
                self.catalogue.shelf = shelf;
            }
            Message::AdventureMenuToggled(adventure_id) => {
                self.session_menu = None;
                self.adventure_menu =
                    (self.adventure_menu != Some(adventure_id)).then_some(adventure_id);
            }
            Message::AdventureDelete(adventure_id) => {
                self.adventure_menu = None;
                return (self.delete_adventure(adventure_id), Event::None);
            }
            Message::AdventureDeleted(result) => match result {
                Ok(()) => return (self.load(), Event::None),
                Err(error) => log::error!("could not delete adventure: {error}"),
            },
            Message::SessionMenuToggled(session_id) => {
                self.adventure_menu = None;
                self.session_menu = (self.session_menu != Some(session_id)).then_some(session_id);
            }
            Message::SessionReset {
                adventure_id,
                session_id,
            } => {
                self.session_menu = None;
                return (self.reset_session(adventure_id, session_id), Event::None);
            }
            Message::SessionDelete {
                adventure_id,
                session_id,
            } => {
                self.session_menu = None;
                return (self.delete_session(adventure_id, session_id), Event::None);
            }
            Message::SessionResetDone(result) => match result {
                Ok(()) => return (self.load(), Event::None),
                Err(error) => log::error!("could not reset session: {error}"),
            },
            Message::SessionDeleted(result) => match result {
                Ok(()) => return (self.load(), Event::None),
                Err(error) => log::error!("could not delete session: {error}"),
            },
            Message::PlayerLoaded(username) => self.username = username,
            Message::SetupRequested => return (Task::none(), Event::Show(Page::Setup)),
            Message::OpenAdventurePreview(adventure_id) => {
                self.preview_token += 1;
                self.preview = Some(PreviewState::Loading);
                self.export_status = None;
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
            Message::OpenSession {
                adventure_id,
                session_id,
            } => {
                self.preview = None;
                self.preview_token += 1;
                return (
                    Task::none(),
                    Event::OpenChat {
                        adventure_id,
                        session_id: Some(session_id),
                    },
                );
            }
            Message::EditAdventure(adventure_id) => {
                let is_draft = self
                    .catalogue
                    .adventures
                    .iter()
                    .find(|adventure| adventure.id == adventure_id)
                    .is_some_and(|adventure| adventure.status == AdventureStatus::Draft);

                if is_draft {
                    self.preview = None;
                    self.preview_token += 1;
                    return (Task::none(), Event::OpenBuilder(adventure_id));
                }

                self.export_status = Some("Duplicating into a new draft…".to_string());
                return (self.duplicate_adventure(adventure_id), Event::None);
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
                self.export_status = None;
            }
            Message::AdventureDuplicated(result) => match result {
                Ok(adventure_id) => {
                    self.preview = None;
                    self.preview_token += 1;
                    self.export_status = None;
                    return (Task::none(), Event::OpenBuilder(adventure_id));
                }
                Err(error) => {
                    self.export_status = Some(format!("Could not duplicate the adventure: {error}"))
                }
            },
            Message::ExportAdventure(adventure_id) => {
                self.export_status = None;
                return (self.export_adventure(adventure_id), Event::None);
            }
            Message::AdventureExported(result) => {
                self.export_status = Some(match result {
                    Ok(path) => format!("Exported to {}", path.display()),
                    Err(error) => format!("Could not export: {error}"),
                });
            }
            Message::ImportRequested => {
                if self.importing || self.import_loading_name {
                    return (Task::none(), Event::None);
                }
                self.import_open = false;
                self.import_path.clear();
                self.import_name.clear();
                self.import_name_taken = false;
                self.import_loading_name = false;
                self.import_status = None;
                self.importing = false;
                self.import_name_token += 1;
                return (self.pick_import_file(), Event::None);
            }
            Message::ImportFilePicked(file) => match file {
                Some(path) if !path.trim().is_empty() => {
                    self.import_path = path;
                    self.import_open = true;
                    self.import_name.clear();
                    self.import_name_taken = false;
                    self.import_loading_name = true;
                    self.import_status = None;
                    self.importing = false;
                    self.import_name_token += 1;
                    return (self.read_import_name(self.import_path.clone()), Event::None);
                }
                _ => {
                    self.importing = false;
                    self.import_loading_name = false;
                    self.import_path.clear();
                }
            },
            Message::ImportNameLoaded(result) => {
                if !self.import_open || !self.import_loading_name {
                    return (Task::none(), Event::None);
                }
                self.import_loading_name = false;
                match result {
                    Ok(name) => {
                        self.import_name = name;
                        self.import_status = None;
                        self.import_name_token += 1;
                        let token = self.import_name_token;
                        return (
                            self.check_import_name(token, self.import_name.clone()),
                            Event::None,
                        );
                    }
                    Err(error) => {
                        self.import_status = Some(format!("Could not read the package: {error}"));
                    }
                }
            }
            Message::ImportNameChanged(name) => {
                self.import_name = name;
                self.import_status = None;
                self.import_name_taken = false;
                self.import_name_token += 1;
            }
            Message::ImportNameChecked { token, taken } => {
                if token != self.import_name_token || self.importing {
                    return (Task::none(), Event::None);
                }
                match taken {
                    Ok(taken) => self.import_name_taken = taken,
                    Err(error) => log::warn!("could not check the adventure name: {error}"),
                }
            }
            Message::ImportNameTaken => {
                self.importing = false;
                self.import_name_taken = true;
                self.import_status = None;
            }
            Message::ImportSubmitted => {
                if self.importing || self.import_loading_name {
                    return (Task::none(), Event::None);
                }
                let name = self.import_name.trim().to_string();
                if name.is_empty() {
                    self.import_status = Some("Give the adventure a name to import.".to_string());
                    return (Task::none(), Event::None);
                }
                if self.import_name_taken {
                    return (Task::none(), Event::None);
                }
                self.importing = true;
                self.import_status = None;
                self.import_name_token += 1;
                return (self.submit_import(name), Event::None);
            }
            Message::ImportCancelled => {
                if !self.importing {
                    self.import_open = false;
                    self.import_path.clear();
                    self.import_name.clear();
                    self.import_name_taken = false;
                    self.import_loading_name = false;
                    self.import_status = None;
                    self.import_name_token += 1;
                }
            }
            Message::ImportFinished(result) => {
                self.importing = false;
                match result {
                    Ok(id) => {
                        log::info!("imported adventure {id}");
                        self.import_open = false;
                        self.import_path.clear();
                        self.import_name.clear();
                        self.import_name_taken = false;
                        self.import_loading_name = false;
                        self.import_status = None;
                        self.import_name_token += 1;
                        return (self.load(), Event::None);
                    }
                    Err(error) => self.import_status = Some(format!("Import failed: {error}")),
                }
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
            Message::UsernameRequested => {
                self.username_open = true;
                self.username_draft = self.username.clone();
            }
            Message::UsernameChanged(username) => self.username_draft = username,
            Message::UsernameSubmitted => {
                self.username_open = false;
                let username = self.username_draft.clone();
                return (self.save_username(username), Event::None);
            }
            Message::UsernameCancelled => {
                self.username_open = false;
                self.username_draft.clear();
            }
            Message::UsernameSaved(result) => match result {
                Ok(username) => {
                    self.username = username;
                    self.username_draft.clear();
                }
                Err(error) => log::error!("could not save username: {error}"),
            },
            Message::CheckForUpdate => {
                if self.checking_update || self.updating_update || self.update_installed {
                    return (Task::none(), Event::None);
                }
                self.checking_update = true;
                return (self.check_update(), Event::None);
            }
            Message::UpdateChecked(result) => {
                self.checking_update = false;
                if self.updating_update || self.update_installed {
                    return (Task::none(), Event::None);
                }
                match result {
                    Ok(Some(update)) => {
                        if self.available_update.as_ref() != Some(&update) {
                            self.update_dismissed = false;
                        }
                        let changes = update
                            .changes()
                            .iter()
                            .map(|change| change.label())
                            .collect::<Vec<_>>()
                            .join(", ");
                        log::info!("update available: {changes}");
                        self.available_update = Some(update);
                    }
                    Ok(None) => {
                        self.available_update = None;
                        self.update_dismissed = false;
                    }
                    Err(error) => log::debug!("could not check for updates: {error}"),
                }
            }
            Message::UpdateRequested => {
                if self.updating_update || self.update_installed {
                    return (Task::none(), Event::None);
                }
                let Some(update) = self.available_update.clone() else {
                    return (Task::none(), Event::None);
                };
                self.updating_update = true;
                self.update_error = None;
                return (self.run_update(update), Event::None);
            }
            Message::UpdateFinished(result) => {
                self.updating_update = false;
                match result {
                    Ok(()) => {
                        self.update_installed = true;
                        self.update_error = None;
                        log::info!("update installed; restart required");
                    }
                    Err(error) => {
                        log::warn!("update failed: {error}");
                        self.update_error = Some(error);
                    }
                }
            }
            Message::UpdateDismissed => {
                self.update_dismissed = true;
                self.update_error = None;
            }
            Message::RestartRequested => restart_app(),
            Message::Escape => {
                if self.username_open {
                    self.username_open = false;
                    self.username_draft.clear();
                } else if self.adventure_draft_open {
                    self.adventure_draft_open = false;
                    self.new_adventure_draft = AdventureCreationDraft::default();
                } else if self.import_open && !self.importing {
                    self.import_open = false;
                    self.import_path.clear();
                    self.import_name.clear();
                    self.import_name_taken = false;
                    self.import_loading_name = false;
                    self.import_status = None;
                    self.import_name_token += 1;
                } else if self.preview.is_some() {
                    self.preview = None;
                    self.preview_token += 1;
                    self.export_status = None;
                } else if self.adventure_menu.is_some() {
                    self.adventure_menu = None;
                } else if self.session_menu.is_some() {
                    self.session_menu = None;
                } else if self.export_status.is_some() {
                    self.export_status = None;
                }
            }
            Message::Noop => {}
        }

        (Task::none(), Event::None)
    }

    pub fn subscription(&self) -> iced::Subscription<Message> {
        iced::Subscription::run(update_stream)
    }

    fn check_update(&self) -> Task<Message> {
        let handle = self.handle.clone();
        let updater = self.updater.clone();

        Task::perform(
            on_tokio(handle, async move {
                updater
                    .check_for_update()
                    .await
                    .map_err(|err| err.to_string())
            }),
            |result| {
                Message::UpdateChecked(match result {
                    Some(result) => result,
                    None => Err("update check task failed".to_string()),
                })
            },
        )
    }

    fn run_update(&self, update: UpdateAvailable) -> Task<Message> {
        let handle = self.handle.clone();
        let updater = self.updater.clone();
        let engines = self.engines.clone();

        Task::perform(
            on_tokio(handle, async move {
                updater
                    .fetch_update(&engines, &update)
                    .await
                    .map(|_| ())
                    .map_err(|err| err.to_string())
            }),
            |result| {
                Message::UpdateFinished(match result {
                    Some(result) => result,
                    None => Err("update task failed".to_string()),
                })
            },
        )
    }

    pub fn view(&self) -> Element<'_, Message> {
        let mut content = column![header(self)];
        if self.update_installed
            || self.updating_update
            || self.update_error.is_some()
            || (!self.update_dismissed && self.available_update.is_some())
        {
            content = content.push(update_banner(self));
        }
        if let Some(status) = self.export_status.as_deref() {
            content = content.push(
                text(status)
                    .size(11.5)
                    .color(theme::TEXT_MUTED)
                    .width(Length::Fill),
            );
        }
        content = content.push(body(self));

        let page = container(
            content
                .spacing(14.0)
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .padding([18.0, 22.0])
        .width(Length::Fill)
        .height(Length::Fill)
        .style(theme::page)
        .into();

        if self.username_open {
            Stack::with_children([page, username_popup(self)]).into()
        } else if self.adventure_draft_open {
            Stack::with_children([page, new_adventure_popup(self)]).into()
        } else if self.import_open {
            Stack::with_children([page, import_popup(self)]).into()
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
            _ => Event::OpenChat {
                adventure_id,
                session_id: None,
            },
        }
    }

    pub(super) fn is_mine(&self, author: &str) -> bool {
        author == self.username
    }

    /// Until there is a profile page the username is empty and there is no
    /// author to compare against, so export stays visible for every adventure.
    pub(super) fn shows_export(&self, author: &str) -> bool {
        self.username.is_empty() || self.is_mine(author)
    }

    fn load(&self) -> Task<Message> {
        let handle = self.handle.clone();
        let adventure_manager = self.adventure_manager.clone();
        let user_manager = self.user_manager.clone();
        let adventure_gallery = self.adventure_gallery.clone();

        Task::batch([
            Task::perform(
                on_tokio(handle.clone(), {
                    let adventure_manager = adventure_manager.clone();
                    let adventure_gallery = adventure_gallery.clone();
                    async move {
                        let adventures = adventure_manager.get_adventures_summaries().await?;
                        let lore_images = adventures
                            .iter()
                            .filter_map(|adventure| {
                                adventure_gallery
                                    .presentation_image(&adventure.title)
                                    .map(|path| (adventure.id, path))
                            })
                            .collect();
                        Ok((adventures, lore_images))
                    }
                }),
                |result| {
                    let (adventures, lore_images) = loaded(result, "adventure summaries");
                    Message::AdventuresLoaded {
                        adventures,
                        lore_images,
                    }
                },
            ),
            Task::perform(
                on_tokio(handle.clone(), {
                    let adventure_manager = adventure_manager.clone();
                    async move { adventure_manager.get_ongoing_adventures().await }
                }),
                |result| Message::ShelfLoaded(loaded(result, "ongoing adventures")),
            ),
            Task::perform(
                on_tokio(handle, async move { user_manager.get_username().await }),
                |result| Message::PlayerLoaded(loaded(result, "player username")),
            ),
        ])
    }

    fn save_username(&self, username: String) -> Task<Message> {
        let handle = self.handle.clone();
        let user_manager = self.user_manager.clone();

        Task::perform(
            on_tokio(handle, async move {
                user_manager
                    .set_username(&username)
                    .await
                    .map_err(|err| err.to_string())
            }),
            |result| {
                Message::UsernameSaved(match result {
                    Some(Ok(username)) => Ok(username),
                    Some(Err(error)) => Err(error),
                    None => Err("save username task failed".to_string()),
                })
            },
        )
    }

    fn export_adventure(&self, adventure_id: Uuid) -> Task<Message> {
        let handle = self.handle.clone();
        let schema_exporter = self.schema_exporter.clone();

        Task::perform(
            on_tokio(handle, async move {
                schema_exporter
                    .export_adventure(adventure_id)
                    .await
                    .map_err(|err| err.to_string())
            }),
            |result| {
                Message::AdventureExported(match result {
                    Some(Ok(path)) => Ok(path),
                    Some(Err(err)) => Err(err),
                    None => Err("export task failed".to_string()),
                })
            },
        )
    }

    fn pick_import_file(&self) -> Task<Message> {
        Task::perform(
            async move {
                rfd::AsyncFileDialog::new()
                    .set_title("Import an adventure package")
                    .add_filter("Adventure package", &["zip"])
                    .pick_file()
                    .await
                    .map(|file| file.path().to_string_lossy().into_owned())
            },
            Message::ImportFilePicked,
        )
    }

    fn read_import_name(&self, path: String) -> Task<Message> {
        let handle = self.handle.clone();
        let schema_importer = self.schema_importer.clone();
        let path = PathBuf::from(path);

        Task::perform(
            on_tokio(handle, async move {
                schema_importer
                    .get_adventure_name(&path)
                    .map_err(|err| err.to_string())
            }),
            |result| {
                Message::ImportNameLoaded(match result {
                    Some(Ok(name)) => Ok(name),
                    Some(Err(err)) => Err(err),
                    None => Err("name reading task failed".to_string()),
                })
            },
        )
    }

    fn check_import_name(&self, token: u64, name: String) -> Task<Message> {
        let handle = self.handle.clone();
        let adventure_manager = self.adventure_manager.clone();

        Task::perform(
            on_tokio(handle, async move {
                match adventure_manager.get_adventure_by_name(&name).await {
                    Ok(Some(_)) => Ok(true),
                    Ok(None) => Ok(false),
                    Err(err) => Err(err.to_string()),
                }
            }),
            move |result| {
                let taken = match result {
                    Some(taken) => taken,
                    None => Err("name check task failed".to_string()),
                };
                Message::ImportNameChecked { token, taken }
            },
        )
    }

    fn submit_import(&self, name: String) -> Task<Message> {
        let handle = self.handle.clone();
        let adventure_manager = self.adventure_manager.clone();
        let schema_importer = self.schema_importer.clone();
        let path = PathBuf::from(self.import_path.clone());

        Task::perform(
            on_tokio(handle, async move {
                match adventure_manager.get_adventure_by_name(&name).await {
                    Ok(Some(_)) => SubmitImport::NameTaken,
                    Ok(None) => match schema_importer.import_adventure(&path, Some(&name)).await {
                        Ok(id) => SubmitImport::Imported(id),
                        Err(err) => SubmitImport::Failed(err.to_string()),
                    },
                    Err(err) => SubmitImport::Failed(err.to_string()),
                }
            }),
            |result| match result {
                Some(SubmitImport::Imported(id)) => Message::ImportFinished(Ok(id)),
                Some(SubmitImport::NameTaken) => Message::ImportNameTaken,
                Some(SubmitImport::Failed(error)) => Message::ImportFinished(Err(error)),
                None => Message::ImportFinished(Err("import task failed".to_string())),
            },
        )
    }

    fn delete_adventure(&self, adventure_id: Uuid) -> Task<Message> {
        let handle = self.handle.clone();
        let adventure_manager = self.adventure_manager.clone();

        Task::perform(
            on_tokio(handle, async move {
                adventure_manager
                    .delete_adventure(adventure_id)
                    .await
                    .map_err(|err| err.to_string())
            }),
            |result| {
                Message::AdventureDeleted(match result {
                    Some(Ok(())) => Ok(()),
                    Some(Err(error)) => Err(error),
                    None => Err("delete adventure task failed".to_string()),
                })
            },
        )
    }

    fn reset_session(&self, adventure_id: Uuid, session_id: Uuid) -> Task<Message> {
        let handle = self.handle.clone();
        let adventure_manager = self.adventure_manager.clone();

        Task::perform(
            on_tokio(handle, async move {
                adventure_manager
                    .reset_adventure_session(adventure_id, session_id)
                    .await
                    .map_err(|err| err.to_string())
            }),
            |result| {
                Message::SessionResetDone(match result {
                    Some(Ok(())) => Ok(()),
                    Some(Err(error)) => Err(error),
                    None => Err("reset session task failed".to_string()),
                })
            },
        )
    }

    fn delete_session(&self, adventure_id: Uuid, session_id: Uuid) -> Task<Message> {
        let handle = self.handle.clone();
        let adventure_manager = self.adventure_manager.clone();

        Task::perform(
            on_tokio(handle, async move {
                adventure_manager
                    .delete_adventure_session(adventure_id, session_id)
                    .await
                    .map_err(|err| err.to_string())
            }),
            |result| {
                Message::SessionDeleted(match result {
                    Some(Ok(())) => Ok(()),
                    Some(Err(error)) => Err(error),
                    None => Err("delete session task failed".to_string()),
                })
            },
        )
    }

    fn duplicate_adventure(&self, adventure_id: Uuid) -> Task<Message> {
        let handle = self.handle.clone();
        let adventure_manager = self.adventure_manager.clone();

        Task::perform(
            on_tokio(handle, async move {
                adventure_manager
                    .duplicate_adventure(adventure_id)
                    .await
                    .map_err(|err| err.to_string())
            }),
            |result| {
                Message::AdventureDuplicated(match result {
                    Some(Ok(id)) => Ok(id),
                    Some(Err(err)) => Err(err),
                    None => Err("duplicate task failed".to_string()),
                })
            },
        )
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
                    .presentation_image(&adventure.title)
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

// TODO: Move this to the backend and make it dynamic (win|linux)
fn restart_app() -> ! {
    let program = std::env::var_os("APPIMAGE")
        .map(PathBuf::from)
        .or_else(|| std::env::current_exe().ok());
    if let Some(program) = program {
        let _ = std::process::Command::new(program)
            .args(std::env::args_os().skip(1))
            .spawn();
    }
    std::process::exit(0);
}

fn update_stream() -> impl iced::futures::Stream<Item = Message> {
    iced::stream::channel(1, move |mut output: Sender<Message>| async move {
        loop {
            if output.send(Message::CheckForUpdate).await.is_err() {
                break;
            }
            futures_timer::Delay::new(CHECK_INTERVAL).await;
        }
    })
}
