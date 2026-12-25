//! Looks for a newer version on GitHub. The app does it only when the user clicks the button.

use serde_json::Value;
use std::time::Duration;

/// The main branch always has the version of the latest build that is ready to use.
const LATEST: &str = "https://raw.githubusercontent.com/Ircys/Kadrigo/main/package.json";

/// Returns the newer version, or `None` when this one is the latest.
pub async fn newer(current: &str) -> Result<Option<String>, String> {
    find(LATEST, current).await.ok_or_else(|| "Could not check for updates. Check your internet connection and try again.".into())
}

async fn find(address: &str, current: &str) -> Option<Option<String>> {
    let client = reqwest::Client::builder().timeout(Duration::from_secs(20)).build().ok()?;
    let answer: Value = client.get(address).send().await.ok()?.error_for_status().ok()?.json().await.ok()?;
    let latest = answer["version"].as_str()?;
    Some((numbers(latest)? > numbers(current)?).then(|| latest.to_string()))
}

fn numbers(version: &str) -> Option<Vec<u32>> {
    version.split('.').map(|part| part.parse().ok()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    fn answer(body: &'static str) -> String {
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", server.local_addr().unwrap());
        std::thread::spawn(move || {
            let (mut stream, _) = server.accept().unwrap();
            let _ = stream.read(&mut [0; 2048]);
            let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        });
        address
    }

    #[tokio::test]
    async fn only_a_higher_version_is_newer() {
        let latest = r#"{"version": "0.20.0"}"#;
        assert_eq!(find(&answer(latest), "0.9.5").await, Some(Some("0.20.0".into())));
        assert_eq!(find(&answer(latest), "0.20.0").await, Some(None));
        assert_eq!(find(&answer(latest), "0.20.1").await, Some(None));
        assert_eq!(find(&answer("<html>"), "0.20.0").await, None);
        assert_eq!(find("http://127.0.0.1:9", "0.20.0").await, None);
    }
}
