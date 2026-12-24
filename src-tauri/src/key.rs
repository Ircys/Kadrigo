//! API keys live in Windows Credential Manager, never in a plain file.

use kadrigo_core::ask::Maker;
use keyring::{Entry, Error};

/// The uninstaller removes the same names.
fn name(maker: Maker) -> &'static str {
    match maker {
        Maker::Claude => "claude-api-key",
        Maker::Gemini => "gemini-api-key",
        Maker::OpenAi => "openai-api-key",
        Maker::Local => "local",
    }
}

fn entry(maker: Maker) -> Result<Entry, String> {
    Entry::new("Kadrigo", name(maker)).map_err(|e| format!("System password store: {e}"))
}

pub fn load(maker: Maker) -> Option<String> {
    entry(maker).ok()?.get_password().ok()
}

pub fn store(maker: Maker, key: &str) -> Result<(), String> {
    entry(maker)?.set_password(key).map_err(|e| format!("Could not save the key: {e}"))
}

pub fn delete(maker: Maker) -> Result<(), String> {
    match entry(maker)?.delete_credential() {
        Ok(()) | Err(Error::NoEntry) => Ok(()),
        Err(e) => Err(format!("Could not remove the key: {e}")),
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    /// Overwrites the stored keys, so it runs only on the test server.
    #[test]
    #[ignore]
    fn keys_survive_in_credential_manager() {
        let makers = [Maker::Claude, Maker::Gemini, Maker::OpenAi];
        for maker in makers {
            store(maker, name(maker)).unwrap();
        }
        for maker in makers {
            assert_eq!(load(maker).as_deref(), Some(name(maker)));
            let removed = std::process::Command::new("cmdkey").arg(format!("/delete:{}.Kadrigo", name(maker))).status();
            assert!(removed.unwrap().success(), "the uninstaller would leave the key behind");
            assert_eq!(load(maker), None);
            delete(maker).unwrap();
        }
    }
}
