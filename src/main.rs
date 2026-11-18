use daw::gui::*;

use iced::Theme::KanagawaDragon;

fn main() -> iced::Result {
    iced::application(AppState::default, update, view)
        .theme(KanagawaDragon)
        .run()
}
