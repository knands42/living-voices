mod cast;
mod composer;
mod header;
mod look;
mod lore;
mod markup;
mod meta;
mod top;
mod transcript;

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Instant;

use iced::futures::SinkExt;
use iced::futures::channel::mpsc::Sender;
use iced::widget::image;
use iced::widget::{
    Space, Stack, button, column, container, mouse_area, opaque, row, stack, text, text_editor,
};
use iced::{Alignment, Background, Element, Length, Task};
use uuid::Uuid;

use crate::core::application::adventure_manager::{
    AdventureManager, AdventureStartEvent, MemorySnapshot,
};
use crate::core::application::gallery::adventure_gallery::AdventureGallery;
use crate::core::application::gallery::character_gallery::CharacterGallery;
use crate::core::application::managers::message::message_manager::{MessageManager, TurnEvent};
use crate::core::application::port::chat_port::{ChatPort, NarratorPort};
use crate::core::application::port::memory_port::{ActCloserPort, MemoryDistillerPort};
use crate::core::domain::adventure::Adventure;
use crate::core::domain::character::{Character, ImageFraming};
use crate::core::domain::memory::{Act, Fact, State as SceneState};
use crate::core::domain::message::Message as MessageLine;
use crate::ui::common;
use crate::ui::pages::chat::header::header;
use crate::ui::pages::chat::meta::meta_rail;
use crate::ui::pages::chat::transcript::transcript;
use crate::ui::pages::{Event, Page};
use crate::ui::task::on_tokio;
use crate::ui::{layout, theme};

const HISTORY_LIMIT: usize = 100;

#[derive(Debug, Clone)]
pub enum Message {
    // page chrome
    BackRequested,
    SetupRequested,
    RevealToggled(layout::Rail),
    RevealClosed,
    Tick,
    Escape,
    Noop,

    // transcript and composer
    InputEdited(text_editor::Action),
    Send,
    RequestNewMessage,

    // cast rail
    CharacterPicked(Uuid),
    CastPreviewClosed,

    // gallery lightbox
    GalleryImageOpened(Uuid, usize),
    PortraitOpened(Uuid),
    GalleryImageStepped(i8),
    CloseImage,

    // lore lightbox
    ToggleLore,
    CloseLore,

    // async landings
    Started {
        token: u64,
        snapshot: MemorySnapshot,
    },
    Loaded {
        token: u64,
        messages: Vec<MessageLine>,
    },
    PortraitsLoaded {
        token: u64,
        paths: Vec<(Uuid, PathBuf)>,
    },
    GalleryLoaded {
        token: u64,
        character_id: Uuid,
        paths: Vec<PathBuf>,
    },
    EnginesReady {
        token: u64,
    },
    Failed {
        token: u64,
        error: String,
    },
    Replied {
        adventure_id: Uuid,
        sent: Result<(), String>,
        messages: Vec<MessageLine>,
        snapshot: MemorySnapshot,
    },
    Beat {
        adventure_id: Uuid,
        message: MessageLine,
    },
}

enum Turn {
    Send(MessageLine),
    Request,
}

/// Points into the gallery already held for one character; stepping only moves
/// the index, no copy of the image list is kept for the lightbox.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GallerySlide {
    pub character_id: Uuid,
    pub index: usize,
}

impl GallerySlide {
    fn stepped(self, len: usize, delta: i8) -> Self {
        if len == 0 {
            return self;
        }

        Self {
            index: (self.index as isize + isize::from(delta)).rem_euclid(len as isize) as usize,
            ..self
        }
    }
}

/// What the image lightbox is showing. A portrait is a single image (no
/// stepping); a gallery entry reuses the pointer into the loaded gallery.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageViewer {
    Portrait(Uuid),
    Gallery(GallerySlide),
}

pub struct OngoingAdventure {
    pub warming: bool,
    pub session_id: Uuid,
    pub adventure: Adventure,
    pub act: Act,
    pub scene_state: SceneState,
    pub facts: Vec<Fact>,
    pub messages: Vec<MessageLine>,
    pub portraits: HashMap<Uuid, image::Handle>,
    pub galleries: HashMap<Uuid, Vec<image::Handle>>,
    pub input_message: String,
    pub draft: text_editor::Content,
    pub awaiting_reply: bool,
    pub reply_error: Option<String>,
    pub lore_open: bool,
    pub cast_selected: Option<Uuid>,
    pub image_viewer: Option<ImageViewer>,
}

