mod cast;
mod composer;
mod header;
mod look;
mod lore;
mod markup;
mod meta;
mod top;
mod transcript;

use std::sync::Arc;

use iced::futures::SinkExt;
use iced::futures::channel::mpsc::Sender;
use iced::widget::image;
use iced::widget::{Space, button, column, container, mouse_area, opaque, row, stack, text};
use iced::{Alignment, Background, Element, Length, Task};
use uuid::Uuid;

use crate::backend::application::adventure_manager::{
    AdventureManager, AdventureManagerError, MemorySnapshot,
};
use crate::backend::application::gallery::adventure_gallery::AdventureGallery;
use crate::backend::application::managers::message::message_manager::{MessageManager, TurnEvent};
use crate::backend::application::port::chat_port::{ChatPort, NarratorPort};
use crate::backend::application::port::memory_port::{ActCloserPort, MemoryDistillerPort};
use crate::backend::domain::adventure::Adventure;
use crate::backend::domain::memory::{Act, Fact, State as SceneState};
use crate::backend::domain::message::Message as MessageLine;
use crate::config::ConfigHandle;
use crate::provision::llama::llama_server::LlamaServer;
use crate::provision::{
    configure_chat_engine, configure_narrator_engine, start_chat_engine, start_narrator_engine,
};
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
    BackRequested,
    InputMessageChanged(String),
    Send,
    Cast(cast::Message),
    RevealToggled(layout::Rail),
    RevealClosed,
    Opened {
        token: u64,
        result: Result<Opened, String>,
    },
    Tick,
    Replied {
        adventure_id: Uuid,
        sent: Result<(), String>,
        messages: Vec<MessageLine>,
        snapshot: MemorySnapshot,
    },
    RequestNewMessage,
    Beat {
        adventure_id: Uuid,
        message: MessageLine,
    },
    Noop,
    ToggleLore,
    CloseLore,
}

enum Turn {
    Send(MessageLine),
    Request,
}

#[derive(Debug, Clone)]
pub struct Opened {
    snapshot: MemorySnapshot,
    messages: Vec<MessageLine>,
    engine: Option<Arc<LlamaServer>>,
    narrator: Option<Arc<LlamaServer>>,
}

impl Opened {
    fn into_scene(self) -> Option<OngoingAdventure> {
        Some(OngoingAdventure::new(
            self.snapshot.current_adventure?,
            self.snapshot.current_act?,
            self.snapshot.current_state?,
            self.snapshot.current_facts,
            self.messages,
        ))
    }
}

pub struct OngoingAdventure {
    pub adventure: Adventure,
    pub act: Act,
    pub scene_state: SceneState,
    pub facts: Vec<Fact>,
    pub messages: Vec<MessageLine>,
    pub input_message: String,
    pub awaiting_reply: bool,
    pub reply_error: Option<String>,
    pub lore_open: bool,
}

impl OngoingAdventure {
    fn new(
        adventure: Adventure,
        act: Act,
        scene_state: SceneState,
        facts: Vec<Fact>,
        messages: Vec<MessageLine>,
    ) -> Self {
        Self {
            adventure,
            act,
            scene_state,
            facts,
            messages,
            input_message: String::new(),
            awaiting_reply: false,
            reply_error: None,
            lore_open: false,
        }
    }

    fn adventure_id(&self) -> Uuid {
        self.adventure.id
    }

