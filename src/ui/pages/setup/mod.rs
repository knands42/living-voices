mod header;
mod question;
mod view;
mod working;

use crate::backend::application::engines::{EnginesHandle, InstallEvent};
use crate::config::ConfigHandle;
use crate::provision::{Gpu, MediaRecommendation, human_bytes};
use crate::ui::pages::setup::header::header;
use crate::ui::pages::setup::question::question;
use crate::ui::pages::setup::view::{specs, verdict};
use crate::ui::pages::setup::working::working;
use crate::ui::pages::{Event, Page};
use crate::ui::task::on_tokio;
use crate::ui::{common, theme};
use iced::futures::SinkExt;
use iced::futures::channel::mpsc::Sender;
use iced::widget::{Space, button, column, container, row, scrollable, text};
use iced::{Alignment, Element, Length, Task};

const PROGRESS_EVERY_BYTES: u64 = 64 * 1024 * 1024;
const COLUMN_LENGTH: f32 = 620.0;

#[derive(Debug, Clone)]
pub enum Message {
    NarratorToggled(bool),
    MediaToggled(bool),
    Confirmed,
    Reconfigure,
    BackRequested,
    Progress { stage: Stage, progress: Progress },
    Provisioned,
    Failed(String),
    Tick,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stage {
    Text,
    Media,
    Ready,
}

impl Stage {
    const TEXT_ONLY: [Stage; 2] = [Self::Text, Self::Ready];
    const WITH_MEDIA: [Stage; 3] = [Self::Text, Self::Media, Self::Ready];

    pub fn steps(media_engine: bool) -> &'static [Stage] {
        if media_engine {
            &Self::WITH_MEDIA
        } else {
            &Self::TEXT_ONLY
        }
    }

    pub fn label_when_progressing(self) -> &'static str {
        match self {
            Self::Text => "Installing text engine models",
            Self::Media => "Setting up media engine",
            Self::Ready => "Ready",
        }
    }

    pub fn label_when_done(self) -> &'static str {
        match self {
            Self::Text => "Text engine models installed",
            Self::Media => "Media engine ready",
            Self::Ready => "Ready",
        }
    }
}

#[derive(Debug, Clone)]
pub enum Progress {
    InstallingDeps,
    Model {
        file: String,
        written: u64,
        total: Option<u64>,
    },
}

impl Progress {
    pub fn label(&self) -> String {
        match self {
            Self::InstallingDeps => "Installing ComfyUI dependencies".to_string(),
            Self::Model {
                file,
                written,
                total: Some(total),
            } if *total > 0 => format!(
                "{file}: {} / {}",
                human_bytes(*written),
                human_bytes(*total)
            ),
            Self::Model { file, written, .. } => format!("{file}: {}", human_bytes(*written)),
        }
    }

    pub fn ratio(&self) -> f32 {
        match self {
            Self::Model {
                written,
                total: Some(total),
                ..
            } if *total > 0 => (*written as f32 / *total as f32).clamp(0.0, 1.0),
            _ => 0.0,
        }
    }

