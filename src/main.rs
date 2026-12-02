use cosmic::app::{Core, Task};
use cosmic::iced::futures::{Stream, channel::mpsc};
use cosmic::iced::{
    Subscription,
    platform_specific::shell::wayland::commands::popup::{destroy_popup, get_popup},
    window::Id,
};
use cosmic::{Application, Element, widget};

use mpris::{Metadata, PlayerFinder};

fn main() -> cosmic::iced::Result {
    cosmic::applet::run::<Applet>(())
}

#[derive(Default)]
struct Applet {
    core: Core,
    popup: Option<Id>,

    metadata: Option<Metadata>,
    paused: bool,
    can_go_next: bool,
    can_go_back: bool,
}

#[derive(Debug, Clone)]
enum Message {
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
        let content = widget::Row::new()
            .align_y(cosmic::iced::Alignment::Center)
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
                applet
                    .icon_button(play_pause_icon)
                    .on_press(Message::PlayPauseRequest)
            }))
            .push_maybe(self.can_go_next.then(|| {
                applet
                    .icon_button("media-skip-forward-symbolic")
                    .on_press(Message::NextSong)
            }))
            .push(widget::space().width(4))
            .push({
                let title = self
                    .metadata
                    .as_ref()
                    .and_then(|data| data.title())
                    .and_then(|title| Some(limit_text(title, 30)));

                if let Some(title) = title {
                    widget::text(title)
                } else {
                    widget::text("<no song>").class(cosmic::theme::Text::Color(
                        cosmic::iced::Color::from_rgba(1., 1., 1., 0.5),
                    ))
                }
            });

        applet.autosize_window(content).into()
    }

    fn view_window(&self, _: Id) -> Element<'_, Message> {
        self.core
            .applet
            .popup_container(widget::text("Hello, COSMIC!").size(16))
            .into()
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::TogglePopup => {
                if let Some(id) = self.popup.take() {
                    return destroy_popup(id);
                }

                if let Some(parent) = self.core.main_window_id() {
                    let id = Id::unique();
                    self.popup = Some(id);
                    return get_popup(
                        self.core
                            .applet
                            .get_popup_settings(parent, id, None, None, None),
                    );
                }
            }
            Message::PopupClosed(id) => {
                if self.popup == Some(id) {
                    self.popup = None;
                }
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

            Message::MprisDone(v) => {
                if let Err(e) = v {
                    println!("Got error: {e}");
                }
            }
        }
        Task::none()
    }

    fn subscription(&self) -> Subscription<Message> {
        Subscription::run(mpris_event_stream)
    }

    fn on_close_requested(&self, id: Id) -> Option<Message> {
        Some(Message::PopupClosed(id))
    }

    fn style(&self) -> Option<cosmic::iced::theme::Style> {
        Some(cosmic::applet::style())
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
                        Event::PlayerShutDown => break,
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
fn limit_text(title: &str, character_limit: u8) -> String {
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
