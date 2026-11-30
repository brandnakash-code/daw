use crate::gui::{self, icons};
use gui::appstate::{AppState, Message};

use iced::Alignment::Center;
use iced::Length::{Fill, Shrink};

use iced::widget::{
    Container, Grid, Scrollable, button, column, container, row, rule, scrollable, slider, text,
};
use iced::{Background, Color, Element, Theme};

#[rustfmt::skip]
pub(crate) fn track_panel(state: &AppState) -> Container<'_, Message> {
    container(column!(
        
        container(button("Add Oscillator").on_press(Message::AddTrack)).padding(10).center_x(Fill).center_y(Shrink),
        scrollable({
            let divider = || rule::horizontal(4).style(|theme: &Theme| {
                let palette = theme.extended_palette();

                rule::Style {
                    color: palette.background.strongest.color,
                    ..rule::default(theme)
                }
            });

            let mut rows = column!(divider()).width(Fill);

            for track in state.iter_tracks() {
                rows = rows.push(side_track_panel(track)).push(divider());
            }

            rows
        })

    )).height(Fill).center_x(Fill)
}

#[rustfmt::skip]
pub(crate) fn side_track_panel((index, track): (usize, &gui::Track)) -> Container<'_, Message> {    
    container(row!(

        container(column!(

            row!(
                
                container(text(index)).padding([0, 8]),
                text(track.name()).size(24).width(Fill),
            
            ).align_y(Center).width(Fill),
            container(slider(0_f32..=100_f32, track.volume(), move |new| {
                Message::ChangeVolume(index, new)
            }))
            .width(Fill)
            .align_bottom(30)

        )).width(Fill).height(Fill).padding([5, 0]),
        container(icons::delete().width(40).height(40)).center_x(50).center_y(Fill)

    ))
    .height(80)
    .width(Fill)
    .padding(10)
    .style(|theme: &Theme| {
        let palette = theme.extended_palette();

        container::Style {
            background: Some(Background::Color(palette.background.weak.color)),
            text_color: Some(palette.background.weak.text),
            ..container::Style::default()
        }
    })
}

/// Displays the colors in a theme's base and extended palettes in a grid.
pub fn theme_color_grid(theme: &Theme) -> Element<'_, Message> {
    let palette = theme.palette();
    let extended = theme.extended_palette();
    let mut colors = vec![
        ("palette/background".to_owned(), palette.background),
        ("palette/text".to_owned(), palette.text),
        ("palette/primary".to_owned(), palette.primary),
        ("palette/success".to_owned(), palette.success),
        ("palette/warning".to_owned(), palette.warning),
        ("palette/danger".to_owned(), palette.danger),
    ];

    let mut add_pair = |group: &str, shade: &str, pair: iced::theme::palette::Pair| {
        colors.push((format!("{group}/{shade}"), pair.color));
        colors.push((format!("{group}/{shade} text"), pair.text));
    };

    add_pair("background", "base", extended.background.base);
    add_pair("background", "weakest", extended.background.weakest);
    add_pair("background", "weaker", extended.background.weaker);
    add_pair("background", "weak", extended.background.weak);
    add_pair("background", "neutral", extended.background.neutral);
    add_pair("background", "strong", extended.background.strong);
    add_pair("background", "stronger", extended.background.stronger);
    add_pair("background", "strongest", extended.background.strongest);
    add_pair("primary", "base", extended.primary.base);
    add_pair("primary", "weak", extended.primary.weak);
    add_pair("primary", "strong", extended.primary.strong);
    add_pair("secondary", "base", extended.secondary.base);
    add_pair("secondary", "weak", extended.secondary.weak);
    add_pair("secondary", "strong", extended.secondary.strong);
    add_pair("success", "base", extended.success.base);
    add_pair("success", "weak", extended.success.weak);
    add_pair("success", "strong", extended.success.strong);
    add_pair("warning", "base", extended.warning.base);
    add_pair("warning", "weak", extended.warning.weak);
    add_pair("warning", "strong", extended.warning.strong);
    add_pair("danger", "base", extended.danger.base);
    add_pair("danger", "weak", extended.danger.weak);
    add_pair("danger", "strong", extended.danger.strong);

    let cells = colors.into_iter().map(theme_color_cell);
    scrollable(Grid::with_children(cells).columns(4).spacing(12))
        .height(Fill)
        .into()
}

fn theme_color_cell((name, color): (String, Color)) -> Element<'static, Message> {
    let label = format!(
        "{name}  #{:02X}{:02X}{:02X}{:02X}",
        (color.r * 255.0).round() as u8,
        (color.g * 255.0).round() as u8,
        (color.b * 255.0).round() as u8,
        (color.a * 255.0).round() as u8,
    );

    container(column!(
        container(iced::widget::Space::new())
            .width(Fill)
            .height(32)
            .style(move |_| container::Style {
                background: Some(Background::Color(color)),
                ..container::Style::default()
            }),
        text(label).size(12),
    ))
    .padding(8)
    .into()
}
