mod confetti;
pub(crate) mod general;
mod package;
mod progress;
pub(crate) mod settings;
mod recents;
mod status;
mod utilties;
mod windows;

use std::collections::VecDeque;

use iced::Length::Fill;
use iced::widget::operation::{focus_next,focus_previous};
use iced::widget::{button, column, container, image, pick_list, row, stack, text};
use iced::event::{self, Event, Status};
use iced::keyboard::{self, Key, key};
use iced::window;
use iced::{Element, Subscription, Task};

use plume_store::AccountStore;
use plume_utils::{Device, SignerOptions};

use crate::subscriptions;
use crate::tray::ImpactorTray;
use crate::{appearance, appearance::style, defaults};
use windows::login_window;

static REFRESH_DAEMON_DEVICES: std::sync::OnceLock<crate::refresh::ConnectedDevices> =
    std::sync::OnceLock::new();

pub fn set_refresh_daemon_devices(devices: crate::refresh::ConnectedDevices) {
    let _ = REFRESH_DAEMON_DEVICES.set(devices);
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub enum Message {
    // Navigation
    NavigateToScreen(ImpactorScreenType),
    NextScreen,
    PreviousScreen,
    TabPressed { shift: bool },

    // Device management
    ComboBoxSelected(String),
    InstallAllToggled(bool),
    ConfettiFrame,
    OpenSailorsLoot,
    DeviceConnected(Device),
    DeviceDisconnected(u32),

    // Tray
    TrayMenuClicked(tray_icon::menu::MenuId),
    TrayIconClicked,
    #[cfg(target_os = "linux")]
    GtkTick,
    #[cfg(target_os = "macos")]
    MacOsActivationTick,

    // Refresh operations
    RefreshAppNow {
        udid: String,
        app_path: String,
    },
    ForgetApp {
        udid: String,
        app_path: String,
    },
    UpdateTrayMenu,

    // Window management
    RelaunchRequested,
    ShowWindow,
    HideWindow,
    Quit,

    // Login window
    LoginWindowMessage(window::Id, login_window::Message),

    // Screen-specific messages
    MainScreen(general::Message),
    UtilitiesScreen(utilties::Message),
    SettingsScreen(settings::Message),
    InstallerScreen(package::Message),
    ProgressScreen(progress::Message),
    StatusScreen(status::Message),
    OpenTab(ImpactorScreenType),
    CertificateResetRequested(crate::certificate_reset::ConfirmationRequest),
    ConfirmCertificateReset,
    CancelCertificateReset,

    // Installation
    StartInstallation,
}

pub struct Impactor {
    current_screen: ImpactorScreen,
    previous_screen: Option<Box<ImpactorScreen>>,
    installer_screen: Option<package::PackageScreen>,
    devices: Vec<Device>,
    selected_device: Option<Device>,
    install_all: bool,
    confetti: Option<confetti::Confetti>,
    tray: Option<ImpactorTray>,
    main_window: Option<window::Id>,
    account_store: Option<AccountStore>,
    login_windows: std::collections::HashMap<window::Id, login_window::LoginWindow>,
    pending_installation: bool,
    certificate_reset_queue: VecDeque<crate::certificate_reset::ConfirmationRequest>,
    selected_locale: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ImpactorScreenType {
    Main,
    Utilities,
    Settings,
    Installer,
    Progress,
    Status,
    Recent,
    Credits,
}

enum ImpactorScreen {
    Main(general::GeneralScreen),
    Utilities(utilties::UtilitiesScreen),
    Settings(settings::SettingsScreen),
    Installer(package::PackageScreen),
    Progress(progress::ProgressScreen),
    Status(status::StatusScreen),
    Recent,
    Credits,
}

impl Impactor {
    pub fn new() -> (Self, Task<Message>) {
        let mut tray = ImpactorTray::new();
        let store = Self::init_account_store_sync();
        tray.update_refresh_apps(&store);
        let selected_locale = store.locale().map(str::to_string);
        if let Some(code) = &selected_locale {
            rust_i18n::set_locale(code);
        }
        let start_in_tray = crate::startup::start_in_tray_from_args();
        let (main_window, open_task) = if start_in_tray {
            (None, Task::none())
        } else {
            let (id, open_task) = window::open(defaults::default_window_settings());
            (Some(id), open_task.discard())
        };
        crate::macos_app::set_main_window_visible(true);
        crate::macos_app::reset_activation_state();

        (
            Self {
                current_screen: ImpactorScreen::Main(general::GeneralScreen::new()),
                previous_screen: None,
                installer_screen: None,
                devices: Vec::new(),
                selected_device: None,
                install_all: false,
                confetti: None,
                tray: Some(tray),
                main_window,
                account_store: Some(store),
                login_windows: std::collections::HashMap::new(),
                pending_installation: false,
                certificate_reset_queue: VecDeque::new(),
                selected_locale,
            },
            open_task,
        )
    }

    fn init_account_store_sync() -> AccountStore {
        let path = defaults::get_data_path().join("accounts.json");
        AccountStore::load_sync(&Some(path)).unwrap_or_default()
    }

    fn respond_to_next_certificate_reset(&mut self, accepted: bool) {
        if let Some(request) = self.certificate_reset_queue.pop_front() {
            request.respond(accepted);
        }
    }

    fn cancel_pending_certificate_resets(&mut self) {
        while let Some(request) = self.certificate_reset_queue.pop_front() {
            request.respond(false);
        }
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::ConfettiFrame => {
                if self.confetti.is_some_and(|c| c.finished()) {
                    self.confetti = None;
                }
                Task::none()
            }
            Message::InstallAllToggled(on) => {
                self.install_all = on;
                Task::none()
            }
            Message::OpenSailorsLoot => {
                let _ = open::that("https://sailorsloot.xyz");
                Task::none()
            }
            Message::ComboBoxSelected(value) => {
                self.selected_device = self
                    .devices
                    .iter()
                    .find(|d| d.to_string() == value)
                    .cloned();

                if let ImpactorScreen::Utilities(_) = self.current_screen {
                    let rppairing_enabled = match &self.current_screen {
                        ImpactorScreen::Utilities(screen) => screen.rppairing_enabled,
                        _ => false,
                    };
                    self.current_screen = ImpactorScreen::Utilities(
                        utilties::UtilitiesScreen::new(self.selected_device.clone()),
                    );
                    return Task::done(Message::UtilitiesScreen(utilties::Message::RefreshApps(
                        rppairing_enabled,
                    )));
                }

                Task::none()
            }
            Message::DeviceConnected(device) => {
                if !self.devices.iter().any(|d| d.device_id == device.device_id) {
                    self.devices.push(device.clone());

                    if self.selected_device.is_none() && device.device_id != u32::MAX {
                        self.selected_device = Some(device.clone());
                    }
                }

                if let Some(daemon_devices) = REFRESH_DAEMON_DEVICES.get() {
                    if let Ok(mut devices) = daemon_devices.lock() {
                        // Keep the cable connection when the same device is also on Wi-Fi.
                        let has_cable = devices
                            .get(&device.udid)
                            .is_some_and(|d| !d.is_wifi());
                        if !(device.is_wifi() && has_cable) {
                            devices.insert(device.udid.clone(), device.clone());
                        }
                    }
                }

                if let ImpactorScreen::Utilities(_) = self.current_screen {
                    let rppairing_enabled = match &self.current_screen {
                        ImpactorScreen::Utilities(screen) => screen.rppairing_enabled,
                        _ => false,
                    };
                    self.current_screen = ImpactorScreen::Utilities(
                        utilties::UtilitiesScreen::new(self.selected_device.clone()),
                    );
                    return Task::done(Message::UtilitiesScreen(utilties::Message::RefreshApps(
                        rppairing_enabled,
                    )));
                }

                Task::none()
            }
            Message::DeviceDisconnected(id) => {
                let udid = self
                    .devices
                    .iter()
                    .find(|d| d.device_id == id)
                    .map(|d| d.udid.clone());

                self.devices.retain(|d| d.device_id != id);

                if self.selected_device.as_ref().map(|d| d.device_id) == Some(id) {
                    self.selected_device = self.devices.first().cloned();
                }

                if let (Some(udid), Some(daemon_devices)) = (udid, REFRESH_DAEMON_DEVICES.get()) {
                    if let Ok(mut devices) = daemon_devices.lock() {
                        match self.devices.iter().find(|d| d.udid == udid) {
                            Some(other) => devices.insert(udid, other.clone()),
                            None => devices.remove(&udid),
                        };
                    }
                }

                if let ImpactorScreen::Utilities(_) = self.current_screen {
                    let rppairing_enabled = match &self.current_screen {
                        ImpactorScreen::Utilities(screen) => screen.rppairing_enabled,
                        _ => false,
                    };
                    self.current_screen = ImpactorScreen::Utilities(
                        utilties::UtilitiesScreen::new(self.selected_device.clone()),
                    );
                    return Task::done(Message::UtilitiesScreen(utilties::Message::RefreshApps(
                        rppairing_enabled,
                    )));
                }

                Task::none()
            }
            Message::NavigateToScreen(screen_type) => {
                if screen_type == ImpactorScreenType::Settings {
                    if !matches!(self.current_screen, ImpactorScreen::Progress(_)) {
                        self.previous_screen = Some(Box::new(std::mem::replace(
                            &mut self.current_screen,
                            ImpactorScreen::Main(general::GeneralScreen::new()),
                        )));
                    }
                }

                self.navigate_to_screen(screen_type.clone());

                if screen_type == ImpactorScreenType::Utilities {
                    let rppairing_enabled = match &self.current_screen {
                        ImpactorScreen::Utilities(screen) => screen.rppairing_enabled,
                        _ => false,
                    };
                    return Task::done(Message::UtilitiesScreen(utilties::Message::RefreshApps(
                        rppairing_enabled,
                    )));
                }

                Task::none()
            }

            Message::OpenTab(tab) => {
                if matches!(&self.current_screen, ImpactorScreen::Progress(p) if p.is_installing) {
                    return Task::none();
                }
                // Keep the loaded app while looking at other tabs.
                let previous = std::mem::replace(&mut self.current_screen, ImpactorScreen::Recent);
                if let ImpactorScreen::Installer(installer) = previous {
                    self.installer_screen = Some(installer);
                }
                self.previous_screen = None;
                match tab {
                    ImpactorScreenType::Installer => {
                        let installer = self.installer_screen.take().unwrap_or_else(|| {
                            package::PackageScreen::new(None, SignerOptions::default())
                        });
                        self.current_screen = ImpactorScreen::Installer(installer);
                    }
                    ImpactorScreenType::Status => {
                        self.current_screen = ImpactorScreen::Status(Default::default());
                        return Task::done(Message::StatusScreen(status::Message::Check));
                    }
                    ImpactorScreenType::Recent => {}
                    ImpactorScreenType::Credits => self.current_screen = ImpactorScreen::Credits,
                    other => self.navigate_to_screen(other),
                }
                Task::none()
            }
            Message::StatusScreen(msg) => {
                if let ImpactorScreen::Status(ref mut screen) = self.current_screen {
                    screen.update(msg).map(Message::StatusScreen)
                } else {
                    Task::none()
                }
            }

            Message::TabPressed { shift } => {
                if shift {
                    focus_previous()
                } else {
                    focus_next()
                }
            }
            Message::NextScreen => {
                let next_screen = match self.current_screen {
                    ImpactorScreen::Main(_) => ImpactorScreenType::Installer,
                    ImpactorScreen::Utilities(_) => return Task::none(),
                    ImpactorScreen::Installer(_) => ImpactorScreenType::Progress,
                    ImpactorScreen::Settings(_) => return Task::none(),
                    ImpactorScreen::Progress(_) => return Task::none(),
                    ImpactorScreen::Status(_) | ImpactorScreen::Recent | ImpactorScreen::Credits => return Task::none(),
                };

                self.navigate_to_screen(next_screen);
                Task::none()
            }
            Message::PreviousScreen => match &self.current_screen {
                ImpactorScreen::Main(_) => Task::none(),
                ImpactorScreen::Status(_) | ImpactorScreen::Recent | ImpactorScreen::Credits => {
                    self.navigate_to_screen(ImpactorScreenType::Main);
                    Task::none()
                }
                ImpactorScreen::Utilities(_) => {
                    self.navigate_to_screen(ImpactorScreenType::Main);
                    Task::none()
                }
                ImpactorScreen::Installer(installer) => {
                    Self::cleanup_package_stage(installer);
                    self.navigate_to_screen(ImpactorScreenType::Main);
                    Task::none()
                }
                ImpactorScreen::Progress(_) => {
                    if let Some(installer) = self.installer_screen.take() {
                        self.current_screen = ImpactorScreen::Installer(installer);
                    } else {
                        self.navigate_to_screen(ImpactorScreenType::Main);
                    }
                    Task::none()
                }
                ImpactorScreen::Settings(_) => {
                    if let Some(prev_screen) = self.previous_screen.take() {
                        self.current_screen = *prev_screen;
                    } else {
                        self.navigate_to_screen(ImpactorScreenType::Main);
                    }
                    Task::none()
                }
            },
            Message::TrayIconClicked => Task::done(Message::ShowWindow),
            Message::TrayMenuClicked(id) => {
                if let Some(tray) = &self.tray {
                    if let Some(action) = tray.get_action(&id) {
                        match action {
                            crate::tray::TrayAction::Show => Task::done(Message::ShowWindow),
                            crate::tray::TrayAction::Quit => Task::done(Message::Quit),
                            crate::tray::TrayAction::RefreshApp { udid, app_path } => {
                                Task::done(Message::RefreshAppNow {
                                    udid: udid.clone(),
                                    app_path: app_path.clone(),
                                })
                            }
                            crate::tray::TrayAction::ForgetApp { udid, app_path } => {
                                Task::done(Message::ForgetApp {
                                    udid: udid.clone(),
                                    app_path: app_path.clone(),
                                })
                            }
                        }
                    } else {
                        Task::none()
                    }
                } else {
                    Task::none()
                }
            }
            #[cfg(target_os = "linux")]
            Message::GtkTick => {
                while gtk::glib::MainContext::default().iteration(false) {}
                Task::none()
            }
            #[cfg(target_os = "macos")]
            Message::MacOsActivationTick => {
                if self.main_window.is_none() && crate::macos_app::activation_reopen_requested() {
                    Task::done(Message::RelaunchRequested)
                } else {
                    Task::none()
                }
            }
            Message::RelaunchRequested => {
                if self.main_window.is_none() {
                    Task::done(Message::ShowWindow)
                } else {
                    Task::none()
                }
            }
            Message::CertificateResetRequested(request) => {
                self.certificate_reset_queue.push_back(request);
                if self.main_window.is_none() {
                    Task::done(Message::ShowWindow)
                } else {
                    Task::none()
                }
            }
            Message::ConfirmCertificateReset => {
                self.respond_to_next_certificate_reset(true);
                Task::none()
            }
            Message::CancelCertificateReset => {
                self.respond_to_next_certificate_reset(false);
                Task::none()
            }
            Message::ShowWindow => {
                crate::macos_app::set_main_window_visible(true);
                if let Some(id) = self.main_window {
                    window::gain_focus(id)
                } else {
                    let (id, open_task) = window::open(defaults::default_window_settings());
                    self.main_window = Some(id);
                    open_task.discard()
                }
            }
            Message::HideWindow => {
                if let Some(id) = self.main_window {
                    self.cancel_pending_certificate_resets();
                    self.main_window = None;
                    crate::macos_app::set_main_window_visible(false);
                    window::close(id)
                } else {
                    Task::none()
                }
            }
            Message::Quit => {
                self.tray.take();
                std::process::exit(0);
            }
            Message::LoginWindowMessage(id, msg) => {
                if let Some(login_window) = self.login_windows.get_mut(&id) {
                    let task = login_window.update(msg.clone());

                    if matches!(
                        msg,
                        login_window::Message::LoginSuccess(_)
                            | login_window::Message::LoginCancel
                            | login_window::Message::TwoFactorCancel
                    ) {
                        self.login_windows.remove(&id);
                        self.account_store = Some(Self::init_account_store_sync());

                        if let ImpactorScreen::Settings(_) = self.current_screen {
                            self.current_screen =
                                ImpactorScreen::Settings(settings::SettingsScreen::new());
                        }

                        if self.pending_installation {
                            if matches!(msg, login_window::Message::LoginSuccess(_)) {
                                self.pending_installation = false;
                                return Task::batch(vec![
                                    window::close(id),
                                    Task::done(Message::InstallerScreen(
                                        package::Message::RequestInstallation,
                                    )),
                                ]);
                            }
                        }

                        return window::close(id);
                    }

                    task.map(move |msg| Message::LoginWindowMessage(id, msg))
                } else {
                    Task::none()
                }
            }
            Message::MainScreen(msg) => {
                if let ImpactorScreen::Main(ref mut screen) = self.current_screen {
                    let task = screen.update(msg.clone()).map(Message::MainScreen);

                    if let general::Message::NavigateToInstaller(package) = msg {
                        let mut options = SignerOptions::default();
                        package.load_into_signer_options(&mut options);
                        if let Some(stale) = self.installer_screen.take() {
                            Self::cleanup_package_stage(&stale);
                        }
                        self.current_screen = ImpactorScreen::Installer(
                            package::PackageScreen::new(Some(package), options),
                        );
                    } else if let general::Message::NavigateToUtilities = msg {
                        let rppairing_enabled = match &self.current_screen {
                            ImpactorScreen::Utilities(screen) => screen.rppairing_enabled,
                            _ => false,
                        };
                        self.current_screen = ImpactorScreen::Utilities(
                            utilties::UtilitiesScreen::new(self.selected_device.clone()),
                        );
                        return Task::done(Message::UtilitiesScreen(
                            utilties::Message::RefreshApps(rppairing_enabled),
                        ));
                    }

                    task
                } else {
                    Task::none()
                }
            }
            Message::UtilitiesScreen(msg) => {
                if let ImpactorScreen::Utilities(ref mut screen) = self.current_screen {
                    screen.update(msg).map(Message::UtilitiesScreen)
                } else {
                    Task::none()
                }
            }
            Message::SettingsScreen(msg) => {
                if let ImpactorScreen::Settings(ref mut screen) = self.current_screen {
                    match msg {
                        settings::Message::CheckQuota => {
                            let account = self
                                .account_store
                                .as_ref()
                                .and_then(|s| s.selected_account().cloned());
                            let waiting = screen.update(msg).map(Message::SettingsScreen);
                            let fetch = Task::perform(
                                async move {
                                    std::thread::spawn(move || {
                                        let account = account.ok_or("Add an Apple ID first")?;
                                        tokio::runtime::Runtime::new()
                                            .map_err(|e| e.to_string())?
                                            .block_on(subscriptions::fetch_quota(&account))
                                    })
                                    .join()
                                    .unwrap_or_else(|_| Err("Quota check stopped".to_string()))
                                },
                                |r| Message::SettingsScreen(settings::Message::QuotaLoaded(r)),
                            );
                            Task::batch([waiting, fetch])
                        }
                        settings::Message::ShowLogin => {
                            let (login_window, task) = login_window::LoginWindow::new();
                            let id = login_window.window_id().unwrap();
                            self.login_windows.insert(id, login_window);
                            task.map(move |msg| Message::LoginWindowMessage(id, msg))
                        }
                        settings::Message::SelectAccount(index) => {
                            if let Some(store) = &mut self.account_store {
                                let mut emails: Vec<_> = store.accounts().keys().cloned().collect();
                                emails.sort();
                                if let Some(email) = emails.get(index) {
                                    let _ = store.account_select_sync(email);
                                }
                            }
                            Task::none()
                        }
                        settings::Message::RemoveAccount(index) => {
                            if let Some(store) = &mut self.account_store {
                                let mut emails: Vec<_> = store.accounts().keys().cloned().collect();
                                emails.sort();
                                if let Some(email) = emails.get(index) {
                                    let _ = store.accounts_remove_sync(email);
                                }
                            }
                            Task::none()
                        }
                        settings::Message::ExportP12 => {
                            if let Some(account) = self
                                .account_store
                                .as_ref()
                                .and_then(|s| s.selected_account().cloned())
                            {
                                std::thread::spawn(move || {
                                    let rt = tokio::runtime::Builder::new_current_thread()
                                        .enable_all()
                                        .build()
                                        .unwrap();

                                    let _ = rt.block_on(async move {
                                        crate::subscriptions::export_certificate(account).await
                                    });
                                });
                            }
                            Task::none()
                        }
                        settings::Message::ToggleAutoStart(enabled) => {
                            if let Err(err) = crate::startup::set_auto_start_enabled(enabled) {
                                log::error!("Failed to update auto-start: {err}");
                            }
                            Task::none()
                        }
                        settings::Message::FetchTeams(ref email) => {
                            if let Some(account_store) = &self.account_store {
                                if let Some(account) = account_store.accounts().get(email) {
                                    let account_clone = account.clone();
                                    let email_clone = email.clone();

                                    return Task::perform(
                                        async move {
                                            let (tx, rx) = std::sync::mpsc::channel();

                                            std::thread::spawn(move || {
                                                let rt = tokio::runtime::Runtime::new().unwrap();
                                                let result = rt.block_on(async move {
                                                    crate::subscriptions::fetch_teams(
                                                        &account_clone,
                                                    )
                                                    .await
                                                    .unwrap_or_else(|e| {
                                                        log::error!("Failed to fetch teams: {}", e);
                                                        Vec::new()
                                                    })
                                                });
                                                let _ = tx.send(result);
                                            });

                                            rx.recv().unwrap_or_default()
                                        },
                                        move |teams| {
                                            Message::SettingsScreen(settings::Message::TeamsLoaded(
                                                email_clone,
                                                teams,
                                            ))
                                        },
                                    );
                                }
                            }
                            screen.update(msg).map(Message::SettingsScreen)
                        }
                        settings::Message::SelectTeam(ref email, ref team_id) => {
                            if let Some(store) = &mut self.account_store {
                                if let Err(e) =
                                    store.update_account_team_sync(email, team_id.clone())
                                {
                                    log::error!("Failed to update team: {:?}", e);
                                } else {
                                    self.account_store = Some(Self::init_account_store_sync());
                                }
                            }
                            screen.update(msg).map(Message::SettingsScreen)
                        }
                        settings::Message::SelectLocale(choice) => {
                            self.selected_locale = choice.clone();
                            let effective = choice
                                .clone()
                                .or_else(|| current_locale::current_locale().ok())
                                .unwrap_or_else(|| "en".to_string());
                            rust_i18n::set_locale(&effective);
                            if let Some(store) = &mut self.account_store {
                                if let Err(err) = store.set_locale_sync(choice) {
                                    log::error!("Failed to persist locale: {err}");
                                }
                            }
                            Task::none()
                        }
                        _ => screen.update(msg).map(Message::SettingsScreen),
                    }
                } else {
                    Task::none()
                }
            }
            Message::InstallerScreen(msg) => {
                if let ImpactorScreen::Installer(ref mut screen) = self.current_screen {
                    match msg {
                        package::Message::Back => Task::done(Message::PreviousScreen),
                        package::Message::RequestInstallation => {
                            if screen.selected_package.is_none() {
                                return Task::none();
                            }

                            use plume_utils::SignerMode;
                            if matches!(screen.options.mode, SignerMode::Pem) {
                                if self
                                    .account_store
                                    .as_ref()
                                    .and_then(|s| s.selected_account())
                                    .is_none()
                                {
                                    self.pending_installation = true;

                                    let (login_window, task) = login_window::LoginWindow::new();
                                    let id = login_window.window_id().unwrap();
                                    self.login_windows.insert(id, login_window);
                                    return task
                                        .map(move |msg| Message::LoginWindowMessage(id, msg));
                                }
                            }

                            self.start_installation_task()
                        }
                        _ => screen.update(msg).map(Message::InstallerScreen),
                    }
                } else {
                    Task::none()
                }
            }
            Message::ProgressScreen(msg) => {
                if let ImpactorScreen::Progress(ref mut screen) = self.current_screen {
                    // 100 is only sent once every device has installed successfully.
                    if matches!(msg, progress::Message::InstallationProgress(_, 100)) {
                        self.confetti = Some(confetti::Confetti::new());
                    }
                    match msg {
                        progress::Message::Back => Task::done(Message::PreviousScreen),
                        progress::Message::InstallationFinished => {
                            Task::done(Message::UpdateTrayMenu)
                        }
                        _ => screen.update(msg).map(Message::ProgressScreen),
                    }
                } else {
                    Task::none()
                }
            }
            Message::RefreshAppNow { udid, app_path } => {
                if let Some(daemon_devices) = REFRESH_DAEMON_DEVICES.get() {
                    let daemon_devices = daemon_devices.clone();
                    let store_opt = self.account_store.clone();

                    std::thread::spawn(move || {
                        let rt = tokio::runtime::Builder::new_current_thread()
                            .enable_all()
                            .build()
                            .unwrap();

                        rt.block_on(async move {
                            if let Some(store) = store_opt {
                                if let Some(refresh_device) = store.get_refresh_device(&udid) {
                                    if let Some(app) = refresh_device
                                        .apps
                                        .iter()
                                        .find(|a| a.path.to_string_lossy() == app_path)
                                    {
                                        let start = std::time::Instant::now();
                                        let timeout = std::time::Duration::from_secs(60);

                                        log::info!(
                                            "Attempting to refresh app at {:?} on device {}, waiting...",
                                            app.path, udid
                                        );

                                        let device_opt = loop {
                                            if start.elapsed() > timeout {
                                                log::error!("Timeout waiting for device {}", udid);
                                                break None;
                                            }

                                            if let Ok(devices) = daemon_devices.lock() {
                                                if let Some(dev) = devices.get(&udid) {
                                                    break Some(dev.clone());
                                                }
                                            }
                                            tokio::time::sleep(std::time::Duration::from_secs(1))
                                                .await;
                                        };

                                        if let Some(device) = device_opt {
                                            let daemon = crate::refresh::RefreshDaemon::new();
                                            if let Err(e) = daemon
                                                .refresh_app(&store, refresh_device, app, &device)
                                                .await
                                            {
                                                log::error!(
                                                    "Failed to refresh app at {:?} on device {}: {}",
                                                    app.path,
                                                    udid,
                                                    e
                                                );
                                                notify_rust::Notification::new()
                                                    .summary("PurpleReign")
                                                    .body(&format!(
                                                        "Failed to refresh {} for {}: {}",
                                                        app.name.as_deref().unwrap_or("???"),
                                                        &refresh_device.name,
                                                        e
                                                    ))
                                                    .show()
                                                    .ok();
                                            }
                                        }
                                    }
                                }
                            }
                        });
                    });
                }
                Task::done(Message::UpdateTrayMenu)
            }
            Message::ForgetApp { udid, app_path } => {
                if let Some(store) = &mut self.account_store {
                    if let Some(mut refresh_device) = store.get_refresh_device(&udid).cloned() {
                        if let Some(app) = refresh_device
                            .apps
                            .iter()
                            .find(|a| a.path.to_string_lossy() == app_path)
                        {
                            let app_path_buf = app.path.clone();
                            std::thread::spawn(move || {
                                if app_path_buf.exists() {
                                    if let Err(e) = std::fs::remove_dir_all(&app_path_buf) {
                                        log::error!(
                                            "Failed to delete app at {:?}: {}",
                                            app_path_buf,
                                            e
                                        );
                                    } else {
                                        log::info!("Deleted app at {:?}", app_path_buf);
                                    }
                                }
                            });
                        }

                        refresh_device
                            .apps
                            .retain(|a| a.path.to_string_lossy() != app_path);

                        if refresh_device.apps.is_empty() {
                            let _ = store.remove_refresh_device_sync(&udid);
                        } else {
                            let _ = store.add_or_update_refresh_device_sync(refresh_device);
                        }

                        self.account_store = Some(Self::init_account_store_sync());
                    }
                }
                Task::done(Message::UpdateTrayMenu)
            }
            Message::UpdateTrayMenu => {
                self.account_store = Some(Self::init_account_store_sync());

                if let Some(store) = &self.account_store {
                    match &mut self.tray {
                        Some(existing_tray) => {
                            existing_tray.update_refresh_apps(&store);
                        }
                        None => {
                            let mut new_tray = ImpactorTray::new();
                            new_tray.update_refresh_apps(&store);
                            self.tray = Some(new_tray);
                        }
                    }
                }
                Task::none()
            }
            Message::StartInstallation => Task::none(),
        }
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let device_subscription = subscriptions::device_listener();

        let tray_subscription = subscriptions::tray_subscription();

        let hover_subscription = if let ImpactorScreen::Main(_) = self.current_screen {
            subscriptions::file_hover_subscription()
        } else {
            Subscription::none()
        };

        let progress_subscription =
            if let ImpactorScreen::Progress(ref progress) = self.current_screen {
                subscriptions::installation_progress_listener(progress.progress_rx.clone()).map(
                    |(status, progress_val)| {
                        Message::ProgressScreen(progress::Message::InstallationProgress(
                            status,
                            progress_val,
                        ))
                    },
                )
            } else {
                Subscription::none()
            };

        let tab_subscription = event::listen_with(|event, status, _window| match (event, status) {
            (
                Event::Keyboard(keyboard::Event::KeyPressed {
                    key: Key::Named(key::Named::Tab),
                    modifiers,
                    ..
                }),
                Status::Ignored,
            ) => Some(Message::TabPressed { shift: modifiers.shift() }),
            _ => None,
        });

        let tray_menu_refresh_subscription = subscriptions::tray_menu_refresh_subscription();
        let certificate_reset_subscription = subscriptions::certificate_reset_subscription();
        let relaunch_subscription = subscriptions::relaunch_subscription();

        let close_subscription = iced::event::listen_with(|event, _status, _id| {
            if let iced::Event::Window(window::Event::CloseRequested) = event {
                return Some(Message::HideWindow);
            }
            None
        });

        // Redraw every frame, but only while confetti is falling.
        let confetti_subscription = if self.confetti.is_some() {
            window::frames().map(|_| Message::ConfettiFrame)
        } else {
            Subscription::none()
        };

        Subscription::batch(vec![
            confetti_subscription,
            device_subscription,
            tray_subscription,
            hover_subscription,
            progress_subscription,
            tray_menu_refresh_subscription,
            certificate_reset_subscription,
            relaunch_subscription,
            close_subscription,
            tab_subscription,
        ])
    }

    pub fn view(&self, window_id: window::Id) -> Element<'_, Message> {
        if let Some(login_window) = self.login_windows.get(&window_id) {
            return login_window
                .view()
                .map(move |msg| Message::LoginWindowMessage(window_id, msg));
        }

        let has_device = self.selected_device.is_some();
        let page = column![self.view_top_bar(), self.view_current_screen(has_device)]
            .spacing(14);
        let base: Element<'_, Message> = row![
            self.view_rail(),
            container(page).padding([18, 24]).width(Fill).height(Fill),
        ]
        .into();

        // Always a stack, so the page underneath keeps its state when confetti starts.
        let top: Element<'_, Message> = if self.certificate_reset_queue.front().is_some() {
            self.view_certificate_reset_prompt()
        } else if let Some(confetti) = self.confetti {
            iced::widget::canvas(confetti).width(Fill).height(Fill).into()
        } else {
            text("").into()
        };
        stack![base, top].into()
    }

    fn view_current_screen(&self, has_device: bool) -> Element<'_, Message> {
        match &self.current_screen {
            ImpactorScreen::Main(screen) => screen
                .view(self.selected_device.as_ref())
                .map(Message::MainScreen),
            ImpactorScreen::Utilities(screen) => screen.view().map(Message::UtilitiesScreen),
            ImpactorScreen::Settings(screen) => screen
                .view(&self.account_store, &self.selected_locale)
                .map(Message::SettingsScreen),
            ImpactorScreen::Installer(screen) => {
                screen.view(has_device).map(Message::InstallerScreen)
            }
            ImpactorScreen::Progress(screen) => screen.view().map(Message::ProgressScreen),
            ImpactorScreen::Status(screen) => screen.view().map(Message::StatusScreen),
            ImpactorScreen::Recent => recents::view(),
            ImpactorScreen::Credits => credits(),
        }
    }

    fn view_rail(&self) -> Element<'_, Message> {
        use ImpactorScreenType as T;
        let current = match &self.current_screen {
            ImpactorScreen::Main(_) | ImpactorScreen::Utilities(_) => T::Main,
            ImpactorScreen::Installer(_) | ImpactorScreen::Progress(_) => T::Installer,
            ImpactorScreen::Settings(_) => T::Settings,
            ImpactorScreen::Status(_) => T::Status,
            ImpactorScreen::Recent => T::Recent,
            ImpactorScreen::Credits => T::Credits,
        };
        let busy = matches!(&self.current_screen, ImpactorScreen::Progress(p) if p.is_installing);
        let item = |icon, name: &'static str, tab: T| {
            button(row![appearance::icon(icon), text(name).size(14)].spacing(10))
                .on_press_maybe((!busy).then(|| Message::OpenTab(tab.clone())))
                .style(style::nav_button(current == tab))
                .padding([10, 12])
                .width(Fill)
        };

        // Room for the macOS window buttons, which sit over the rail.
        let top = if cfg!(target_os = "macos") { 22.0 } else { 0.0 };

        style::rail(
            column![
                container(text("")).height(top),
                brand(),
                container(text("")).height(10),
                item(appearance::WRENCH, "Workbench", T::Main),
                item(appearance::FILE, "Recipe", T::Installer),
                item(appearance::GEAR, "Accounts", T::Settings),
                item(appearance::STAR, "Apple status", T::Status),
                item(appearance::DOWNLOAD, "Recent apps", T::Recent),
                item(appearance::STAR, "Credits", T::Credits),
                container(text("")).height(Fill),
                version_line(),
            ]
            .spacing(6),
        )
        .into()
    }

    fn view_top_bar(&self) -> Element<'_, Message> {
        let device_names: Vec<String> = self.devices.iter().map(|d| d.to_string()).collect();
        let selected = self.selected_device.as_ref().map(|d| d.to_string());

        let count = self.install_targets().len();
        let all: Element<'_, Message> = if count > 1 {
            iced::widget::checkbox(self.install_all)
                .label(format!("Install on all {count} devices"))
                .on_toggle(Message::InstallAllToggled)
                .into()
        } else {
            text("").into()
        };

        row![
            all,
            container(text("")).width(Fill),
            pick_list(device_names, selected, Message::ComboBoxSelected)
                .style(appearance::s_pick_list)
                .placeholder("No device")
                .width(250),
        ]
        .into()
    }

    /// Every plugged-in or Wi-Fi device once, preferring the USB connection.
    fn install_targets(&self) -> Vec<Device> {
        let mut targets: Vec<Device> = Vec::new();
        for device in self.devices.iter().filter(|d| !d.is_mac) {
            match targets.iter_mut().find(|d| d.udid == device.udid) {
                Some(seen) if seen.is_wifi() && !device.is_wifi() => *seen = device.clone(),
                Some(_) => {}
                None => targets.push(device.clone()),
            }
        }
        targets
    }

    fn view_certificate_reset_prompt(&self) -> Element<'_, Message> {
        let Some(request) = self.certificate_reset_queue.front() else {
            return container(text("")).into();
        };

        let actions = row![
            button(text("Cancel"))
                .on_press(Message::CancelCertificateReset)
                .style(appearance::s_button),
            button(text("Continue"))
                .on_press(Message::ConfirmCertificateReset)
                .style(appearance::p_button),
        ]
        .spacing(appearance::THEME_PADDING);

        let dialog = container(
            column![
                text("Certificate reset required").size(appearance::THEME_FONT_SIZE + 2.0),
                text(&request.message),
                actions,
            ]
            .spacing(appearance::THEME_PADDING),
        )
        .padding(appearance::THEME_PADDING * 2.0)
        .max_width(420.0)
        .style(|theme: &iced::Theme| container::Style {
            background: Some(iced::Background::Color(theme.palette().background)),
            border: iced::Border {
                width: 1.0,
                color: theme.palette().warning,
                radius: appearance::THEME_CORNER_RADIUS.into(),
            },
            ..Default::default()
        });

        container(dialog)
            .width(Fill)
            .height(Fill)
            .center(Fill)
            .style(|_theme: &iced::Theme| container::Style {
                background: Some(iced::Background::Color(iced::Color {
                    r: 0.0,
                    g: 0.0,
                    b: 0.0,
                    a: 0.45,
                })),
                ..Default::default()
            })
            .into()
    }

    fn navigate_to_screen(&mut self, screen_type: ImpactorScreenType) {
        match screen_type {
            ImpactorScreenType::Main => {
                self.current_screen = ImpactorScreen::Main(general::GeneralScreen::new());
            }
            ImpactorScreenType::Utilities => {
                self.current_screen = ImpactorScreen::Utilities(utilties::UtilitiesScreen::new(
                    self.selected_device.clone(),
                ));
            }
            ImpactorScreenType::Settings => {
                self.current_screen = ImpactorScreen::Settings(settings::SettingsScreen::new());
            }
            ImpactorScreenType::Progress => {
                self.current_screen = ImpactorScreen::Progress(progress::ProgressScreen::new());
            }
            _ => {}
        }
    }

    fn cleanup_package_stage(installer: &package::PackageScreen) {
        if std::env::var("PLUME_DELETE_AFTER_FINISHED").is_ok() {
            return;
        }
        if let Some(package) = installer.selected_package.clone() {
            package.remove_package_stage();
        }
    }

    fn start_installation_task(&mut self) -> Task<Message> {
        if let ImpactorScreen::Installer(installer) = &self.current_screen {
            let Some(package) = installer.selected_package.clone() else {
                return Task::none();
            };

            let all = self.install_targets();
            let devices: Vec<Option<Device>> = if self.install_all && all.len() > 1 {
                all.into_iter().map(Some).collect()
            } else {
                vec![self.selected_device.clone()]
            };
            let options = installer.options.clone();
            let account = self
                .account_store
                .as_ref()
                .and_then(|s| s.selected_account().cloned());
            let mut store = self.account_store.clone();

            let (tx, rx) = std::sync::mpsc::channel();
            let progress_rx = std::sync::Arc::new(std::sync::Mutex::new(rx));

            let mut progress_screen = progress::ProgressScreen::new();
            progress_screen.start_installation(progress_rx.clone());

            let previous = std::mem::replace(
                &mut self.current_screen,
                ImpactorScreen::Progress(progress_screen),
            );
            if let ImpactorScreen::Installer(installer) = previous {
                if let Some(stale) = self.installer_screen.replace(installer) {
                    Self::cleanup_package_stage(&stale);
                }
            }

            use plume_utils::PlistInfoTrait;
            let entry = crate::recent::Entry {
                name: options
                    .custom_name
                    .clone()
                    .or_else(|| package.get_name())
                    .unwrap_or_else(|| "App".to_string()),
                bundle_id: options
                    .custom_identifier
                    .clone()
                    .or_else(|| package.get_bundle_identifier())
                    .unwrap_or_default(),
                version: options
                    .custom_version
                    .clone()
                    .or_else(|| package.get_version())
                    .unwrap_or_default(),
                device: "Exported".to_string(),
                when: chrono::Utc::now(),
            };

            std::thread::spawn(move || {
                let rt = tokio::runtime::Runtime::new().unwrap();
                    rt.block_on(async move {
                    let total = devices.len();
                    let mut failed = Vec::new();
                    for (index, device) in devices.iter().enumerate() {
                        let name = device
                            .as_ref()
                            .map(|d| d.name.clone())
                            .unwrap_or_else(|| "Exported".to_string());

                        // Label each device's progress and hold back 100% until the end.
                        let (step_tx, step_rx) = std::sync::mpsc::channel::<(String, i32)>();
                        let out = tx.clone();
                        let label = if total > 1 {
                            format!("[{}/{total} {name}] ", index + 1)
                        } else {
                            String::new()
                        };
                        let forward = std::thread::spawn(move || {
                            for (status, progress) in step_rx {
                                let _ = out.send((format!("{label}{status}"), progress.min(99)));
                            }
                        });

                        let result = subscriptions::run_installation(
                            &package,
                            device.as_ref(),
                            &options,
                            account.as_ref(),
                            store.as_mut(),
                            &step_tx,
                        )
                        .await;
                        drop(step_tx);
                        let _ = forward.join();

                        match result {
                            Ok(()) => crate::recent::record(crate::recent::Entry {
                                device: name,
                                when: chrono::Utc::now(),
                                ..entry.clone()
                            }),
                            Err(e) if total > 1 => failed.push(format!("{name}: {e}")),
                            Err(e) => failed.push(e),
                        }
                    }
                    let _ = if failed.is_empty() {
                        tx.send(("Installation complete!".to_string(), 100))
                    } else {
                        tx.send((format!("Error: {}", failed.join("; ")), -1))
                    };
                });
            });

            Task::none()
        } else {
            Task::none()
        }
    }
}

