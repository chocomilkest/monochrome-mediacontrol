use cosmic::{widget, Element};
use cosmic::iced::{self, Length};

use super::{Applet, Message};

impl Applet {
    pub fn applet_ui(&self) -> Element<'_, Message> {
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

    pub fn popup_ui(&self) -> Element<'_, Message> {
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