impl OngoingAdventure {
    fn new(
        adventure: Adventure,
        act: Act,
        scene_state: SceneState,
        facts: Vec<Fact>,
        messages: Vec<MessageLine>,
        session_id: Uuid,
        warming: bool,
    ) -> Self {
        Self {
            warming,
            session_id,
            adventure,
            act,
            scene_state,
            facts,
            messages,
            portraits: HashMap::new(),
            galleries: HashMap::new(),
            input_message: String::new(),
            draft: text_editor::Content::new(),
            awaiting_reply: false,
            reply_error: None,
            lore_open: false,
            cast_selected: None,
            image_viewer: None,
        }
    }

    fn adventure_id(&self) -> Uuid {
        self.adventure.id
    }

    fn take_outgoing(&mut self) -> Option<MessageLine> {
        let text = self.input_message.trim().to_string();
        if text.is_empty() || self.awaiting_reply || self.warming {
            return None;
        }

        let player = self
            .adventure
            .characters
            .iter()
            .find(|cast| cast.is_player)?;
        let line = MessageLine::new(self.adventure.id, Some(player.id), None, text, false);

        self.reply_error = None;
        self.messages.push(line.clone());
        self.input_message.clear();
        self.draft = text_editor::Content::new();
        self.awaiting_reply = true;

        Some(line)
    }

    fn apply_snapshot(&mut self, snapshot: MemorySnapshot) {
        if let Some(adventure) = snapshot.current_adventure {
            self.adventure = adventure;
        }
        if let Some(act) = snapshot.current_act {
            self.act = act;
        }
        if let Some(scene_state) = snapshot.current_state {
            self.scene_state = scene_state;
        }
        self.facts = snapshot.current_facts;
    }
}

pub struct State<
    C: ChatPort + Clone + 'static,
    N: NarratorPort + Clone + 'static,
    M: MemoryDistillerPort + Clone + 'static,
    A: ActCloserPort + Clone + 'static,
> {
    handle: tokio::runtime::Handle,
    adventure_manager: AdventureManager,
    message_manager: MessageManager<C, N, M, A>,
    gallery: AdventureGallery,
    character_gallery: CharacterGallery,
    lore_image: Option<image::Handle>,
    slide: cast::Slide,
    scene: Option<OngoingAdventure>,
    engines_ready: bool,
    open_error: Option<String>,
    open_token: u64,
    spinner: f32,
    window_width: f32,
    window_height: f32,
    toggle_revealed: Option<layout::Rail>,
}

impl<
    C: ChatPort + Clone + 'static,
    N: NarratorPort + Clone + 'static,
    M: MemoryDistillerPort + Clone + 'static,
    A: ActCloserPort + Clone + 'static,
