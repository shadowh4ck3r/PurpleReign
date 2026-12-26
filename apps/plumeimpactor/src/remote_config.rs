//! Settings that can change without a rebuild, read from client-config.json on GitHub.

use std::{fs, path::Path, time::Duration};

const URL: &str =
    "https://raw.githubusercontent.com/shadowh4ck3r/PurpleReign/main/client-config.json";

#[derive(serde::Deserialize, Default)]
#[serde(default)]
struct Config {
    anisette_servers: Vec<String>,
    client_info: String,
    user_agent: String,
}

fn fetch() -> Option<String> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .ok()?;
    rt.block_on(async {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(4))
            .build()
            .ok()?;
        let response = client.get(URL).send().await.ok()?;
        response.error_for_status().ok()?.text().await.ok()
    })
}

/// Fetches the config (or uses the last good copy) and exports it for the sign-in code.
/// Variables already set by the user win.
pub fn apply(data_dir: &Path) {
    let cache = data_dir.join("client-config.json");
    let remote = fetch().filter(|t| serde_json::from_str::<Config>(t).is_ok());
    if let Some(text) = &remote {
        let _ = fs::write(&cache, text);
    }
    let Some(config) = remote
        .or_else(|| fs::read_to_string(&cache).ok())
        .and_then(|t| serde_json::from_str::<Config>(&t).ok())
    else {
        return;
    };

    let servers: Vec<&str> = config
        .anisette_servers
        .iter()
        .map(String::as_str)
        .filter(|u| u.starts_with("https://"))
        .collect();

    set("IMPACTOR_ANISETTE_URL", &servers.join(","));
    set("IMPACTOR_CLIENT_INFO", &config.client_info);
    set("IMPACTOR_USER_AGENT", &config.user_agent);

    // A device identity only works with the client it was set up as.
    let marker = data_dir.join("client-info.used");
    let previous = fs::read_to_string(&marker).unwrap_or_default();
    if previous != config.client_info {
        let _ = fs::remove_file(data_dir.join("state-v2.plist"));
        let _ = fs::write(&marker, &config.client_info);
    }
}

fn set(key: &str, value: &str) {
    if !value.is_empty() && std::env::var_os(key).is_none() {
        // SAFETY: called from main before other threads exist.
        unsafe { std::env::set_var(key, value) };
    }
}
