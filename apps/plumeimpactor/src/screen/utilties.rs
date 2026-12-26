use iced::widget::{button, column, container, row, rule, scrollable, text, toggler};
use iced::{Center, Color, Element, Task};
use rust_i18n::t;

use crate::appearance::style;
use crate::appearance;
use crate::defaults::get_data_path;
use plume_utils::{Device, SignerAppReal};
use std::collections::HashMap;

#[derive(Debug, Clone)]
struct StatusMessage {
    text: String,
    is_error: bool,
}

impl StatusMessage {
    fn success(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            is_error: false,
        }
    }

    fn error(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            is_error: true,
        }
    }

    fn color(&self) -> Color {
        if self.is_error {
            Color::from_rgb(0.9, 0.2, 0.2)
        } else {
            Color::from_rgb(0.2, 0.8, 0.4)
        }
    }
}

#[allow(unused)]
#[derive(Debug, Clone)]
pub enum Message {
    RefreshApps(bool),
    AppsLoaded(Result<Vec<SignerAppReal>, String>),
    InstallPairingFile(SignerAppReal),
    Trust,
    PairResult(Result<(), String>),
    InstallPairingResult(String, Result<(), String>),
    ToggleRPPairing(bool),
    EnableWifi,
    FindJitApps,
    JitApps(Result<Vec<(String, String)>, String>),
    EnableJit(String),
    ActionDone(Result<&'static str, String>),
    ExportPairingFile,
    ExportPairingResult(Option<Result<(), String>>),
}

#[derive(Debug, Clone)]
pub struct UtilitiesScreen {
    device: Option<Device>,
    installed_apps: Vec<SignerAppReal>,
    status_message: Option<StatusMessage>,
    app_statuses: HashMap<String, StatusMessage>,
    loading: bool,
    trust_loading: bool,
    pub rppairing_enabled: bool,
    jit_apps: Vec<(String, String)>,
    busy: bool,
}

impl UtilitiesScreen {
    pub fn new(device: Option<Device>) -> Self {
        let mut screen = Self {
            device,
            installed_apps: Vec::new(),
            status_message: None,
            app_statuses: HashMap::new(),
            loading: false,
            trust_loading: false,
            rppairing_enabled: false,
            jit_apps: Vec::new(),
            busy: false,
        };

        if screen.device.as_ref().map(|d| d.is_mac).unwrap_or(false) {
            screen.status_message = Some(StatusMessage::error(t!(
                "utilities_mac_devices_not_supported"
            )));
        }

        screen
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::RefreshApps(_) => {
                self.loading = true;
                self.status_message = None;
                self.app_statuses.clear();
                if let Some(device) = &self.device {
                    if device.is_mac {
                        return Task::none();
                    }

                    let device = device.clone();
                    let (tx, rx) = std::sync::mpsc::sync_channel(1);

                    std::thread::spawn(move || {
                        let rt = tokio::runtime::Runtime::new().unwrap();
                        let result = rt.block_on(async move {
                            device
                                .installed_apps()
                                .await
                                .map_err(|e| format!("Failed to load apps: {}", e))
                        });
                        let _ = tx.send(result);
                    });

                    Task::perform(
                        async move {
                            std::thread::spawn(move || {
                                rx.recv()
                                    .unwrap_or_else(|_| Err("Failed to receive result".to_string()))
                            })
                            .join()
                            .unwrap()
                        },
                        Message::AppsLoaded,
                    )
                } else {
                    Task::done(Message::AppsLoaded(Err("No device connected".to_string())))
                }
            }
            Message::AppsLoaded(result) => {
                self.loading = false;
                match result {
                    Ok(apps) => {
                        self.installed_apps = apps;
                        self.status_message = None;
                    }
                    Err(e) => {
                        self.status_message = Some(StatusMessage::error(e));
                        self.installed_apps.clear();
                    }
                }
                Task::none()
            }
            Message::InstallPairingFile(app) => {
                if let Some(device) = &self.device {
                    let device = device.clone();
                    let bundle_id = app.bundle_id.clone().unwrap_or_default();
                    let pairing_path = app.app.pairing_file_path().unwrap_or_default();
                    let app_key = Self::app_key(&app);
                    let (tx, rx) = std::sync::mpsc::sync_channel(1);

                    let rppairing_enabled = self.rppairing_enabled;

                    std::thread::spawn(move || {
                        let rt = tokio::runtime::Runtime::new().unwrap();
                        let result = rt.block_on(async move {
                            if rppairing_enabled {
                                device
                                    .install_remote_pairing_record(
                                        &bundle_id,
                                        &pairing_path,
                                        get_data_path(),
                                    )
                                    .await
                                    .map_err(|e| {
                                        format!("Failed to install remote pairing record: {}", e)
                                    })
                            } else {
                                device
                                    .install_pairing_record(&bundle_id, &pairing_path)
                                    .await
                                    .map_err(|e| format!("Failed to install pairing record: {}", e))
                            }
                        });
                        let _ = tx.send(result);
                    });

                    Task::perform(
                        async move {
                            std::thread::spawn(move || {
                                rx.recv()
                                    .unwrap_or_else(|_| Err("Failed to receive result".to_string()))
                            })
                            .join()
                            .unwrap()
                        },
                        move |result| Message::InstallPairingResult(app_key, result),
                    )
                } else {
                    Task::none()
                }
            }
            Message::EnableWifi => {
                let Some(device) = self.device.clone() else {
                    return Task::none();
                };
                self.busy = true;
                on_device(
                    move || async move {
                        device.enable_wifi().await.map_err(|e| e.to_string())?;
                        Ok("Wi-Fi access is on. You can unplug.")
                    },
                    Message::ActionDone,
                )
            }
            Message::FindJitApps => {
                let Some(device) = self.device.clone() else {
                    return Task::none();
                };
                self.busy = true;
                on_device(
                    move || async move { device.debuggable_apps().await.map_err(|e| e.to_string()) },
                    Message::JitApps,
                )
            }
            Message::JitApps(result) => {
                self.busy = false;
                match result {
                    Ok(apps) => {
                        self.status_message = apps.is_empty().then(|| {
                            StatusMessage::error("No apps that allow JIT".to_string())
                        });
                        self.jit_apps = apps;
                    }
                    Err(e) => self.status_message = Some(StatusMessage::error(e)),
                }
                Task::none()
            }
            Message::EnableJit(bundle_id) => {
                let Some(device) = self.device.clone() else {
                    return Task::none();
                };
                self.busy = true;
                on_device(
                    move || async move {
                        device.enable_jit(&bundle_id).await.map_err(|e| e.to_string())?;
                        Ok("JIT is on. Open the app on your device.")
                    },
                    Message::ActionDone,
                )
            }
            Message::ActionDone(result) => {
                self.busy = false;
                self.status_message = Some(match result {
                    Ok(done) => StatusMessage::success(done),
                    Err(e) => StatusMessage::error(e),
                });
                Task::none()
            }
            Message::ExportPairingFile => {
                let Some(device) = self.device.clone() else {
                    return Task::none();
                };
                Task::perform(
                    async move {
                        let file = rfd::AsyncFileDialog::new()
                            .set_file_name(format!("{}.mobiledevicepairing", device.udid))
                            .save_file()
                            .await?;
                        let path = file.path().to_path_buf();
                        std::thread::spawn(move || {
                            let rt = tokio::runtime::Runtime::new().map_err(|e| e.to_string())?;
                            rt.block_on(device.export_pairing_file(&path))
                                .map_err(|e| format!("Failed to export pairing file: {}", e))
                        })
                        .join()
                        .ok()
                    },
                    Message::ExportPairingResult,
                )
            }
            Message::ExportPairingResult(result) => {
                self.status_message = match result {
                    Some(Ok(())) => Some(StatusMessage::success("Pairing file exported")),
                    Some(Err(e)) => Some(StatusMessage::error(e)),
                    None => None,
                };
                Task::none()
            }
            Message::Trust => {
                self.trust_loading = true;
                self.status_message = None;
                if let Some(device) = &self.device {
                    let device = device.clone();
                    let (tx, rx) = std::sync::mpsc::sync_channel(1);

                    std::thread::spawn(move || {
                        let rt = tokio::runtime::Runtime::new().unwrap();
                        let result = rt.block_on(async move {
                            device
                                .pair()
                                .await
                                .map_err(|e| format!("Failed to pair: {}", e))
                        });
                        let _ = tx.send(result);
                    });

                    Task::perform(
                        async move {
                            std::thread::spawn(move || {
                                rx.recv()
                                    .unwrap_or_else(|_| Err("Failed to receive result".to_string()))
                            })
                            .join()
                            .unwrap()
                        },
                        Message::PairResult,
                    )
                } else {
                    Task::none()
                }
            }
            Message::PairResult(result) => {
                self.trust_loading = false;
                match result {
                    Ok(_) => {
                        self.status_message =
                            Some(StatusMessage::success(t!("utilities_paired_success")));
                    }
                    Err(e) => {
                        self.status_message = Some(StatusMessage::error(e));
                    }
                }
                Task::none()
            }
            Message::InstallPairingResult(app_key, result) => {
                let status = match result {
                    Ok(_) => StatusMessage::success(t!("utilities_device_paired_success")),
                    Err(e) => StatusMessage::error(e),
                };
                self.app_statuses.insert(app_key, status);
                Task::none()
            }
            Message::ToggleRPPairing(enabled) => {
                self.rppairing_enabled = enabled;
                Task::perform(async move { Message::RefreshApps(enabled) }, |msg| msg)
            }
        }
    }

