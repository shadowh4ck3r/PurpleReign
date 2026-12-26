use iced::{Color, Theme, color};

mod button;
mod fonts;
mod picklist;
pub(crate) mod style;

pub(crate) use button::{p_button, s_button};
#[allow(unused)]
pub(crate) use fonts::{
    CHEVRON_BACK, DOWNLOAD, FILE, GEAR, MINUS, PLUS, SHARE, STAR, WRENCH, icon, icon_text,
    load_fonts,
};
pub(crate) use picklist::s_pick_list;

pub(crate) const THEME_CORNER_RADIUS: f32 = 9.0;
pub(crate) const THEME_FONT_SIZE: f32 = 13.0;
pub(crate) const THEME_PADDING: f32 = 9.0;
pub(crate) const THEME_ICON_SIZE: f32 = 12.0;

pub(crate) fn p_font() -> iced::Font {
    iced::Font {
        family: iced::font::Family::SansSerif,
        weight: iced::font::Weight::Normal,
        stretch: iced::font::Stretch::Normal,
        style: iced::font::Style::Normal,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PlumeTheme {
    PlumeDark,
}

impl PlumeTheme {
    pub(crate) fn to_iced_theme(self) -> Theme {
        Self::plume_dark()
    }

    fn plume_dark() -> Theme {
        Theme::custom(
            "Plume Dark".to_string(),
            iced::theme::Palette {
                background: color!(0x1e120e),
                text: color!(0xf6ebe3),
                primary: color!(0xa66bff),
                success: color!(0xc9a2ff),
                danger: color!(0xe7796f),
                warning: color!(0xf0b27a),
            },
        )
    }
}

impl Default for PlumeTheme {
    fn default() -> Self {
        Self::PlumeDark
    }
}

pub(crate) fn lighten(color: Color, amount: f32) -> Color {
    Color {
        r: (color.r + amount).min(1.0),
        g: (color.g + amount).min(1.0),
        b: (color.b + amount).min(1.0),
        a: color.a,
    }
}

pub(crate) fn darken(color: Color, amount: f32) -> Color {
    Color {
        r: (color.r - amount).max(0.0),
        g: (color.g - amount).max(0.0),
        b: (color.b - amount).max(0.0),
        a: color.a,
    }
}
