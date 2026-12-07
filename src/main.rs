// TODO: move everything to its own file please
mod app;
mod config;
mod ui;

use app::{Message, mpris_event_stream};
use config::Config;

use cosmic::app::{Core, Task};
use cosmic::cosmic_config::{self, CosmicConfigEntry};
use cosmic::iced::{Subscription, window::Id};
use cosmic::{Application, Element};

use mpris::Metadata;

const APP_ID: &'static str = "io.github.chocomilkest.MonochromeMediaControl";

fn main() -> cosmic::iced::Result {
    cosmic::applet::run::<Applet>(())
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

impl Application for Applet {
    type Executor = cosmic::executor::Default;
    type Flags = ();
    type Message = Message;

    const APP_ID: &'static str = APP_ID;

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

    fn view(&self) -> Element<'_, Message> {
        self.applet_ui()
    }

    fn view_window(&self, _: Id) -> Element<'_, Message> {
        self.popup_ui()
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        self.handle_message(message)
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
