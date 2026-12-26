//! The single device identity used for Anisette setup, Apple ID sign-in and 2FA.
//!
//! Apple rejects an identity (-22410) that was set up as one client and then signs in as
//! another, so the client strings are pinned to the identity the first time it is used.
//! The device ID itself lives in the state file, and the serial is a constant.
//! The tests at the bottom guard these rules. Keep them passing.

use std::{fs, path::Path};

/// Identity state: the keychain identifier (device ID) and the provisioning blob.
pub const STATE_FILE: &str = "state-v2.plist";
/// Client strings the identity was set up with.
const PIN_FILE: &str = "identity-pin.json";
/// Present once Apple has accepted a sign-in with this identity.
const ACCEPTED_FILE: &str = "identity-accepted";
/// Serial number sent with every request.
pub const SERIAL: &str = "0";

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ClientStrings {
    pub client_info: String,
    pub user_agent: String,
}

/// Returns the strings to use for this launch.
///
/// With `lock` set, strings already pinned win over `wanted`. Without it, a change in
/// `wanted` starts a new identity, because the old one cannot be reused.
pub fn pin(dir: &Path, wanted: ClientStrings, lock: bool) -> ClientStrings {
    let path = dir.join(PIN_FILE);
    let pinned: Option<ClientStrings> = fs::read(&path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok());

    match pinned {
        Some(old) if lock => return old,
        Some(old) if old.client_info != wanted.client_info => reset(dir),
        _ => {}
    }

    if let Ok(json) = serde_json::to_vec_pretty(&wanted) {
        let _ = fs::write(&path, json);
    }
    wanted
}

pub fn mark_accepted(dir: &Path) {
    let _ = fs::write(dir.join(ACCEPTED_FILE), b"");
}

pub fn is_accepted(dir: &Path) -> bool {
    dir.join(ACCEPTED_FILE).exists()
}

/// Drops an identity Apple refused. One that has signed in before is kept.
pub fn discard_refused(dir: &Path) -> bool {
    if is_accepted(dir) {
        return false;
    }
    let _ = fs::remove_file(dir.join(STATE_FILE));
    true
}

/// Full reset, only when the user asks for it or turns the lock off.
pub fn reset(dir: &Path) {
    for file in [STATE_FILE, PIN_FILE, ACCEPTED_FILE] {
        let _ = fs::remove_file(dir.join(file));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(name: &str) -> ClientStrings {
        ClientStrings {
            client_info: format!("<{name}>"),
            user_agent: name.to_string(),
        }
    }

    fn temp(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("pr-identity-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(STATE_FILE), b"identity").unwrap();
        dir
    }

    #[test]
    fn locked_identity_ignores_new_client_strings() {
        let dir = temp("locked");
        assert_eq!(pin(&dir, strings("first"), true), strings("first"));
        assert_eq!(pin(&dir, strings("second"), true), strings("first"));
        assert!(dir.join(STATE_FILE).exists());
    }

    #[test]
    fn unlocked_change_starts_a_new_identity() {
        let dir = temp("unlocked");
        pin(&dir, strings("first"), false);
        assert_eq!(pin(&dir, strings("second"), false), strings("second"));
        assert!(!dir.join(STATE_FILE).exists());
    }

    #[test]
    fn accepted_identity_is_never_discarded() {
        let dir = temp("accepted");
        mark_accepted(&dir);
        assert!(!discard_refused(&dir));
        assert!(dir.join(STATE_FILE).exists());
    }

    #[test]
    fn unproven_identity_can_be_replaced() {
        let dir = temp("unproven");
        assert!(discard_refused(&dir));
        assert!(!dir.join(STATE_FILE).exists());
    }

    #[test]
    fn serial_never_changes() {
        assert_eq!(SERIAL, "0");
    }
}
