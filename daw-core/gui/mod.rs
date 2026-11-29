//! All the GUI is handled here
#![allow(unused_imports, reason = "No reason not to keep common imports")]

mod appstate;
mod track;
mod utils;

pub use appstate::*;
pub use track::Track;

use iced::{Element, Task, Theme, window};

/// The [`iced`] view function for the app.
pub fn view(state: &AppState) -> Element<'_, Message> {
    utils::theme_color_grid(state.theme())
}

/// The [`iced`] update function for the app.
pub fn update(state: &mut AppState, message: Message) -> Task<Message> {
    match message {
        Message::Exit => window::latest().and_then(window::close),
        Message::AddTrack => state.add_oscillator(),
        Message::ChangeVolume(index, volume) => state.set_volume(index, volume),
    }
}

#[rustfmt::skip]
fn side_track_bar(state: &AppState) -> Scrollable<'_, Message> {
    scrollable(column(
            state
                .tracks
                .iter()
                .map(|track| track_panel(track))
    ))
    .height(Fill)
}

#[rustfmt::skip]
fn track_panel((index, track): (usize, &Track)) -> Element<'_, Message> {
    row!(

        column!(

            row!(
                
                text(index),
                Space::new().width(40),
                text(track.name()).size(24),
            
            ).align_y(Center),
            container(slider(0f32..=100f32, track.volume(), move |new| {
                Message::ChangeVolume(index, new)
            }))
            .center(Fill)

        ),
        container(button("X")).align_right(Fill).center_y(Fill)

    )
    .height(80)
    .width(240)
    .padding(10)
    .into()
}
