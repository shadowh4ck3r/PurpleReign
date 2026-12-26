use iced::widget::{column, row, scrollable, text};
use iced::{Center, Element, Fill};

use crate::{appearance::style, recent};

pub fn list<'a, M: 'a>(entries: &[recent::Entry], limit: usize) -> Element<'a, M> {
    if entries.is_empty() {
        return style::muted("Apps you install will show up here.");
    }
    entries
        .iter()
        .take(limit)
        .fold(column![].spacing(10), |list, e| {
            list.push(
                style::card(
                    row![
                        column![
                            text(e.name.clone()).size(15),
                            style::muted(format!("{}  ·  {}", e.bundle_id, e.version)),
                        ]
                        .spacing(3)
                        .width(Fill),
                        column![style::muted(e.device.clone()), style::muted(e.date())]
                            .spacing(3),
                    ]
                    .align_y(Center)
                    .spacing(12),
                )
                .padding(12),
            )
        })
        .into()
}

pub fn view<'a, M: 'a>() -> Element<'a, M> {
    column![
        style::title("Recent apps", "Your latest installs"),
        scrollable(list(&recent::load(), 30)).height(Fill),
    ]
    .spacing(18)
    .into()
}
