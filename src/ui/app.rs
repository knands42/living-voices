use iced::{Element, Event as InputEvent, Size, Task, keyboard, mouse, window};

use crate::app::AppContext;
use crate::backend::application::port::chat_port::{ChatPort, NarratorPort, PromptPort};
use crate::backend::application::port::image_port::ImagePort;
use crate::backend::application::port::memory_port::{ActCloserPort, MemoryDistillerPort};
use crate::config::ConfigHandle;
use crate::provision::Gpu;
use crate::provision::manifest::UpdateCoordinator;
use crate::ui::layout;
use crate::ui::pages::{Event, Page, builder, chat, main_hub, setup};

#[derive(Debug, Clone)]
pub enum Message {
    MainHub(main_hub::Message),
    Builder(builder::Message),
    Chat(chat::Message),
    Setup(setup::Message),
    WindowResized(Size),
    ModifiersChanged(keyboard::Modifiers),
    Wheel(mouse::ScrollDelta),
    Escape,
}

pub struct App<
    C: ChatPort + Clone + 'static,
    N: NarratorPort + Clone + 'static,
    M: MemoryDistillerPort + Clone + 'static,
    A: ActCloserPort + Clone + 'static,
    P: PromptPort + Clone + 'static,
    I: ImagePort + Clone + 'static,
> {
    page: Page,
    main_hub: main_hub::State,
    builder: builder::State<P, I>,
    chat: chat::State<C, N, M, A>,
    setup: setup::State,
    auto_scale: f32,
    zoom: f32,
    window_width: f32,
    window_height: f32,
    ctrl_held: bool,
}

impl<
    C: ChatPort + Clone + 'static,
    N: NarratorPort + Clone + 'static,
    M: MemoryDistillerPort + Clone + 'static,
    A: ActCloserPort + Clone + 'static,
    P: PromptPort + Clone + 'static,
    I: ImagePort + Clone + 'static,
