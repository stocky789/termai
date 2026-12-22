//! The Linux keychain, through the Secret Service D-Bus API that GNOME Keyring,
//! KWallet and KeePassXC all serve: when saving a secret fails, what is wrong (in
//! words the person can act on), and creating the default keyring when there is none.
//!
//! A desktop normally creates the default ("login") keyring at a graphical password
//! login. Auto-login, remote desktops (xrdp, VNC) and desktops added to a server
//! install often skip that: the service runs, but there is nowhere to save.

use dbus_secret_service::{EncryptionType, Error, SecretService};
use std::time::Duration;

/// Why the keychain can't store a secret.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Problem {
    /// No Secret Service answers on the session bus.
    NoService,
    /// The service runs but has no default keyring.
    NoKeyring,
    /// The default keyring is locked (its unlock prompt was closed).
    Locked,
}

impl Problem {
    pub fn message(self) -> &'static str {
        match self {
            Problem::NoService => "Can't save: no keychain service is running. Install GNOME Keyring (or turn on Secret Service in KWallet or KeePassXC), then sign out and back in.",
            Problem::NoKeyring => "Can't save: your keychain has no default keyring yet. Create one, then save again.",
            Problem::Locked => "Can't save: your keyring is locked. Save again and unlock it when asked.",
        }
    }
}

/// Whether `err` (a credential-store error) is fixed by [`create_keyring`].
pub fn can_create(err: &str) -> bool {
    err == Problem::NoKeyring.message()
}

/// What is wrong with the keychain, if anything (no prompts).
pub fn problem() -> Option<Problem> {
    let Ok(ss) = SecretService::connect_with_connection_timeout(EncryptionType::Dh, Duration::from_secs(3)) else {
        return Some(Problem::NoService);
    };
    // The "default" alias can name a keyring that doesn't exist (GNOME Keyring
    // answers /collection/login before one was made): asking it anything fails.
    match ss.get_default_collection().and_then(|c| c.is_locked()) {
        Ok(true) => Some(Problem::Locked),
        Ok(false) => None,
        Err(_) => Some(Problem::NoKeyring),
    }
}

/// Creates the default keyring. The keychain service asks the person for its password
/// in its own window, so this blocks until they answer (run it off the UI thread).
pub fn create_keyring() -> Result<(), String> {
    let ss = SecretService::connect_with_max_prompt_timeout(EncryptionType::Dh, 300).map_err(|_| Problem::NoService.message().to_string())?;
    match ss.create_collection("Login", "default") {
        Ok(_) => Ok(()),
        Err(Error::Prompt) => Err("The keyring wasn't created: its password prompt was closed.".into()),
        Err(e) => Err(format!("Couldn't create the keyring: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn can_create_matches_missing_keyring_only() {
        assert!(can_create(Problem::NoKeyring.message()));
        assert!(!can_create(Problem::NoService.message()));
        assert!(!can_create(Problem::Locked.message()));
        // `problem()` and `create_keyring()` connect with `EncryptionType::Dh`, which is
        // verified at compile time via the direct `dbus-secret-service` `crypto-rust` feature.
    }
}
