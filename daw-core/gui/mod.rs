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
use iced::widget::{Scrollable, Space, button, column, container, row, scrollable, slider, text};
use iced::{Element, Task, Theme, window};

#[rustfmt::skip]
/// The [`iced`] view function for the app.
pub fn view(state: &AppState) -> Element<'_, Message> {
    // utils::theme_color_grid(state.theme())
    column!(

        container(row![

            button(icons::skip_previous()),
            button(icons::play_arrow()),
            button(icons::skip_next()),

        ]).center_x(Fill).center_y(80).style(container_bg(|p| p.background.neutral.color)),

        row![

            track_panel(state).width(320),
            container(Space::new()).width(Fill).style(container_bg(|p| p.background.strongest.color))

        ]


    ).into()
}

/// The [`iced`] update function for the app.
pub fn update(state: &mut AppState, message: Message) -> Task<Message> {
    match message {
        Message::Exit => window::latest().and_then(window::close),
        Message::AddTrack => state.add_oscillator(),
        Message::ChangeVolume(index, volume) => state.set_volume(index, volume),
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
