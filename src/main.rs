// TODO: move everything to its own file please

use cosmic::app::{Core, Task};
use cosmic::cosmic_config::{self, CosmicConfigEntry, cosmic_config_derive::CosmicConfigEntry};
use cosmic::iced::futures::{Stream, channel::mpsc};
use cosmic::iced::{self, Length};
use cosmic::iced::{
    Subscription, platform_specific::shell::wayland::commands::popup::destroy_popup, window::Id,
};
use cosmic::{Application, Element, widget};

use mpris::{Metadata, PlayerFinder};

fn main() -> cosmic::iced::Result {
    cosmic::applet::run::<Applet>(())
}

#[derive(Debug, Clone, CosmicConfigEntry, Eq, PartialEq)]
#[version = 1]
struct Config {
    title_hide: bool,
    title_left: bool,
    title_max_limit: u32,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            title_hide: false,
            title_left: false,
            title_max_limit: 32,
        }
    }
}

#[derive(Default)]
struct Applet {
    core: Core,
    popup: Option<Id>,
    config: Config,

    metadata: Option<Metadata>,
    paused: bool,
    can_go_next: bool,
    can_go_back: bool,
}

#[derive(Debug, Clone)]
enum Message {
    UpdateConfig(Config),
    ToggleTitleLeft(bool),
    ToggleTitleHidden(bool),
    UpdateTitleMaxLimit(u32),

    UpdateMetadata(Option<Metadata>),
    UpdatePause(bool),
    UpdateCanGoNext(bool),
    UpdateCanGoBack(bool),

    PreviousSong,
    PlayPauseRequest,
    NextSong,
    MprisDone(Result<(), String>),

    TogglePopup,
    PopupClosed(Id),
}

impl Application for Applet {
    type Executor = cosmic::executor::Default;
    type Flags = ();
    type Message = Message;

    const APP_ID: &'static str = "io.github.chocomilkest.MonochromeMediaControl";

    fn core(&self) -> &Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    fn init(core: Core, _: ()) -> (Self, Task<Message>) {
        (
            Self {
                core,
                popup: None,
                config: cosmic_config::Config::new(Self::APP_ID, Config::VERSION)
                    .map(|context| match Config::get_entry(&context) {
                        Ok(config) => config,
                        Err((_, config)) => config,
                    })
                    .unwrap_or_default(),

                metadata: None,
                paused: true,
                can_go_next: false,
                can_go_back: false,
            },
            Task::none(),
        )
    }

    // The panel button and its popup are separate views.
    fn view(&self) -> Element<'_, Message> {
        let applet = &self.core.applet;

        // there has to be a better way to do this IM CRYING
        let content = if self.metadata.is_some() {
            let title = if !self.config.title_hide {
                let title = self
                    .metadata
                    .as_ref()
                    .and_then(|data| data.title())
                    .and_then(|title| Some(limit_text(title, self.config.title_max_limit)));

                let title_widget = if let Some(title) = title {
                    widget::text(title)
                } else {
                    widget::text("<no title>").class(cosmic::theme::Text::Color(
                        cosmic::iced::Color::from_rgba(1.0, 1.0, 1.0, 0.5),
                    ))
                };

                let title_widget = widget::mouse_area(title_widget)
                    .on_press(Message::TogglePopup)
                    .on_right_press(Message::TogglePopup);

                let content = widget::row![
                    widget::space().width(8),
                    title_widget,
                    widget::space().width(8),
                ];

                Some(content)
            } else {
                None
            };

            let (title_left, title_right) = if self.config.title_left {
                (title, None)
            } else {
                (None, title)
            };

            widget::Row::new()
                .align_y(cosmic::iced::Alignment::Center)
                .push_maybe(if self.config.title_left {
                    title_left
                } else {
                    None
                })
                .push_maybe(self.can_go_back.then(|| {
                    applet
                        .icon_button("media-skip-backward-symbolic")
                        .on_press(Message::PreviousSong)
                }))
                .push_maybe(self.metadata.is_some().then(|| {
                    let play_pause_icon = if self.paused {
                        "media-playback-start-symbolic"
                    } else {
                        "media-playback-pause-symbolic"
                    };

                    let pause = widget::mouse_area(
                        applet
                            .icon_button(play_pause_icon)
                            .on_press(Message::PlayPauseRequest),
                    );

                    if self.config.title_hide {
                        pause.on_right_press(Message::TogglePopup)
                    } else {
                        pause
                    }
                }))
                .push_maybe(self.can_go_next.then(|| {
                    applet
                        .icon_button("media-skip-forward-symbolic")
                        .on_press(Message::NextSong)
                }))
                .push_maybe(if !self.config.title_left {
                    title_right
                } else {
                    None
                })
        } else {
            let title = widget::text("<no song>").class(cosmic::theme::Text::Color(
                cosmic::iced::Color::from_rgba(1.0, 1.0, 1.0, 0.5),
            ));

            widget::row![
                widget::space().width(8),
                widget::mouse_area(title)
                    .on_press(Message::TogglePopup)
                    .on_right_press(Message::TogglePopup),
                widget::space().width(8),
            ]
        };