> State<C, N, M, A>
{
    pub fn boot(
        adventure_manager: AdventureManager,
        message_manager: MessageManager<C, N, M, A>,
        gallery: AdventureGallery,
        character_gallery: CharacterGallery,
        handle: tokio::runtime::Handle,
    ) -> (Self, Task<Message>) {
        (
            Self {
                handle,
                adventure_manager,
                message_manager,
                gallery,
                character_gallery,
                lore_image: None,
                slide: cast::Slide::default(),
                scene: None,
                engines_ready: false,
                open_error: None,
                open_token: 0,
                spinner: 0.0,
                window_width: layout::DEFAULT_WINDOW.width,
                window_height: layout::DEFAULT_WINDOW.height,
                toggle_revealed: None,
            },
            Task::none(),
        )
    }

    pub fn update(&mut self, message: Message) -> (Task<Message>, Event) {
        match message {
            Message::BackRequested => {
                self.open_token += 1;
                return (Task::none(), Event::Show(Page::MainHub));
            }
            Message::SetupRequested => return (Task::none(), Event::Show(Page::Setup)),
            Message::InputEdited(action) => {
                if let Some(scene) = self.scene.as_mut() {
                    scene.draft.perform(action);
                    scene.input_message = scene.draft.text();
                }
            }
            Message::Send => return (self.send(), Event::None),
            Message::RequestNewMessage => return (self.request_new_message(), Event::None),
            Message::CharacterPicked(character_id) => {
                return (self.pick_character(character_id), Event::None);
            }
            Message::CastPreviewClosed => {
                return (self.close_cast_preview(), Event::None);
            }
            Message::GalleryImageOpened(character_id, index) => {
                if let Some(scene) = self.scene.as_mut() {
                    scene.image_viewer = Some(ImageViewer::Gallery(GallerySlide {
                        character_id,
                        index,
                    }));
                }
            }
            Message::PortraitOpened(character_id) => {
                if let Some(scene) = self.scene.as_mut() {
                    scene.image_viewer = Some(ImageViewer::Portrait(character_id));
                }
            }
            Message::GalleryImageStepped(delta) => {
                if let Some(scene) = self.scene.as_mut() {
                    let stepped = match scene.image_viewer {
                        Some(ImageViewer::Gallery(slide)) => scene
                            .galleries
                            .get(&slide.character_id)
                            .map(|images| ImageViewer::Gallery(slide.stepped(images.len(), delta))),
                        _ => None,
                    };
                    if let Some(stepped) = stepped {
                        scene.image_viewer = Some(stepped);
                    }
                }
            }
            Message::CloseImage => {
                if let Some(scene) = self.scene.as_mut() {
                    scene.image_viewer = None;
                }
            }
            Message::RevealToggled(rail) => {
                self.toggle_revealed = (self.toggle_revealed != Some(rail)).then_some(rail);
            }
            Message::RevealClosed => self.toggle_revealed = None,
            Message::Tick => return (self.tick(), Event::None),
            Message::Escape => return (self.escape(), Event::None),
            Message::Noop => {}
            Message::ToggleLore => self.toggle_lore(),
            Message::CloseLore => self.close_lore(),
            Message::Beat {
                adventure_id,
                message,
            } => self.beat(adventure_id, message),
            Message::Replied {
                adventure_id,
                sent,
                messages,
                snapshot,
            } => self.replied(adventure_id, sent, messages, snapshot),
            Message::Started { token, snapshot } => {
                return (self.started(token, snapshot), Event::None);
            }
            Message::Loaded { token, messages } => self.loaded(token, messages),
            Message::PortraitsLoaded { token, paths } => self.portraits_loaded(token, paths),
            Message::GalleryLoaded {
                token,
                character_id,
                paths,
            } => self.gallery_loaded(token, character_id, paths),
            Message::EnginesReady { token } => self.engines_ready(token),
            Message::Failed { token, error } => self.failed(token, error),
        }

        (Task::none(), Event::None)
    }

    pub fn view(&self) -> Element<'_, Message> {
        let Some(scene) = self.scene.as_ref() else {
            return opening(self.spinner, self.open_error.as_deref());
        };

        let layout_fit = layout::chat_layout(self.window_width);

        let page = container(
            column![
                header(
                    &scene.adventure,
                    layout_fit,
                    self.toggle_revealed,
                    scene.lore_open
                ),
                chat_columns(layout_fit, scene, self.toggle_revealed)
            ]
            .spacing(14.0)
            .width(Length::Fill)
            .height(Length::Fill),
        )
        .padding([18.0, 22.0])
        .width(Length::Fill)
        .height(Length::Fill)
        .style(theme::page);

        let mut layers: Vec<Element<'_, Message>> = vec![page.into()];

        if scene.lore_open {
            layers.push(lore::lightbox(scene, self.lore_image.as_ref()));
        } else if let Some(viewer) = scene.image_viewer {
            match viewer {
                ImageViewer::Portrait(character_id) => {
                    if let Some(art) = scene.portraits.get(&character_id) {
                        layers.push(cast::lightbox(
                            art,
                            0,
                            1,
                            self.window_width,
                            self.window_height,
                        ));
                    }
                }
                ImageViewer::Gallery(slide) => {
                    if let Some(images) = scene.galleries.get(&slide.character_id)
                        && let Some(art) = images.get(slide.index)
                    {
                        layers.push(cast::lightbox(
                            art,
                            slide.index,
                            images.len(),
                            self.window_width,
                            self.window_height,
                        ));
                    }
                }
            }
        }

        // Keep the page under a Stack even when nothing overlays it so the cast
        // rail's scroll state (the open character preview) survives closing a
        // lightbox instead of snapping back to the cast list.
        Stack::with_children(layers).into()
    }

    pub fn set_window_size(&mut self, window_width: f32, window_height: f32) {
        self.window_width = window_width;
        self.window_height = window_height;

        let laid_out = layout::chat_layout(window_width);
        let revealed_is_docked = self
            .toggle_revealed
            .is_some_and(|rail| laid_out.placement(rail) == layout::Placement::Docked);

        if revealed_is_docked {
            self.toggle_revealed = None;
        }
    }

    pub fn subscription(&self) -> iced::Subscription<Message> {
        let waiting = self.scene.is_none() && self.open_error.is_none();
        let sliding = self.slide.is_moving();

        match waiting || sliding {
            true => iced::Subscription::run(ticker_stream),
            false => iced::Subscription::none(),
        }
    }

    pub fn open(&mut self, adventure_id: Uuid, session_id: Option<Uuid>) -> Task<Message> {
        self.open_token += 1;
        let token = self.open_token;
        self.scene = None;
        self.engines_ready = false;
        self.open_error = None;
        self.slide = cast::Slide::default();
        self.toggle_revealed = None;

        let handle = self.handle.clone();
        let adventure_manager = self.adventure_manager.clone();

        Task::run(
            iced::stream::channel(16, move |output: Sender<Message>| async move {
                let mut outcome_output = output.clone();
                let event_output = output;
                let manager = adventure_manager.clone();

                let sink = move |event: AdventureStartEvent| {
                    let message = match event {
                        AdventureStartEvent::AdventureStarted => Message::Started {
                            token,
                            snapshot: manager.current_snapshot(),
                        },
                        AdventureStartEvent::EnginesStarted => Message::EnginesReady { token },
                    };

                    let mut out = event_output.clone();
                    if out.try_send(message).is_err() {
                        log::debug!("the chat page stopped listening while opening");
                    }
                };

                let outcome = on_tokio(handle, async move {
                    adventure_manager
                        .start_adventure(adventure_id, session_id, &sink)
                        .await
                })
                .await;

                if let Some(Err(err)) = outcome {
                    let _ = outcome_output.try_send(Message::Failed {
                        token,
                        error: err.to_string(),
                    });
                }
            }),
            |message| message,
        )
    }

    fn tick(&mut self) -> Task<Message> {
        self.spinner = (self.spinner + 0.12) % std::f32::consts::TAU;

        if !self.slide.is_moving() {
            return Task::none();
        }

        let now = Instant::now();
        self.slide.advance(now);

        if !self.slide.is_moving()
            && !self.slide.is_open()
            && let Some(scene) = self.scene.as_mut()
        {
            scene.cast_selected = None;
        }

        self.slide_to(now)
    }

    fn toggle_lore(&mut self) {
        let Some(scene) = self.scene.as_mut() else {
            return;
        };

        scene.lore_open = !scene.lore_open;

        if scene.lore_open && self.lore_image.is_none() {
            self.lore_image = self
                .gallery
                .presentation_image(&scene.adventure.title)
                .map(image::Handle::from_path);
        }
    }

    fn close_lore(&mut self) {
        if let Some(scene) = self.scene.as_mut() {
            scene.lore_open = false;
        }
    }

    fn beat(&mut self, adventure_id: Uuid, message: MessageLine) {
        if let Some(scene) = self.scene_of(adventure_id) {
            scene.messages.push(message);
        }
    }

    fn replied(
        &mut self,
        adventure_id: Uuid,
        sent: Result<(), String>,
        messages: Vec<MessageLine>,
        snapshot: MemorySnapshot,
    ) {
        let Some(scene) = self.scene_of(adventure_id) else {
            return;
        };

        if let Err(err) = &sent {
            log::warn!("could not complete the turn: {err}");
        }

        scene.messages = messages;
        scene.awaiting_reply = false;
        scene.reply_error = sent.err();
        scene.apply_snapshot(snapshot);
    }

    fn started(&mut self, token: u64, snapshot: MemorySnapshot) -> Task<Message> {
        if !self.is_latest(token) {
            return Task::none();
        }

        let Some(adventure) = snapshot.current_adventure else {
            log::error!("the adventure opened without an adventure row");
            return Task::none();
        };
        let Some(session_id) = snapshot.current_session_id else {
            log::error!("the adventure opened without a session");
            return Task::none();
        };
        let Some(act) = snapshot.current_act else {
            log::error!("the adventure opened without an act");
            return Task::none();
        };
        let Some(scene_state) = snapshot.current_state else {
            log::error!("the adventure opened without a scene state");
            return Task::none();
        };

        let adventure_title = adventure.title.clone();
        let cast = adventure.characters.clone();
        let companion = adventure.solo_companion().cloned();

        self.lore_image = None;
        self.scene = Some(OngoingAdventure::new(
            adventure,
            act,
            scene_state,
            snapshot.current_facts,
            Vec::new(),
            session_id,
            !self.engines_ready,
        ));

        let preview = companion.map(|character| {
            self.open_character_info(character.id, adventure_title.clone(), character)
        });

        Task::batch([
            self.load_messages(token, session_id),
            self.load_portraits(token, adventure_title, cast),
            preview.unwrap_or_else(Task::none),
        ])
    }

    fn loaded(&mut self, token: u64, messages: Vec<MessageLine>) {
        if !self.is_latest(token) {
            return;
        }

        if let Some(scene) = self.scene.as_mut() {
            scene.messages = messages;
        }
    }

    fn portraits_loaded(&mut self, token: u64, paths: Vec<(Uuid, PathBuf)>) {
        if !self.is_latest(token) {
            return;
        }

        if let Some(scene) = self.scene.as_mut() {
            scene.portraits = paths
                .into_iter()
                .map(|(character_id, path)| (character_id, image::Handle::from_path(path)))
                .collect();
        }
    }

    fn gallery_loaded(&mut self, token: u64, character_id: Uuid, paths: Vec<PathBuf>) {
        if !self.is_latest(token) {
            return;
        }

        if let Some(scene) = self.scene.as_mut() {
            scene.galleries.insert(
                character_id,
                paths.into_iter().map(image::Handle::from_path).collect(),
            );
        }
    }

    fn engines_ready(&mut self, token: u64) {
        if !self.is_latest(token) {
            return;
        }

        self.engines_ready = true;
        if let Some(scene) = self.scene.as_mut() {
            scene.warming = false;
        }
    }

    fn failed(&mut self, token: u64, error: String) {
        if !self.is_latest(token) {
            return;
        }

        log::error!("could not open adventure: {error}");
        self.scene = None;
        self.open_error = Some(error);
    }

    fn pick_character(&mut self, character_id: Uuid) -> Task<Message> {
        let request = self.scene.as_ref().and_then(|scene| {
            scene
                .adventure
                .characters
                .iter()
                .find(|character| character.id == character_id)
                .map(|character| (scene.adventure.title.clone(), character.clone()))
        });

        match request {
            Some((title, character)) => self.open_character_info(character_id, title, character),
            None => {
                if let Some(scene) = self.scene.as_mut() {
                    scene.cast_selected = Some(character_id);
                }
                let now = Instant::now();
                self.slide.open(now);
                self.slide_to(now)
            }
        }
    }

    fn open_character_info(
        &mut self,
        character_id: Uuid,
        adventure_title: String,
        character: Character,
    ) -> Task<Message> {
        if let Some(scene) = self.scene.as_mut() {
            scene.cast_selected = Some(character_id);
        }

        let now = Instant::now();
        self.slide.open(now);
        Task::batch([
            self.slide_to(now),
            self.load_gallery(character_id, adventure_title, character),
        ])
    }

    fn close_cast_preview(&mut self) -> Task<Message> {
        let now = Instant::now();
        self.slide.close(now);
        self.slide_to(now)
    }

    fn escape(&mut self) -> Task<Message> {
        if let Some(scene) = self.scene.as_mut() {
            if scene.image_viewer.take().is_some() {
                return Task::none();
            }
            if scene.lore_open {
                scene.lore_open = false;
                return Task::none();
            }
        }
        if self
            .scene
            .as_ref()
            .is_some_and(|scene| scene.cast_selected.is_some())
        {
            return self.close_cast_preview();
        }
        self.toggle_revealed = None;
        Task::none()
    }

    fn slide_to(&self, now: Instant) -> Task<Message> {
        cast::slide_to(self.slide.offset(now))
    }

    fn is_latest(&self, token: u64) -> bool {
        token == self.open_token
    }

    fn scene_of(&mut self, adventure_id: Uuid) -> Option<&mut OngoingAdventure> {
        self.scene
            .as_mut()
            .filter(|scene| scene.adventure_id() == adventure_id)
    }

    fn load_messages(&self, token: u64, session_id: Uuid) -> Task<Message> {
        let handle = self.handle.clone();
        let adventure_manager = self.adventure_manager.clone();

        Task::perform(
            on_tokio(handle, async move {
                adventure_manager
                    .get_session_messages(session_id, HISTORY_LIMIT)
                    .await
            }),
            move |loaded| Message::Loaded {
                token,
                messages: match loaded {
                    Some(Ok(messages)) => messages,
                    Some(Err(err)) => {
                        log::warn!("the history did not load: {err}");
                        Vec::new()
                    }
                    None => Vec::new(),
                },
            },
        )
    }

    fn load_portraits(
        &self,
        token: u64,
        adventure_title: String,
        characters: Vec<Character>,
    ) -> Task<Message> {
        let handle = self.handle.clone();
        let gallery = self.character_gallery.clone();

        Task::perform(
            on_tokio(handle, async move {
                characters
                    .into_iter()
                    .filter_map(|character| {
                        gallery
                            .latest(&adventure_title, &character, ImageFraming::Portrait)
                            .map(|path| (character.id, path))
                    })
                    .collect::<Vec<_>>()
            }),
            move |paths| Message::PortraitsLoaded {
                token,
                paths: paths.unwrap_or_default(),
            },
        )
    }

    fn load_gallery(
        &self,
        character_id: Uuid,
        adventure_title: String,
        character: Character,
    ) -> Task<Message> {
        let token = self.open_token;
        let handle = self.handle.clone();
        let gallery = self.character_gallery.clone();

        Task::perform(
            on_tokio(handle, async move {
                gallery.gallery(&adventure_title, &character)
            }),
            move |paths| Message::GalleryLoaded {
                token,
                character_id,
                paths: paths.unwrap_or_default(),
            },
        )
    }

    fn send(&mut self) -> Task<Message> {
        let message_manager = self.message_manager.clone();
        let Some(scene) = self.scene.as_mut() else {
            return Task::none();
        };
        let session_id = scene.session_id;
        let Some(line) = scene.take_outgoing() else {
            return Task::none();
        };

        self.run_turn(
            line.adventure_id,
            session_id,
            Turn::Send(line),
            message_manager,
        )
    }

    fn request_new_message(&mut self) -> Task<Message> {
        let Some(scene) = self.scene.as_mut() else {
            return Task::none();
        };
        if scene.awaiting_reply || scene.warming {
            return Task::none();
        }

        scene.reply_error = None;
        scene.awaiting_reply = true;

        let adventure_id = scene.adventure_id();
        let session_id = scene.session_id;
        let message_manager = self.message_manager.clone();
        self.run_turn(adventure_id, session_id, Turn::Request, message_manager)
    }

    fn run_turn(
        &self,
        adventure_id: Uuid,
        session_id: Uuid,
        turn: Turn,
        message_manager: MessageManager<C, N, M, A>,
    ) -> Task<Message> {
        let handle = self.handle.clone();
        let adventure_manager = self.adventure_manager.clone();

        Task::run(
            iced::stream::channel(64, move |output: Sender<Message>| async move {
                let mut send_message_caller_output = output.clone();
                let sink = {
                    move |event: TurnEvent| {
                        let TurnEvent::Beat(message) = event;
                        let mut output = output.clone();
                        let _ = output.try_send(Message::Beat {
                            adventure_id,
                            message,
                        });
                    }
                };

                let (sent, messages, snapshot) = on_tokio(handle, async move {
                    let sent = match turn {
                        Turn::Send(line) => {
                            message_manager
                                .send_message(adventure_id, session_id, line, &sink)
                                .await
                        }
                        Turn::Request => {
                            message_manager
                                .request_new_message(adventure_id, session_id, &sink)
                                .await
                        }
                    }
                    .map(|_| ())
                    .map_err(|err| err.to_string());

                    let messages = adventure_manager
                        .get_session_messages(session_id, HISTORY_LIMIT)
                        .await
                        .unwrap_or_default();
                    let snapshot = adventure_manager.current_snapshot();

                    (sent, messages, snapshot)
                })
                .await
                .unwrap_or_else(|| {
                    (
                        Err("the turn task failed".to_string()),
                        Vec::new(),
                        MemorySnapshot::default(),
                    )
                });

                let _ = send_message_caller_output.try_send(Message::Replied {
                    adventure_id,
                    sent,
                    messages,
                    snapshot,
                });
            }),
            |message| message,
        )
    }
}

