//! PurpleReign building blocks: cards, headings and the side rail.

use iced::widget::{button, column, container, text};
use iced::{Background, Border, Color, Element, Fill, Theme, color};

pub const PANEL: Color = color!(0x2b1913);
pub const RAIL: Color = color!(0x170d0a);
pub const LINE: Color = color!(0x46281f);
pub const PURPLE: Color = color!(0x7c3aed);
pub const LILAC: Color = color!(0xc9a2ff);
pub const MUTED: Color = color!(0xb39a90);
pub const GOLD: Color = color!(0xf0b27a);

fn surface(background: Color, radius: f32, border: Color) -> container::Style {
    container::Style {
        background: Some(Background::Color(background)),
        border: Border {
            color: border,
            width: 1.0,
            radius: radius.into(),
        },
        ..Default::default()
    }
}

pub fn card<'a, M: 'a>(content: impl Into<Element<'a, M>>) -> container::Container<'a, M> {
    container(content)
        .width(Fill)
        .padding(18)
        .style(|_: &Theme| surface(PANEL, 14.0, LINE))
}

pub fn rail<'a, M: 'a>(content: impl Into<Element<'a, M>>) -> container::Container<'a, M> {
    container(content)
        .width(200)
        .height(Fill)
        .padding([16, 12])
        .style(|_: &Theme| surface(RAIL, 0.0, RAIL))
}

pub fn title<'a, M: 'a>(heading: &'a str, sub: &'a str) -> Element<'a, M> {
    column![
        text(heading).size(24),
        text(sub).size(13).color(MUTED),
    ]
    .spacing(4)
    .into()
}

pub fn label<'a, M: 'a>(value: &'a str) -> Element<'a, M> {
    text(value).size(12).color(LILAC).into()
}

pub fn muted<'a, M: 'a>(value: impl text::IntoFragment<'a>) -> Element<'a, M> {
    text(value).size(12).color(MUTED).into()
}

pub fn nav_button(selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let background = match (selected, status) {
            (true, _) => Some(PURPLE),
            (false, button::Status::Hovered) => Some(PANEL),
            _ => None,
        };
        button::Style {
            background: background.map(Background::Color),
            text_color: if selected {
                Color::WHITE
            } else if status == button::Status::Disabled {
                LINE
            } else {
                MUTED
            },
            border: Border {
                radius: 10.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }
}
