use iced::widget::{Svg, svg};

pub const ICON_SIZE: u32 = 16;

macro_rules! icon {
    ($name:ident) => {
        pub fn $name<'a>() -> Svg<'a> {
            let handle = svg::Handle::from_memory(include_bytes!(concat!(
                "assets/",
                stringify!($name),
                ".svg"
            )));
            svg(handle).width(ICON_SIZE).height(ICON_SIZE)
        }
    };
}

icon!(play_arrow);
icon!(skip_next);
icon!(skip_previous);
icon!(delete);
icon!(plus);
icon!(pause);
