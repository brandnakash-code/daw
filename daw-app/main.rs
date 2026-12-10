use daw::gui::{AppState, keyboard, update, view};

fn main() -> iced::Result {
    iced::application(|| AppState::new(iced::Theme::Dark), update, view)
        .subscription(keyboard)
        .run()
}