fn chat_columns<'a>(
    layout_fit: layout::ChatLayout,
    scene: &'a OngoingAdventure,
    toggle_revealed: Option<layout::Rail>,
) -> Element<'a, Message> {
    let mut columns = row![]
        .spacing(14.0)
        .width(Length::Fill)
        .height(Length::Fill);

    if layout_fit.placement(layout::Rail::Cast) == layout::Placement::Docked {
        columns = columns.push(cast::view(scene));
    }

    columns = columns.push(transcript(scene, layout_fit.act));

    if layout_fit.placement(layout::Rail::Facts) == layout::Placement::Docked {
        columns = columns.push(meta_rail(scene));
    }

    let columns: Element<'_, Message> = match toggle_revealed {
        Some(rail) if layout_fit.placement(rail) == layout::Placement::Drawer => {
            stack([columns.into(), scrim(), sheet(rail, scene)]).into()
        }
        _ => columns.into(),
    };

    columns
}

fn scrim<'a>() -> Element<'a, Message> {
    mouse_area(
        container(Space::new().width(Length::Fill).height(Length::Fill))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_theme| container::Style {
                background: Some(Background::Color(theme::alpha(theme::BG_DEEPEST, 0.62))),
                ..container::Style::default()
            }),
    )
    .on_press(Message::RevealClosed)
    .into()
}

