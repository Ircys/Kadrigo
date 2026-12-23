//! The API key lives in Windows Credential Manager, never in a plain file.

use keyring::{Entry, Error};

fn entry() -> Result<Entry, String> {
    Entry::new("Kadrigo", "claude-api-key").map_err(|e| format!("System password store: {e}"))
}

pub fn load() -> Option<String> {
    entry().ok()?.get_password().ok()
}

pub fn store(key: &str) -> Result<(), String> {
    entry()?.set_password(key).map_err(|e| format!("Could not save the key: {e}"))
}

pub fn delete() -> Result<(), String> {
    match entry()?.delete_credential() {
        Ok(()) | Err(Error::NoEntry) => Ok(()),
        Err(e) => Err(format!("Could not remove the key: {e}")),
    }
}

#[cfg(all(test, windows))]
mod tests {
    /// Overwrites the stored key, so it runs only on the test server.
    #[test]
    #[ignore]
    fn key_survives_in_credential_manager() {
        super::store("sk-ant-test").unwrap();
        assert_eq!(super::load().as_deref(), Some("sk-ant-test"));
        let removed = std::process::Command::new("cmdkey").arg("/delete:claude-api-key.Kadrigo").status();
        assert!(removed.unwrap().success(), "the uninstaller would leave the key behind");
        assert_eq!(super::load(), None);
        super::delete().unwrap();
    }
}
