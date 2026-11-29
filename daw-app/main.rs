use daw::gui::{AppState, update, view};

fn main() -> iced::Result {
    iced::application(|| AppState::new(iced::Theme::Dark), update, view).run()
}