/// "v3.4.0 powered by SailorsLoot", with the name linking to the site.
fn version_line<'a>() -> Element<'a, Message> {
    column![
        style::muted(concat!("v", env!("CARGO_PKG_VERSION"), " powered by")),
        button(text("SailorsLoot").size(12).color(style::LILAC))
            .on_press(Message::OpenSailorsLoot)
            .style(button::text)
            .padding(0),
    ]
    .spacing(2)
    .into()
}

fn credits<'a>() -> Element<'a, Message> {
    static ICON: std::sync::OnceLock<image::Handle> = std::sync::OnceLock::new();
    let icon = ICON.get_or_init(|| {
        image::Handle::from_bytes(
            include_bytes!("./general.png")
                .as_slice(),
        )
    });

    column![
        style::title("Credits", "Who made this"),
        style::card(
            column![
                image(icon.clone()).height(140),
                text("PurpleReign").size(24),
                text("shadowh4ck3r").size(16).color(style::LILAC),
                version_line(),
            ]
            .spacing(10)
            .width(Fill)
            .align_x(iced::Center),
        ),
    ]
    .spacing(18)
    .into()
}

/// The name in the rail, with the app icon standing in for the "u".
fn brand<'a>() -> Element<'a, Message> {
    static ICON: std::sync::OnceLock<image::Handle> = std::sync::OnceLock::new();
    let icon = ICON
        .get_or_init(|| image::Handle::from_bytes(include_bytes!("./brand.png").as_slice()));
    let part = |value| text(value).size(22).color(style::LILAC);

    row![
        part("P"),
        image(icon.clone()).height(28),
        part("rpleReign"),
    ]
    .spacing(0)
    .align_y(iced::Center)
    .into()
}