    fn take_outgoing(&mut self) -> Option<MessageLine> {
        let text = self.input_message.trim().to_string();
        if text.is_empty() || self.awaiting_reply {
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
    lore_image: Option<image::Handle>,
    config: ConfigHandle,
    cast: cast::State,
    scene: Option<OngoingAdventure>,
    // Dropping the engine kills the process, so it lives as long as the open adventure.
    _engine: Option<Arc<LlamaServer>>,
    _narrator: Option<Arc<LlamaServer>>,
    open_token: u64,
    spinner: f32,
    window_width: f32,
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
        config: ConfigHandle,
        handle: tokio::runtime::Handle,
    ) -> (Self, Task<Message>) {
        (
            Self {
                handle,
                adventure_manager,
                message_manager,
                gallery,
                lore_image: None,
                config,
                cast: cast::State::default(),
                scene: None,
                _engine: None,
                _narrator: None,
                open_token: 0,
                spinner: 0.0,
                window_width: layout::DEFAULT_WINDOW.width,
                toggle_revealed: None,
            },
            Task::none(),
        )
    }

    pub fn set_window_width(&mut self, window_width: f32) {
        self.window_width = window_width;

        let laid_out = layout::chat_layout(window_width);
        let revealed_is_docked = self
            .toggle_revealed
            .is_some_and(|rail| laid_out.placement(rail) == layout::Placement::Docked);

        if revealed_is_docked {
            self.toggle_revealed = None;
        }
    }

    pub fn open(&mut self, adventure_id: Uuid) -> Task<Message> {
        self.open_token += 1;
        let token = self.open_token;
        self.scene = None;
        self.cast = cast::State::default();
        self.toggle_revealed = None;
        self._engine = None;
        self._narrator = None;

        let adventure_manager = self.adventure_manager.clone();
        let config = self.config.clone();
        Task::perform(
            on_tokio(self.handle.clone(), async move {
                adventure_manager.start_adventure(adventure_id).await?;
                let snapshot = adventure_manager.current_snapshot();
                let messages = adventure_manager
                    .get_messages(adventure_id, HISTORY_LIMIT)
                    .await?;
                let engine = match snapshot.current_adventure.as_ref() {
                    Some(adventure) => start_chat_engine(&adventure.loras())
                        .await
                        .inspect_err(|err| log::warn!("chat engine unavailable: {err}"))
                        .ok()
                        .map(Arc::new),
                    None => None,
                };
                let narrator = start_narrator_engine(&config)
                    .await
                    .inspect_err(|err| log::warn!("narrator engine unavailable: {err}"))
                    .ok()
                    .flatten()
                    .map(Arc::new);

                Ok::<_, AdventureManagerError>(Opened {
                    snapshot,
                    messages,
                    engine,
                    narrator,
                })
            }),
            move |result| Message::Opened {
                token,
                result: match result {
                    Some(Ok(opened)) => Ok(opened),
                    Some(Err(err)) => Err(err.to_string()),
                    None => Err("opening the adventure failed".to_string()),
                },
            },
        )
    }

    pub fn subscription(&self) -> iced::Subscription<Message> {
        match self.scene {
            None => iced::Subscription::run(ticker_stream),
            Some(_) => iced::Subscription::none(),
        }
    }

    fn send(&mut self) -> Task<Message> {
        let Some(line) = self
            .scene
            .as_mut()
            .and_then(OngoingAdventure::take_outgoing)
        else {
            return Task::none();
        };

        let message_manager = self.message_manager.clone();
        self.run_turn(line.adventure_id, Turn::Send(line), message_manager)
    }

    fn request_new_message(&mut self) -> Task<Message> {
        let Some(scene) = self.scene.as_mut() else {
            return Task::none();
        };
        if scene.awaiting_reply {
            return Task::none();
        }

        scene.reply_error = None;
        scene.awaiting_reply = true;

        let adventure_id = scene.adventure_id();
        let message_manager = self.message_manager.clone();
        self.run_turn(adventure_id, Turn::Request, message_manager)
    }

    fn run_turn(
        &self,
        adventure_id: Uuid,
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
                        Turn::Send(line) => message_manager.send_message(line, &sink).await,
                        Turn::Request => message_manager.request_new_message(&sink).await,
                    }
                    .map(|_| ())
                    .map_err(|err| err.to_string());

                    let messages = adventure_manager
                        .get_messages(adventure_id, HISTORY_LIMIT)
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

    fn perform(&self, effect: cast::Effect) -> Task<Message> {
        match effect {
            cast::Effect::LoadGallery(character_id) => {
                log::debug!("cast gallery requested for {character_id}");
                Task::none()
            }
        }
    }

    pub fn update(&mut self, message: Message) -> (Task<Message>, Event) {
        match message {
            Message::BackRequested => {
                self.open_token += 1;
                self._engine = None;
                return (Task::none(), Event::Show(Page::MainHub));
            }
            Message::InputMessageChanged(value) => {
                if let Some(scene) = self.scene.as_mut() {
                    scene.input_message = value;
                }
            }
            Message::Send => return (self.send(), Event::None),
            Message::RequestNewMessage => return (self.request_new_message(), Event::None),
            Message::Cast(message) => {
                if let Some(effect) = self.cast.update(message) {
                    return (self.perform(effect), Event::None);
                }
            }
            Message::RevealToggled(rail) => {
                self.toggle_revealed = (self.toggle_revealed != Some(rail)).then_some(rail);
            }
            Message::RevealClosed => self.toggle_revealed = None,
            Message::Tick => self.spinner = (self.spinner + 0.12) % std::f32::consts::TAU,
            Message::Noop => {}
            Message::ToggleLore => {
                let Some(scene) = self.scene.as_mut() else {
                    return (Task::none(), Event::None);
                };

                scene.lore_open = !scene.lore_open;

                if scene.lore_open && self.lore_image.is_none() {
                    self.lore_image = self
                        .gallery
                        .lore_image(&scene.adventure)
                        .map(image::Handle::from_path);
                }
            }
            Message::CloseLore => {
                if let Some(scene) = self.scene.as_mut() {
                    scene.lore_open = false;
                }
            }
            Message::Beat {
                adventure_id,
                message,
            } => {
                let Some(scene) = self.scene.as_mut() else {
                    return (Task::none(), Event::None);
                };
                if scene.adventure_id() != adventure_id {
                    return (Task::none(), Event::None);
                }
                scene.messages.push(message);
            }
            Message::Replied {
                adventure_id,
                sent,
                messages,
                snapshot,
            } => {
                let Some(scene) = self.scene.as_mut() else {
                    return (Task::none(), Event::None);
                };
                if scene.adventure_id() != adventure_id {
                    return (Task::none(), Event::None);
                }
                if let Err(err) = &sent {
                    log::warn!("could not complete the turn: {err}");
                }
                scene.messages = messages;
                scene.awaiting_reply = false;
                scene.reply_error = sent.err();
                scene.apply_snapshot(snapshot);
            }
            Message::Opened { token, result } => {
                if token != self.open_token {
                    return (Task::none(), Event::None);
                }

                let mut opened = match result {
                    Ok(opened) => opened,
                    Err(err) => {
                        log::error!("could not open adventure: {err}");
                        return (Task::none(), Event::None);
                    }
                };
                let engine = opened.engine.take();
                let narrator = opened.narrator.take();

                let scene = opened.into_scene();
                self.lore_image = None;

                match scene {
                    Some(scene) => {
                        let companion = {
                            let mut companions = scene
                                .adventure
                                .characters
                                .iter()
                                .filter(|character| !character.is_player);
                            match (companions.next(), companions.next()) {
                                (Some(companion), None) => Some(companion.id),
                                _ => None,
                            }
                        };

                        let task = match companion {
                            Some(character_id) => self
                                .cast
                                .update(cast::Message::Picked(character_id))
                                .map_or_else(Task::none, |effect| self.perform(effect)),
                            None => Task::none(),
                        };

                        self._engine = engine.map(|engine| {
                            configure_chat_engine(&self.config, &engine);
                            engine
                        });
                        self._narrator = narrator.map(|narrator| {
                            configure_narrator_engine(&self.config, &narrator);
                            narrator
                        });
                        self.scene = Some(scene);
                        return (task, Event::None);
                    }
                    None => log::error!("the adventure opened without an act or scene state"),
                }
            }
        }

        (Task::none(), Event::None)
    }

    pub fn view(&self) -> Element<'_, Message> {
        let Some(scene) = self.scene.as_ref() else {
            return opening(self.spinner);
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
                chat_columns(layout_fit, scene, self.toggle_revealed, &self.cast)
            ]
            .spacing(14.0)
            .width(Length::Fill)
            .height(Length::Fill),
        )
        .padding([18.0, 22.0])
        .width(Length::Fill)
        .height(Length::Fill)
        .style(theme::page);

