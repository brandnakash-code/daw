//! All the GUI is handled here
#![allow(unused_imports, reason = "No reason not to keep common imports")]

mod appstate;
mod icons;
mod track;
mod utils;

pub use appstate::*;
pub use track::Track;

use utils::*;

use iced::Alignment::Center;
use iced::Length::Fill;
use iced::keyboard::Key::Character;
use iced::keyboard::key;
use iced::widget::{
    Scrollable, Space, button, column, container, pick_list, row, scrollable, slider, text,
};
use iced::{Element, Subscription, Task, Theme, keyboard, window};

use crate::audio::midi::Note;

macro_rules! keybind {
    (
        $(
            $key:expr => ($press:expr, $release:expr)
        ),* $(,)?
    ) => {
        iced::keyboard::listen().filter_map(|event| match event {
            iced::keyboard::Event::KeyPressed { key, repeat, .. } => {
                if repeat {
                    return None;
                }

                if let iced::keyboard::Key::Character(key) = key.as_ref() {
                    match key {
                        $(
                            key if key.eq_ignore_ascii_case($key) => {
                                return Some($press);
                            }
                        )*
                        _ => (),
                    }
                }

                None
            }

            iced::keyboard::Event::KeyReleased { key, .. } => {
                if let iced::keyboard::Key::Character(key) = key.as_ref() {
                    match key {
                        $(
                            key if key.eq_ignore_ascii_case($key) => {
                                return Some($release);
                            }
                        )*
                        _ => (),
                    }
                }

                None
            }

            _ => None,
        })
    };
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum TrackType {
    Oscillator,
    SineSynth,
}

use std::fmt::{self, write};
impl fmt::Display for TrackType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Oscillator => write!(f, "Oscillator"),
            Self::SineSynth => write!(f, "Sine Synth"),
        }
    }
}

#[rustfmt::skip]
/// The [`iced`] view function for the app.
pub fn view(state: &AppState) -> Element<'_, Message> {
    // utils::theme_color_grid(state.theme())
    column!(

        container(row![

            button(icons::skip_previous()),
            button(icons::play_arrow()),
            button(icons::skip_next()),
            pick_list([TrackType::Oscillator, TrackType::SineSynth], None::<TrackType>, Message::AddTrack),
            pick_list(state.track_ids(), state.selected_track(), Message::SelectTrack)

        ]).center_x(Fill).center_y(80).style(container_bg(|p| p.background.neutral.color)),

        row![

            container(track_panel(state).width(280)).padding(10),
            container(Space::new()).width(Fill).style(container_bg(|p| p.background.strongest.color))

        ]


    ).into()
}

/// The [`iced`] update function for the app.
pub fn update(state: &mut AppState, message: Message) -> Task<Message> {
    dbg!("Iced: Updating state");
    state.receieve_responses();
    match message {
        Message::Exit => window::latest().and_then(window::close),
        Message::AddTrack(track_type) => match track_type {
            TrackType::Oscillator => state.add_oscillator(),
            TrackType::SineSynth => state.add_sine_synth(),
        },
        Message::ChangeVolume(index, volume) => state.set_volume(index, volume),
        Message::SelectTrack(index) => state.select_track(index),
        Message::PlayNote(note) => {
            dbg!("Iced: Got Message::PlayNote");
            state.play_note(note)
        }
        Message::ReleaseNote(note) => {
            dbg!("Iced: Got Message::RelaseNote");
            state.release_note(note)
        }
    }
}

pub fn keyboard(_state: &AppState) -> Subscription<Message> {
    keybind! {
        "c" => (
            Message::PlayNote(Note(60)),
            Message::ReleaseNote(Note(60))
        ),
        "d" => (
            Message::PlayNote(Note(62)),
            Message::ReleaseNote(Note(62))
        ),
    }
}

fn container_bg(
    selector: impl Fn(&iced::theme::palette::Extended) -> iced::Color,
) -> impl Fn(&iced::Theme) -> iced::widget::container::Style {
    move |theme| iced::widget::container::Style {
        background: Some(selector(theme.extended_palette()).into()),
        ..Default::default()
    }
}
