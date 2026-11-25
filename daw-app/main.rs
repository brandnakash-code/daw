use daw::gui::AppState;
use daw::gui::{update, view};

use iced::Theme::KanagawaDragon;

fn main() -> iced::Result {
    iced::application(AppState::default, update, view)
        .theme(KanagawaDragon)
        .run()
}
