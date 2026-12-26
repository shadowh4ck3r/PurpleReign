use std::time::Duration;

use iced::widget::{button, column, row, scrollable, text};
use iced::{Element, Fill, Task};
use omnisette::identity;

use crate::{
    appearance::{self, style},
    remote_config,
};

const APPLE: &str = "https://gsa.apple.com/grandslam/GsService2";

#[derive(Debug, Clone)]
pub enum Message {
    Check,
    Checked(Vec<(String, Result<u16, String>)>),
    Reset,
}

#[derive(Debug, Default)]
pub struct StatusScreen {
    checking: bool,
    results: Vec<(String, Result<u16, String>)>,
}

/// Asks Apple and every Anisette server for an answer.
fn probe() -> Vec<(String, Result<u16, String>)> {
    let Ok(rt) = tokio::runtime::Runtime::new() else {
        return Vec::new();
    };
    let active = remote_config::active();
    rt.block_on(async {
        let mut out = Vec::new();

        let apple = async {
            let client = plume_core::client().map_err(|e| e.to_string())?;
            // Apple can refuse a bare request with 503, so ask the way a sign-in does.
            let mut request = client
                .post(APPLE)
                .timeout(Duration::from_secs(8))
                .header("Content-Type", "text/x-xml-plist")
                .header("Accept", "*/*")
                .header("X-Apple-I-Client-Bundle-Id", "dev.khcrysalis.PlumeImpactor")
                .header("X-Apple-Client-App-Name", "Impactor")
                .body("<?xml version=\"1.0\" encoding=\"UTF-8\"?><plist version=\"1.0\"><dict/></plist>");
            if let Some(a) = active {
                request = request
                    .header("X-Mme-Client-Info", &a.identity.client_info)
                    .header("User-Agent", &a.identity.user_agent);
            }
            let response = request.send().await.map_err(|e| e.to_string())?;
            Ok(response.status().as_u16())
        };
        out.push((APPLE.to_string(), apple.await));

        for server in active.map(|a| a.servers.clone()).unwrap_or_default() {
            let answer = reqwest::Client::new()
                .get(format!("{server}/v3/client_info"))
                .timeout(Duration::from_secs(5))
                .send()
                .await
                .map(|r| r.status().as_u16())
                .map_err(|_| "no answer".to_string());
            out.push((server, answer));
        }
        out
    })
}

impl StatusScreen {
    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Check => {
                self.checking = true;
                Task::perform(
                    async { std::thread::spawn(probe).join().unwrap_or_default() },
                    Message::Checked,
                )
            }
            Message::Checked(results) => {
                self.checking = false;
                self.results = results;
                Task::none()
            }
            Message::Reset => {
                identity::reset(&crate::defaults::get_data_path());
                Task::none()
            }
        }
    }

    fn line(&self, name: String, url: &str) -> Element<'_, Message> {
        let (state, color) = match self.results.iter().find(|(u, _)| u == url) {
            None if self.checking => ("Checking…".to_string(), style::MUTED),
            None => ("Not checked".to_string(), style::MUTED),
            // Apple answers 503 when it blocks the client. Other codes mean it is reachable.
            Some((_, Ok(code))) if *code < 500 => ("Online".to_string(), style::LILAC),
            Some((_, Ok(code))) => (format!("Error {code}"), style::GOLD),
            Some((_, Err(_))) => ("No answer".to_string(), style::GOLD),
        };
        row![
            text(name).size(13).width(Fill),
            text(state).size(13).color(color)
        ]
        .into()
    }

    pub fn view(&self) -> Element<'_, Message> {
        let active = remote_config::active();
        let dir = crate::defaults::get_data_path();

        let mut servers = column![
            style::label("Connections"),
            self.line("Apple sign-in".to_string(), APPLE),
        ]
        .spacing(10);
        for (i, server) in active.map(|a| a.servers.as_slice()).unwrap_or_default().iter().enumerate()
        {
            servers = servers.push(self.line(format!("{}. {server}", i + 1), server));
        }
        servers = servers.push(
            button(text(if self.checking { "Checking…" } else { "Check now" }).size(13))
                .on_press_maybe((!self.checking).then_some(Message::Check))
                .style(appearance::p_button)
                .padding([8, 16]),
        );

        let accepted = if identity::is_accepted(&dir) {
            "Accepted by Apple. It will not be replaced."
        } else {
            "Not used for a sign-in yet."
        };
        let mut identity_card = column![
            style::label("Device identity"),
            text(accepted).size(13),
        ]
        .spacing(8);
        if let Some(a) = active {
            identity_card = identity_card
                .push(style::muted(a.identity.client_info.as_str()))
                .push(style::muted(format!(
                    "Lock: {}  ·  Settings from: {}",
                    if a.locked { "on" } else { "off" },
                    a.source
                )));
        }
        identity_card = identity_card.push(
            button(text("Reset identity").size(13))
                .on_press(Message::Reset)
                .style(appearance::s_button)
                .padding([8, 16]),
        );

        let mut page = column![style::card(servers), style::card(identity_card)].spacing(14);
        if let Some(v) = active.and_then(|a| a.update_required.as_ref()) {
            page = column![
                style::card(
                    text(format!("Update needed: version {v} or newer."))
                        .color(style::GOLD)
                ),
                page
            ]
            .spacing(14);
        }

        column![
            style::title("Apple status", "Sign-in connection and your device identity"),
            scrollable(page).height(Fill),
        ]
        .spacing(18)
        .into()
    }
}