> App<C, N, M, A, P, I>
{
    pub fn boot(
        ctx: AppContext<C, N, M, A, P, I>,
        config: ConfigHandle,
        gpu: Gpu,
        open_setup: bool,
    ) -> (Self, Task<Message>) {
        let handle = tokio::runtime::Handle::current();
        let updater = UpdateCoordinator::new(config.runtime_paths());

        let (chat, _chat_task) = chat::State::boot(
            ctx.adventure_manager.clone(),
            ctx.message_manager.clone(),
            ctx.adventure_gallery.clone(),
            ctx.character_manager.gallery().clone(),
            handle.clone(),
        );
        let (main_hub, hub_task) = main_hub::State::boot(
            ctx.adventure_manager.clone(),
            ctx.user_manager.clone(),
            ctx.schema_exporter.clone(),
            ctx.schema_importer.clone(),
            ctx.adventure_gallery.clone(),
            ctx.character_manager.gallery().clone(),
            updater,
            ctx.engines.clone(),
            handle.clone(),
        );
        let (builder, builder_task) = builder::State::boot(
            ctx.adventure_manager.clone(),
            ctx.character_manager.clone(),
            handle.clone(),
        );
        let (setup, setup_task) =
            setup::State::boot(ctx.engines.clone(), config.clone(), gpu, handle.clone());

        let page = if open_setup || setup.needs_answer() {
            Page::Setup
        } else {
            Page::MainHub
        };

        let app = Self {
            page,
            main_hub,
            builder,
            chat,
            setup,
            auto_scale: 1.0,
            zoom: 1.0,
            window_width: layout::DEFAULT_WINDOW.width,
            window_height: layout::DEFAULT_WINDOW.height,
            ctrl_held: false,
        };

        (
            app,
            Task::batch([
                hub_task.map(Message::MainHub),
                builder_task.map(Message::Builder),
                setup_task.map(Message::Setup),
                window::latest()
                    .and_then(window::size)
                    .map(Message::WindowResized),
            ]),
        )
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::MainHub(message) => {
                let outcome = self.main_hub.update(message);
                self.route(outcome, Message::MainHub)
            }
            Message::Builder(message) => {
                let outcome = self.builder.update(message);
                self.route(outcome, Message::Builder)
            }
            Message::Chat(message) => {
                let outcome = self.chat.update(message);
                self.route(outcome, Message::Chat)
            }
            Message::Setup(message) => {
                let outcome = self.setup.update(message);
                self.route(outcome, Message::Setup)
            }
            Message::WindowResized(size) => {
                self.resized(size);
                Task::none()
            }
            Message::Escape => match self.page {
                Page::MainHub => {
                    let outcome = self.main_hub.update(main_hub::Message::Escape);
                    self.route(outcome, Message::MainHub)
                }
                Page::Chat => {
                    let outcome = self.chat.update(chat::Message::Escape);
                    self.route(outcome, Message::Chat)
                }
                Page::Builder | Page::Setup => Task::none(),
            },
            Message::ModifiersChanged(modifiers) => {
                self.ctrl_held = modifiers.control();
                Task::none()
            }
            Message::Wheel(delta) => {
                if self.ctrl_held {
                    self.zoom = layout::zoomed(self.zoom, delta);
                    self.apply_layout();
                }
                Task::none()
            }
        }
    }

    pub fn scale_factor(&self) -> f32 {
        self.auto_scale * self.zoom
    }

    fn resized(&mut self, reported: Size) {
        self.window_width = reported.width * self.scale_factor();
        self.window_height = reported.height * self.scale_factor();
        self.auto_scale = layout::scale_for(self.window_width);
        self.apply_layout();
    }

    fn apply_layout(&mut self) {
        let width = self.window_width / self.scale_factor();
        let height = self.window_height / self.scale_factor();
        self.main_hub.set_window_size(width, height);
        self.chat.set_window_size(width, height);
    }

    pub fn view(&self) -> Element<'_, Message> {
        match self.page {
            Page::MainHub => self.main_hub.view().map(Message::MainHub),
            Page::Builder => self.builder.view().map(Message::Builder),
            Page::Chat => self.chat.view().map(Message::Chat),
            Page::Setup => self.setup.view().map(Message::Setup),
        }
    }

    pub fn subscription(&self) -> iced::Subscription<Message> {
        let resizes = iced::event::listen_with(input);
        let updates = self.main_hub.subscription().map(Message::MainHub);

        match self.page {
            Page::Setup => iced::Subscription::batch([
                updates,
                self.setup.subscription().map(Message::Setup),
                resizes,
            ]),
            Page::Chat => iced::Subscription::batch([
                updates,
                self.chat.subscription().map(Message::Chat),
                resizes,
            ]),
            Page::MainHub | Page::Builder => iced::Subscription::batch([updates, resizes]),
        }
    }

    fn route<T: Send + 'static>(
        &mut self,
        outcome: (Task<T>, Event),
        wrap: fn(T) -> Message,
    ) -> Task<Message> {
        let (task, event) = outcome;
        Task::batch([task.map(wrap), self.dispatch(event)])
    }

    fn dispatch(&mut self, event: Event) -> Task<Message> {
        match event {
            Event::None => Task::none(),
            Event::Show(page) => self.show(page),
            Event::OpenBuilder(adventure_id) => {
                self.page = Page::Builder;
                self.builder.open(adventure_id).map(Message::Builder)
            }
            Event::OpenChat {
                adventure_id,
                session_id,
            } => {
                self.page = Page::Chat;
                self.chat.open(adventure_id, session_id).map(Message::Chat)
            }
        }
    }

    fn show(&mut self, page: Page) -> Task<Message> {
        self.page = page;

        match page {
            Page::MainHub => {
                let outcome = self.main_hub.update(main_hub::Message::Refresh);
                self.route(outcome, Message::MainHub)
            }
            Page::Builder | Page::Chat | Page::Setup => Task::none(),
        }
    }
}

fn input(event: InputEvent, _status: iced::event::Status, _window: window::Id) -> Option<Message> {
    match event {
        InputEvent::Window(window::Event::Resized(size)) => Some(Message::WindowResized(size)),
        InputEvent::Keyboard(keyboard::Event::KeyPressed {
            key: keyboard::Key::Named(keyboard::key::Named::Escape),
            ..
        }) => Some(Message::Escape),
        InputEvent::Keyboard(keyboard::Event::ModifiersChanged(modifiers)) => {
            Some(Message::ModifiersChanged(modifiers))
        }
        InputEvent::Mouse(mouse::Event::WheelScrolled { delta }) => Some(Message::Wheel(delta)),
        _ => None,
    }
}