    pub fn view(&self) -> Element<'_, Message> {
        let mut content = column![].spacing(appearance::THEME_PADDING);

        if let Some(ref device) = self.device {
            content = content.push(
                column![
                    text(format!("Name: {}", device.name)),
                    text(format!("UDID: {}", device.udid)),
                ]
                .spacing(4),
            );
        } else {
            content = content.push(
                text(t!("utilities_no_device_connected")).color(Color::from_rgb(0.7, 0.7, 0.7)),
            );
        }

        if let Some(ref status) = self.status_message {
            content = content.push(text(&status.text).size(14).color(status.color()));
        }

        if self.device.is_some() && !self.device.as_ref().unwrap().is_mac {
            let refresh_button_text = if self.loading {
                t!("utilities_loading")
            } else {
                t!("utilities_refresh_installed_apps")
            };

            let trust_button_text = if self.trust_loading {
                t!("utilities_pairing")
            } else {
                t!("utilities_trust_device")
            };

            content = content.push(
                row![
                    button(text(trust_button_text).align_x(Center))
                        .on_press_maybe(if self.trust_loading {
                            None
                        } else {
                            Some(Message::Trust)
                        })
                        .style(appearance::s_button)
                        .width(iced::Length::Fill),
                    button(text(refresh_button_text).align_x(Center))
                        .on_press_maybe(if self.loading {
                            None
                        } else {
                            Some(Message::RefreshApps(self.rppairing_enabled))
                        })
                        .style(appearance::s_button)
                        .width(iced::Length::Fill),
                ]
                .spacing(appearance::THEME_PADDING),
            );
            content = content.push(
                button(text("Export Pairing File").align_x(Center))
                    .on_press(Message::ExportPairingFile)
                    .style(appearance::s_button)
                    .width(iced::Length::Fill),
            );
        }

