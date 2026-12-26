use iced::widget::{button, column, image, row, scrollable, text};
use iced::{Center, Element, Fill, Task};
use plume_utils::{Device, Package};
use rust_i18n::t;

use crate::{appearance, appearance::style, recent, screen::recents};
use std::sync::OnceLock;

const INSTALL_IMAGE: &[u8] = include_bytes!("./general.png");

#[derive(Debug, Clone)]
pub enum Message {
    FilesHovered,
    FilesHoveredLeft,
    FilesDropped(Vec<std::path::PathBuf>),
    OpenFileDialog,
    FileSelected(Option<std::path::PathBuf>),
    NavigateToInstaller(plume_utils::Package),
    NavigateToUtilities,
}

#[derive(Debug, Clone, Default)]
pub struct GeneralScreen;

impl GeneralScreen {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::OpenFileDialog => {
                return Task::perform(
                    async {
                        rfd::AsyncFileDialog::new()
                            .add_filter(t!("ipa"), &["ipa", "tipa"])
                            .set_title(t!("select_ipa"))
                            .pick_file()
                            .await
                            .map(|file| file.path().to_path_buf())
                    },
                    Message::FileSelected,
                );
            }
            Message::FileSelected(path) => {
                if let Some(path) = path {
                    if let Ok(package) = Package::new(path) {
                        return Task::done(Message::NavigateToInstaller(package));
                    }
                }
                Task::none()
            }
            Message::FilesDropped(paths) => {
                for path in paths {
                    if let Some(ext) = path.extension() {
                        if ext == "ipa" || ext == "tipa" {
                            if let Ok(package) = Package::new(path) {
                                return Task::done(Message::NavigateToInstaller(package));
                            }
                        }
                    }
                }
                Task::none()
            }
            _ => Task::none(),
        }
    }

    pub fn view<'a>(&'a self, device: Option<&Device>) -> Element<'a, Message> {
        static LOGO: OnceLock<image::Handle> = OnceLock::new();
        let logo = LOGO.get_or_init(|| image::Handle::from_bytes(INSTALL_IMAGE));

        let device_info = match device {
            Some(d) => column![
                style::label("Connected device"),
                text(d.name.clone()).size(20),
                style::muted(d.udid.clone()),
            ],
            None => column![
                style::label("Connected device"),
                text("No device").size(20),
                style::muted("Plug in your iPhone or iPad and tap Trust."),
            ],
        }
        .spacing(6);

        let device_card = style::card(
            row![
                device_info.width(Fill),
                button(text("Device tools").size(13))
                    .on_press(Message::NavigateToUtilities)
                    .style(appearance::s_button)
                    .padding([8, 16]),
            ]
            .align_y(Center),
        );

        let drop_zone = style::card(
            column![
                image(logo.clone()).height(110),
                text("Drop an .ipa or .tipa here").size(18),
                button(text("Choose file").size(14))
                    .on_press(Message::OpenFileDialog)
                    .style(appearance::p_button)
                    .padding([10, 24]),
            ]
            .spacing(12)
            .width(Fill)
            .align_x(Center),
        )
        .padding(26);

        column![
            style::title("Workbench", "Drop an app, shape it, send it to your device"),
            device_card,
            drop_zone,
            style::label("Recent"),
            scrollable(recents::list(&recent::load(), 3)).height(Fill),
        ]
        .spacing(14)
        .into()
    }
}