        applet.autosize_window(content).into()
    }

    fn view_window(&self, _: Id) -> Element<'_, Message> {
        let title_left = widget::settings::item(
            "Show title on the left",
            widget::toggler(self.config.title_left).on_toggle(Message::ToggleTitleLeft),
        );
        let title_hide = widget::settings::item(
            "Hide track title",
            widget::toggler(self.config.title_hide).on_toggle(Message::ToggleTitleHidden),
        );

        let title_max_symbols = {
            let config_limit = self.config.title_max_limit;

            // my limit_text() func takes 3 last characters from a text
            // so if u want a single character of the title to be display,
            // max_limit should be (1+3), if 64 then (64+3)
            const TAKING_CHARACTERS: u32 = 3;
            const MIN: u32 = 1 + TAKING_CHARACTERS;
            const MAX: u32 = 64 + TAKING_CHARACTERS;
            
            widget::settings::item(
                "Title symbol limit",
                widget::row![
                    widget::slider(MIN..=MAX, config_limit, Message::UpdateTitleMaxLimit).width(128),
                    widget::text((config_limit - TAKING_CHARACTERS).to_string()).width(24)
                ]
                .spacing(8)
                .align_y(iced::Alignment::Center),
            )
        };

        let content = widget::column![
            // TODO: detailed now playing here
            widget::text("<now playing here>").size(16),
            widget::divider::horizontal::default(),
            title_left,
            title_hide,
            title_max_symbols
        ]
        .padding(iced::Padding {
            top: 16.0,
            bottom: 16.0,
            left: 24.0,
            right: 24.0,
        })
        .spacing(8)
        .width(Length::Fill)
        .height(Length::Fixed(250.0));

        self.core.applet.popup_container(content).into()
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::UpdateConfig(config) => self.config = config,
            // Message::ToggleTitleLeft(new) => self.config.title_left = new,
            // Message::ToggleTitleHidden(new) => self.config.title_hide = new,
            // Message::ToggleTitleLeft(new) => {
            //     let mut config = self.config.clone();
            //     let result = cosmic_config::Config::new(Self::APP_ID, Config::VERSION)
            //         .and_then(|store| config.set_title_left(&store, new));

            //     match result {
            //         Ok(_) => self.config = config,
            //         Err(error) => eprintln!("Could not save title position: {error}"),
            //     }
            // }
            Message::ToggleTitleLeft(new) => {
                self.update_config(|cfg, cosmic| cfg.set_title_left(cosmic, new))
            }
            Message::ToggleTitleHidden(new) => {
                self.update_config(|cfg, cosmic| cfg.set_title_hide(cosmic, new))
            }
            Message::UpdateTitleMaxLimit(new) => {
                self.update_config(|cfg, cosmic| cfg.set_title_max_limit(cosmic, new))
            }

            Message::UpdateMetadata(metadata) => self.metadata = metadata,
            Message::UpdatePause(paused) => self.paused = paused,
            Message::UpdateCanGoNext(can) => self.can_go_next = can,
            Message::UpdateCanGoBack(can) => self.can_go_back = can,

            Message::PreviousSong => {
                return Task::perform(
                    async {
                        tokio::task::spawn_blocking(|| -> Result<(), String> {
                            let finder = PlayerFinder::new().map_err(|e| e.to_string())?;
                            let player = finder.find_active().map_err(|e| e.to_string())?;
                            player.previous().map_err(|e| e.to_string())?;
                            Ok(())
                        })
                        .await
                        .map_err(|e| e.to_string())?
                    },
                    |v| Message::MprisDone(v).into(),
                );
            }
            Message::PlayPauseRequest => {
                return Task::perform(
                    async {
                        tokio::task::spawn_blocking(|| -> Result<(), String> {
                            let finder = PlayerFinder::new().map_err(|e| e.to_string())?;
                            let player = finder.find_active().map_err(|e| e.to_string())?;
                            player.play_pause().map_err(|e| e.to_string())?;
                            Ok(())
                        })
                        .await
                        .map_err(|e| e.to_string())?
                    },
                    |v| Message::MprisDone(v).into(),
                );
            }
            Message::NextSong => {
                return Task::perform(
                    async {
                        tokio::task::spawn_blocking(|| -> Result<(), String> {
                            let finder = PlayerFinder::new().map_err(|e| e.to_string())?;
                            let player = finder.find_active().map_err(|e| e.to_string())?;
                            player.next().map_err(|e| e.to_string())?;
                            Ok(())
                        })
                        .await
                        .map_err(|e| e.to_string())?
                    },
                    |v| Message::MprisDone(v).into(),
                );
            }
            Message::MprisDone(v) => {
                if let Err(e) = v {
                    println!("Got error: {e}");
                }
            }

            Message::TogglePopup => {
                if let Some(id) = self.popup.take() {
                    return destroy_popup(id);
                }

                if let Some(parent) = self.core.main_window_id() {
                    use cosmic::surface::{action, surface_task};
                    let id = Id::unique();
                    self.popup = Some(id);
                    return surface_task(action::app_popup::<Self>(
                        |_| action::LiveSettings::default(),
                        move |app| {
                            app.core
                                .applet
                                .get_popup_settings(parent, id, None, None, None)
                        },
                        None,
                    ));
                }
            }
            Message::PopupClosed(id) => {
                if self.popup == Some(id) {
                    self.popup = None;
                }
            }
        }
        Task::none()
    }

    fn subscription(&self) -> Subscription<Message> {
        Subscription::batch([
            Subscription::run(mpris_event_stream),
            self.core()
                .watch_config::<Config>(Self::APP_ID)
                .map(|update| Message::UpdateConfig(update.config)),
        ])
    }

    fn on_close_requested(&self, id: Id) -> Option<Message> {
        Some(Message::PopupClosed(id))
    }

    fn style(&self) -> Option<cosmic::iced::theme::Style> {
        Some(cosmic::applet::style())
    }
}