        if self.device.as_ref().is_some_and(|d| !d.is_mac) {
            let action = |label: &'static str, message: Message| {
                button(text(label).align_x(Center))
                    .on_press_maybe((!self.busy).then_some(message))
                    .style(appearance::s_button)
                    .width(iced::Length::Fill)
            };
            content = content.push(
                row![
                    action("Turn on Wi-Fi access", Message::EnableWifi),
                    action("Apps for JIT (beta)", Message::FindJitApps),
                ]
                .spacing(appearance::THEME_PADDING),
            );
            if self.busy {
                content = content.push(style::muted("Working…"));
            }
            for (id, name) in &self.jit_apps {
                content = content.push(
                    row![
                        text(name.clone()).size(14).width(iced::Length::Fill),
                        button(text("Enable JIT").size(13))
                            .on_press_maybe(
                                (!self.busy).then(|| Message::EnableJit(id.clone()))
                            )
                            .style(appearance::p_button),
                    ]
                    .align_y(Center),
                );
            }
        }

        let toggle = toggler(self.rppairing_enabled)
            .label(t!("utilities_use_remote_pairing"))
            .on_toggle(Message::ToggleRPPairing);

        content = content.push(toggle);

        if !self.installed_apps.is_empty() {
            content = content
                .push(container(rule::horizontal(1)).padding([appearance::THEME_PADDING, 0.0]));

            let mut apps_list = column![].spacing(4);

            for app in &self.installed_apps {
                let app_key = Self::app_key(app);
                let mut app_row = column![
                    row![
                        text(format!(
                            "{} ({})",
                            app.app.to_string(),
                            app.bundle_id.clone().unwrap_or("???".to_string())
                        ))
                        .size(14)
                        .width(iced::Length::Fill),
                        button(text(t!("utilities_install_pairing")).align_x(Center))
                            .on_press(Message::InstallPairingFile(app.clone()))
                            .style(appearance::s_button)
                    ]
                    .spacing(appearance::THEME_PADDING)
                    .align_y(Center)
                ]
                .spacing(4);

                if let Some(status) = self.app_statuses.get(&app_key) {
                    app_row = app_row.push(text(&status.text).size(13).color(status.color()));
                }

                apps_list = apps_list.push(app_row);
            }

            content = content.push(apps_list);
        }

        column![
            style::title("Device tools", "Pairing and trust"),
            scrollable(style::card(content)).height(iced::Length::Fill),
        ]
        .spacing(18)
        .into()
    }

    fn app_key(app: &SignerAppReal) -> String {
        app.bundle_id.clone().unwrap_or_else(|| app.app.to_string())
    }
}

/// Runs device work on its own runtime, off the UI thread.
fn on_device<T: Send + 'static, F: std::future::Future<Output = Result<T, String>>>(
    work: impl FnOnce() -> F + Send + 'static,
    done: impl Fn(Result<T, String>) -> Message + Send + 'static,
) -> Task<Message> {
    Task::perform(
        async move {
            std::thread::spawn(move || {
                tokio::runtime::Runtime::new()
                    .map_err(|e| e.to_string())?
                    .block_on(work())
            })
            .join()
            .unwrap_or_else(|_| Err("Device task stopped".to_string()))
        },
        done,
    )
}