fn sheet<'a>(rail: layout::Rail, scene: &'a OngoingAdventure) -> Element<'a, Message> {
    let panel: Element<'a, Message> = match rail {
        layout::Rail::Cast => cast::view(scene),
        layout::Rail::Facts => meta_rail(scene),
    };

    let shell = opaque(
        container(panel)
            .padding(6.0)
            .height(Length::Fill)
            .style(theme::page),
    );

    let row = match rail {
        layout::Rail::Cast => row![shell, Space::new().width(Length::Fill)],
        layout::Rail::Facts => row![Space::new().width(Length::Fill), shell],
    };

    row.width(Length::Fill).height(Length::Fill).into()
}

fn opening<'a>(spinner: f32, error: Option<&'a str>) -> Element<'a, Message> {
    let centre = match error {
        Some(err) => column![
            text("The story could not open.")
                .size(15.0)
                .color(theme::TEXT_LIGHT),
            text(err.to_string())
                .size(13.5)
                .color(theme::TEXT_MUTED)
                .font(common::italic()),
            text("A model may still be downloading, or setup may not be finished.")
                .size(13.0)
                .color(theme::TEXT_MUTED)
                .width(Length::Fill)
                .align_x(Alignment::Center),
            button(text("Open Setup").size(12.5).font(common::semibold()))
                .padding([8.0, 16.0])
                .style(theme::back_button)
                .on_press(Message::SetupRequested),
        ]
        .spacing(10.0)
        .align_x(Alignment::Center),
        None => column![
            common::spinner(
                spinner,
                34.0,
                theme::AMBER,
                theme::alpha(theme::BRONZE_DIM, 0.5),
            ),
            text("Opening the story and warming its text engine.")
                .size(14.5)
                .color(theme::TEXT_MUTED)
                .font(common::italic()),
        ]
        .spacing(14.0)
        .align_x(Alignment::Center),
    };

    container(
        column![
            button(text("← Adventures Hub").size(11.5))
                .padding([7.0, 13.0])
                .style(theme::back_button)
                .on_press(Message::BackRequested),
            container(centre)
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(Alignment::Center)
                .align_y(Alignment::Center),
        ]
        .spacing(16.0)
        .width(Length::Fill)
        .height(Length::Fill),
    )
    .padding([18.0, 22.0])
    .width(Length::Fill)
    .height(Length::Fill)
    .style(theme::page)
    .into()
}

fn ticker_stream() -> impl iced::futures::Stream<Item = Message> {
    iced::stream::channel(1, move |mut output: Sender<Message>| async move {
        loop {
            futures_timer::Delay::new(std::time::Duration::from_millis(16)).await;
            if output.send(Message::Tick).await.is_err() {
                break;
            }
        }
    })
}
