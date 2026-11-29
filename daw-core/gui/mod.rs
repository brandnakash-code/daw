//! All the GUI is handled here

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
