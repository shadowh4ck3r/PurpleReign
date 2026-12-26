//! Settings that can change without a rebuild, read from client-config.json on GitHub.

use std::{fs, path::Path, sync::OnceLock, time::Duration};

use omnisette::{adi_proxy, identity};

const URL: &str =
    "https://raw.githubusercontent.com/shadowh4ck3r/PurpleReign/main/client-config.json";

#[derive(serde::Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Config {
    pub min_version: String,
    pub client_info: String,
    pub user_agent: String,
    pub anisette_servers: Vec<String>,
    pub enforce_persistent_device_id: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            min_version: String::new(),
            client_info: String::new(),
            user_agent: String::new(),
            anisette_servers: Vec::new(),
            enforce_persistent_device_id: true,
        }
    }
}

/// What this launch ended up using.
#[derive(Debug)]
pub struct Active {
    pub source: &'static str,
    pub servers: Vec<String>,
    pub identity: identity::ClientStrings,
    pub locked: bool,
    pub update_required: Option<String>,
}

static ACTIVE: OnceLock<Active> = OnceLock::new();

pub fn active() -> Option<&'static Active> {
    ACTIVE.get()
}

fn fetch() -> Option<String> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .ok()?;
    rt.block_on(async {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(5))
            .build()
            .ok()?;
        let response = client.get(URL).send().await.ok()?;
        response.error_for_status().ok()?.text().await.ok()
    })
}

fn parse(text: &str) -> Option<Config> {
    serde_json::from_str(text).ok()
}

fn version(v: &str) -> Vec<u32> {
    v.split('.').map(|p| p.parse().unwrap_or(0)).collect()
}

fn or_default(value: &str, default: &str) -> String {
    if value.is_empty() { default } else { value }.to_string()
}

/// Fetches the config (or the last good copy) and exports it for the sign-in code.
/// Must run before any thread is started.
pub fn apply(data_dir: &Path) {
    let cache = data_dir.join("client-config.json");
    let online = fetch().filter(|t| parse(t).is_some());
    if let Some(text) = &online {
        let _ = fs::write(&cache, text);
    }
    let (source, config) = match online.as_deref().and_then(parse) {
        Some(config) => ("GitHub", config),
        None => match fs::read_to_string(&cache).ok().as_deref().and_then(parse) {
            Some(config) => ("Saved copy (offline)", config),
            None => ("Built in", Config::default()),
        },
    };

    let wanted = identity::ClientStrings {
        client_info: or_default(&config.client_info, adi_proxy::LOOKUP_CLIENT_INFO),
        user_agent: or_default(&config.user_agent, adi_proxy::GSA_USER_AGENT),
    };
    let strings = identity::pin(data_dir, wanted, config.enforce_persistent_device_id);

    let servers: Vec<String> = config
        .anisette_servers
        .iter()
        .filter(|u| u.starts_with("https://"))
        .cloned()
        .collect();

    set("IMPACTOR_ANISETTE_URL", &servers.join(","));
    set("IMPACTOR_CLIENT_INFO", &strings.client_info);
    set("IMPACTOR_USER_AGENT", &strings.user_agent);

    let update_required = (version(&config.min_version) > version(env!("CARGO_PKG_VERSION")))
        .then(|| config.min_version.clone());

    let _ = ACTIVE.set(Active {
        source,
        servers,
        identity: strings,
        locked: config.enforce_persistent_device_id,
        update_required,
    });
}

fn set(key: &str, value: &str) {
    if !value.is_empty() {
        // SAFETY: called from main before other threads exist.
        unsafe { std::env::set_var(key, value) };
    }
}
