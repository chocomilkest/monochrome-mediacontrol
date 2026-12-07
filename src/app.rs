use cosmic::app::Task;
use cosmic::iced::futures::{Stream, channel::mpsc};
use cosmic::iced::platform_specific::shell::wayland::commands::popup::destroy_popup;
use cosmic::iced::window::Id;

use super::{Applet, Config};
use mpris::{Metadata, PlayerFinder};

#[derive(Debug, Clone)]
pub enum Message {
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

impl Applet {
    pub fn handle_message(&mut self, message: Message) -> Task<Message> {
        macro_rules! song {
            ($method:ident) => {
                return Task::perform(
                    async {
                        tokio::task::spawn_blocking(|| -> Result<(), String> {
                            let finder = PlayerFinder::new().map_err(|e| e.to_string())?;
                            let player = finder.find_active().map_err(|e| e.to_string())?;
                            player.$method().map_err(|e| e.to_string())?;
                            Ok(())
                        })
                        .await
                        .map_err(|e| e.to_string())?
                    },
                    |v| Message::MprisDone(v).into(),
                )
            };
        }

        match message {
            Message::UpdateConfig(config) => self.config = config,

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

            Message::PreviousSong => song!(previous),
            Message::PlayPauseRequest => song!(play_pause),
            Message::NextSong => song!(next),
            Message::MprisDone(result) => {
                if let Err(e) = result {
                    println!("MprisDone error: {e}");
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
}

pub fn mpris_event_stream() -> impl Stream<Item = Message> {
    let (sender, receiver) = mpsc::unbounded();

    macro_rules! send {
        ($msg:expr) => {
            sender.unbounded_send($msg).map_err(|e| e.to_string())
        };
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
                send!(Message::UpdateMetadata(Some(metadata)))?;
                send!(Message::UpdatePause(paused))?;
                send!(Message::UpdateCanGoNext(can_go_next))?;
                send!(Message::UpdateCanGoBack(can_go_back))?;

                let events = player.events().map_err(|e| e.to_string())?;

                for event in events {
                    use mpris::Event;

                    match event.map_err(|e| e.to_string())? {
                        Event::PlayerShutDown | Event::Stopped => break,
                        Event::Paused => send!(Message::UpdatePause(true))?,
                        Event::Playing => send!(Message::UpdatePause(false))?,
                        Event::TrackChanged(metadata) => {
                            // send the most important one first !!!!! :3
                            send!(Message::UpdateMetadata(Some(metadata)))?;

                            let can_go_next = player.can_go_next().map_err(|e| e.to_string())?;
                            let can_go_back =
                                player.can_go_previous().map_err(|e| e.to_string())?;
                            send!(Message::UpdateCanGoNext(can_go_next))?;
                            send!(Message::UpdateCanGoBack(can_go_back))?;
                        }

                        _ => {}
                    }
                }

                Ok(())
            };

            if let Err(e) = watch() {
                eprintln!("error occured during mpris event stream: {e}");
            }

            let _ = send!(Message::UpdateMetadata(None));
            let _ = send!(Message::UpdateCanGoNext(false));
            let _ = send!(Message::UpdateCanGoBack(false));
            std::thread::sleep(cosmic::iced::time::seconds(1));
        }
    });

    receiver
}