use cosmic_config::{Config as CosmicConfig, Error as ConfigError};
impl Applet {
    fn update_config<C>(&mut self, callback: C)
    where
        C: FnOnce(&mut Config, &CosmicConfig) -> Result<bool, ConfigError>,
    {
        let mut config = self.config.clone();
        let result = cosmic_config::Config::new(Self::APP_ID, Config::VERSION)
            .and_then(|store| callback(&mut config, &store));

        match result {
            Ok(_) => self.config = config,
            Err(error) => eprintln!("Could not save title position: {error}"),
        }
    }
}

fn mpris_event_stream() -> impl Stream<Item = Message> {
    let (sender, receiver) = mpsc::unbounded();

    fn send(sender: &mpsc::UnboundedSender<Message>, msg: Message) -> Result<(), String> {
        sender.unbounded_send(msg).map_err(|e| e.to_string())
    }

    std::thread::spawn(move || {
        loop {
            let watch = || -> Result<(), String> {
                let finder = PlayerFinder::new().map_err(|e| e.to_string())?;
                let player = finder.find_active().map_err(|e| e.to_string())?;

                let metadata = player.get_metadata().map_err(|e| e.to_string())?;

                let status = player.get_playback_status().map_err(|e| e.to_string())?;
                let paused = match status {
                    mpris::PlaybackStatus::Paused | mpris::PlaybackStatus::Stopped => true,
                    mpris::PlaybackStatus::Playing => false,
                };

                let can_go_next = player.can_go_next().map_err(|e| e.to_string())?;
                let can_go_back = player.can_go_previous().map_err(|e| e.to_string())?;

                // initial metadata send so we dont have to wait for updates
                send(&sender, Message::UpdateMetadata(Some(metadata)))?;
                send(&sender, Message::UpdatePause(paused))?;
                send(&sender, Message::UpdateCanGoNext(can_go_next))?;
                send(&sender, Message::UpdateCanGoBack(can_go_back))?;

                let events = player.events().map_err(|e| e.to_string())?;

                for event in events {
                    use mpris::Event;

                    match event.map_err(|e| e.to_string())? {
                        Event::PlayerShutDown | Event::Stopped => break,
                        Event::Paused => send(&sender, Message::UpdatePause(true))?,
                        Event::Playing => send(&sender, Message::UpdatePause(false))?,
                        Event::TrackChanged(metadata) => {
                            // send the most important one first !!!!! :3
                            send(&sender, Message::UpdateMetadata(Some(metadata)))?;

                            let can_go_next = player.can_go_next().map_err(|e| e.to_string())?;
                            let can_go_back =
                                player.can_go_previous().map_err(|e| e.to_string())?;
                            send(&sender, Message::UpdateCanGoNext(can_go_next))?;
                            send(&sender, Message::UpdateCanGoBack(can_go_back))?;
                        }

                        _ => {}
                    }
                }

                Ok(())
            };

            if let Err(e) = watch() {
                eprintln!("error occured during mpris event stream: {e}");
            }

            let _ = send(&sender, Message::UpdateMetadata(None));
            let _ = send(&sender, Message::UpdateCanGoNext(false));
            let _ = send(&sender, Message::UpdateCanGoBack(false));
            std::thread::sleep(cosmic::iced::time::seconds(1));
        }
    });

    receiver
}

/// limit characters in a string
fn limit_text(title: &str, character_limit: u32) -> String {
    // 3 symbols "..."
    let limit = character_limit as usize - 3;
    let title = title.to_string();

    if title.len() <= limit {
        title
    } else {
        let new: String = title.chars().take(limit).collect();
        format!("{}...", new)
    }
}

#[test]
fn text_limit_test() {
    let text = "penispenispenis";
    let limited = limit_text(text, 15);

    assert_eq!(limited, "penispenispe...");

    let text = "penispenispeni";
    let limited = limit_text(text, 15);

    assert_eq!(limited, "penispenispe...");

    let text = "penispenispen";
    let limited = limit_text(text, 15);

    assert_eq!(limited, "penispenispe...");

    let text = "penispenispe";
    let limited = limit_text(text, 15);

    assert_eq!(limited, "penispenispe");

    let text = "penispenisp";
    let limited = limit_text(text, 15);

    assert_eq!(limited, "penispenisp");

    let text = "penispenispenisenneiqwinoewqnioe";
    let limited = limit_text(text, 15);

    assert_eq!(limited, "penispenispe...");
}
