//! Secure storage of refresh tokens in the operating system's credential store
//! (Windows Credential Manager, macOS Keychain, Secret Service on Linux).
//!
//! Passwords are never stored. If no credential store is available the user
//! simply has to sign in again next time.

use tracing::warn;

const SERVICE: &str = "io.github.rmhstudios.stearmh";

fn entry(user: &str) -> Option<keyring::Entry> {
    match keyring::Entry::new(SERVICE, user) {
        Ok(e) => Some(e),
        Err(e) => {
            warn!(error = %e, "credential store unavailable");
            None
        }
    }
}

pub fn save_refresh_token(account: &str, token: &str) -> bool {
    entry(&format!("refresh:{account}")).is_some_and(|e| {
        e.set_password(token)
            .map_err(|e| warn!(error = %e, "could not save token"))
            .is_ok()
    })
}

pub fn load_refresh_token(account: &str) -> Option<String> {
    entry(&format!("refresh:{account}"))?
        .get_password()
        .ok()
        .filter(|t| !t.is_empty())
}

pub fn delete_refresh_token(account: &str) {
    if let Some(e) = entry(&format!("refresh:{account}")) {
        let _ = e.delete_credential();
    }
}

pub fn save_guard_data(account: &str, data: &str) {
    if let Some(e) = entry(&format!("guard:{account}")) {
        let _ = e.set_password(data);
    }
}

pub fn load_guard_data(account: &str) -> Option<String> {
    entry(&format!("guard:{account}"))?
        .get_password()
        .ok()
        .filter(|t| !t.is_empty())
}