        if !scene.lore_open {
            return page.into();
        }

        stack![page, lore::lightbox(scene, self.lore_image.as_ref())].into()
    }
}

fn chat_columns<'a>(
    layout_fit: layout::ChatLayout,
    scene: &'a OngoingAdventure,
    toggle_revealed: Option<layout::Rail>,
    cast: &'a cast::State,
) -> Element<'a, Message> {
    let mut columns = row![]
        .spacing(14.0)
        .width(Length::Fill)
        .height(Length::Fill);

    if layout_fit.placement(layout::Rail::Cast) == layout::Placement::Docked {
        columns = columns.push(cast.view(&scene.adventure).map(Message::Cast));
    }

    columns = columns.push(transcript(scene, layout_fit.act));

    if layout_fit.placement(layout::Rail::Facts) == layout::Placement::Docked {
        columns = columns.push(meta_rail(scene));
    }

    let columns: Element<'_, Message> = match toggle_revealed {
        Some(rail) if layout_fit.placement(rail) == layout::Placement::Drawer => {
            stack([columns.into(), scrim(), sheet(rail, scene, cast)]).into()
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

fn sheet<'a>(
    rail: layout::Rail,
    scene: &'a OngoingAdventure,
    cast: &'a cast::State,
) -> Element<'a, Message> {
    let panel: Element<'a, Message> = match rail {
        layout::Rail::Cast => cast.view(&scene.adventure).map(Message::Cast),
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

fn opening(spinner: f32) -> Element<'static, Message> {
    let centre = column![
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
    .align_x(Alignment::Center);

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