    pub fn percent(&self) -> Option<i32> {
        match self {
            Self::Model {
                total: Some(total), ..
            } if *total > 0 => Some((self.ratio() * 100.0).round() as i32),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Phase {
    Asking,
    Installing,
    Provisioned,
    Failed(String),
}

pub struct State {
    engines: EnginesHandle,
    config: ConfigHandle,
    gpu: Gpu,
    handle: tokio::runtime::Handle,
    recommendation: MediaRecommendation,
    narrator_engine: bool,
    media_engine: bool,
    phase: Phase,
    stage: Stage,
    progress: Option<Progress>,
    notice: Option<&'static str>,
    spinner: f32,
}

impl State {
    pub fn boot(
        engines: EnginesHandle,
        config: ConfigHandle,
        gpu: Gpu,
        handle: tokio::runtime::Handle,
    ) -> (Self, Task<Message>) {
        let recommendation = gpu.media_recommendation();

        let (narrator_engine, media_engine) = if config.needs_setup() {
            (
                recommendation.suggests_narrator_engine(),
                recommendation.suggests_media_engine(),
            )
        } else {
            (
                config.settings().models.narrator.enabled,
                config.settings().models.image.enabled,
            )
        };

        let mut state = Self {
            engines,
            config,
            gpu,
            handle,
            recommendation,
            narrator_engine,
            media_engine,
            phase: Phase::Asking,
            stage: Stage::Text,
            progress: None,
            notice: None,
            spinner: 0.0,
        };

        // A first run waits for the player's answer; any other run starts the engines now.
        let task = if state.needs_answer() {
            Task::none()
        } else {
            state.start()
        };

        (state, task)
    }

    pub fn update(&mut self, message: Message) -> (Task<Message>, Event) {
        match message {
            Message::NarratorToggled(enabled) => {
                self.narrator_engine = enabled;
                self.notice = None;
            }
            Message::MediaToggled(enabled) => {
                self.media_engine = enabled;
                self.notice = None;
            }
            Message::Confirmed => {
                if let Err(err) = self.engines.save_setup_choice(
                    &self.config,
                    self.narrator_engine,
                    self.media_engine,
                ) {
                    log::warn!("could not write the answer into config.toml: {err}");
                }

                return (self.start(), Event::None);
            }
            Message::Reconfigure => {
                self.narrator_engine = self.config.settings().models.narrator.enabled;
                self.media_engine = self.config.settings().models.image.enabled;
                self.phase = Phase::Asking;
                self.stage = Stage::Text;
                self.progress = None;
                self.notice =
                    Some("Change what runs beside the story. Installed weights are kept.");
            }
            Message::BackRequested => return (Task::none(), Event::Show(Page::MainHub)),
            Message::Progress { stage, progress } => {
                self.stage = stage;
                self.progress = Some(progress);
            }
            Message::Provisioned => {
                self.phase = Phase::Provisioned;
                self.stage = Stage::Ready;
                self.progress = None;
            }
            Message::Failed(err) => {
                log::warn!("engines could not start: {err}");
                self.phase = Phase::Failed(err);
            }
            Message::Tick => {
                self.spinner = (self.spinner + 0.12) % std::f32::consts::TAU;
            }
        }

        (Task::none(), Event::None)
    }

    pub fn view(&self) -> Element<'_, Message> {
        let steps = Stage::steps(self.media_engine);
        let body = match &self.phase {
            Phase::Installing => working(
                "Installing the engines",
                self.stage,
                steps,
                self.progress.as_ref(),
                self.spinner,
            ),
            Phase::Provisioned => column![
                working("Setup complete", self.stage, steps, None, self.spinner),
                reconfigure(),
            ]
            .spacing(10.0)
            .into(),
            Phase::Asking | Phase::Failed(_) => question(self),
        };

        let centre = iced::widget::column![
            specs(self.gpu, self.recommendation),
            verdict(self.recommendation),
            body,
        ]
        .spacing(14.0)
        .width(Length::Fill);

        // Scrolled, because a launcher window is often shorter than the page.
        let scrolled = scrollable(
            container(container(centre).width(Length::Fixed(COLUMN_LENGTH)))
                .width(Length::Fill)
                .align_x(Alignment::Center),
        )
        .height(Length::Fill)
        .width(Length::Fill);

        container(
            iced::widget::column![header(self), scrolled]
                .spacing(14.0)
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .padding([18.0, 22.0])
        .width(Length::Fill)
        .height(Length::Fill)
        .style(theme::page)
        .into()
    }

    pub fn needs_answer(&self) -> bool {
        self.config.needs_setup()
    }

    pub fn subscription(&self) -> iced::Subscription<Message> {
        match self.phase {
            Phase::Installing => iced::Subscription::run(ticker_stream),
            _ => iced::Subscription::none(),
        }
    }

    fn start(&mut self) -> Task<Message> {
        self.phase = Phase::Installing;
        self.stage = Stage::Text;
        self.progress = None;
        bring_up(
            self.engines.clone(),
            self.config.clone(),
            self.handle.clone(),
        )
    }
}

fn reconfigure() -> Element<'static, Message> {
    row![
        text("Change the engines, or turn images on.")
            .size(11.5)
            .color(theme::TEXT_DIM)
            .font(common::italic()),
        Space::new().width(Length::Fill),
        button(text("Reconfigure").size(12.5).font(common::semibold()))
            .padding([8.0, 16.0])
            .style(theme::back_button)
            .on_press(Message::Reconfigure),
    ]
    .spacing(12.0)
    .align_y(Alignment::Center)
    .width(Length::Fill)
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

fn bring_up(
    engines: EnginesHandle,
    config: ConfigHandle,
    handle: tokio::runtime::Handle,
) -> Task<Message> {
    Task::run(
        iced::stream::channel(256, move |output: Sender<Message>| async move {
            let mut progress_output = output.clone();
            let mut done_output = output;

            let mut last_text = 0;
            let mut last_media = 0;
            let installed = on_tokio(handle, async move {
                engines
                    .install(&config, |event| match event {
                        InstallEvent::TextModel {
                            file,
                            written,
                            total,
                        } => {
                            if Some(written) != total
                                && written.saturating_sub(last_text) < PROGRESS_EVERY_BYTES
                            {
                                return;
                            }
                            last_text = written;
                            let _ = progress_output.try_send(Message::Progress {
                                stage: Stage::Text,
                                progress: Progress::Model {
                                    file,
                                    written,
                                    total,
                                },
                            });
                        }
                        InstallEvent::MediaDependencies => {
                            let _ = progress_output.try_send(Message::Progress {
                                stage: Stage::Media,
                                progress: Progress::InstallingDeps,
                            });
                        }
                        InstallEvent::MediaModel {
                            file,
                            written,
                            total,
                        } => {
                            if Some(written) != total
                                && written.saturating_sub(last_media) < PROGRESS_EVERY_BYTES
                            {
                                return;
                            }
                            last_media = written;
                            let _ = progress_output.try_send(Message::Progress {
                                stage: Stage::Media,
                                progress: Progress::Model {
                                    file,
                                    written,
                                    total,
                                },
                            });
                        }
                    })
                    .await
                    .map_err(|err| err.to_string())
            })
            .await
            .unwrap_or_else(|| Err("install task was cancelled".to_string()));

            match installed {
                Ok(()) => {
                    let _ = done_output.try_send(Message::Provisioned);
                }
                Err(err) => {
                    let _ = done_output.try_send(Message::Failed(err));
                }
            }
        }),
        |message| message,
    )
}
