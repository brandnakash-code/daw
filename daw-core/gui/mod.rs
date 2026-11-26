//! All the GUI is handled here

mod appstate;
mod track;

pub use appstate::*;
pub use track::Track;

use iced::Alignment::Center;
use iced::Length::Fill;
use iced::alignment::Horizontal::Left;

use iced::widget::{
    Container, Row, Scrollable, Space, button, column, container, row, scrollable, slider, text,
};
use iced::{Element, Task, window};

/// The [`iced`] view function for the app.
pub fn view(state: &AppState) -> Element<'_, Message> {
    column!(
        container(button("Add Oscillator").on_press(Message::AddTrack))
            .center_x(Fill)
            .center_y(40),
        side_track_bar(state)
    )
    .into()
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
    scrollable(

        column(

            state
                .tracks
                .iter()
                .enumerate()
                .map(|track| side_track_panel(track))

        )

    )
    .height(Fill)
}

#[rustfmt::skip]
fn side_track_panel((index, (id, track)): (usize, (usize, &Track))) -> Element<'_, Message> {
    row!(

        column!(

            row!(
                
                text(id).align_y(Center).align_x(Left),
                Space::new().width(40),
                text(track.name()).center().align_x(Left).size(24),
            
            ),
            container(slider(0..=100, track.volume(), move |new| {
                Message::ChangeVolume(index, new)
            }))
            .align_bottom(Fill)
            .align_left(Fill)

        ),
        container(button("X")).align_right(Fill).center_y(Fill)

    )
    .height(80)
    .width(240)
    .padding(10)
    .into()
}
