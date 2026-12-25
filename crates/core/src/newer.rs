//! Looks for a newer version on GitHub and downloads it. The app does it only when the user clicks the button.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

const PUBLISHED: &str = "https://github.com/Ircys/Kadrigo/releases/download/current";
/// The main branch always has the version of the latest build that is ready to use.
const MAIN: &str = "https://raw.githubusercontent.com/Ircys/Kadrigo/main/package.json";
pub const INSTALLER: &str = "Kadrigo-setup.exe";

/// The file that is published next to the installer.
#[derive(Deserialize)]
struct Published {
    version: String,
    /// Checksum of the installer.
    sha256: String,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct Newer {
    pub version: String,
    /// The app can install it on its own.
    pub ready: bool,
}

/// Tests put the files on their own computer. Any other address is ignored.
fn published() -> String {
    std::env::var("KADRIGO_UPDATES").ok().filter(|address| address.starts_with("http://127.0.0.1:")).unwrap_or(PUBLISHED.into())
}

/// Returns the newer version, or `None` when this one is the latest.
pub async fn newer(current: &str) -> Result<Option<Newer>, String> {
    find(&published(), MAIN, current).await.ok_or_else(|| "Could not check for updates. Check your internet connection and try again.".into())
}

async fn find(published: &str, main: &str, current: &str) -> Option<Option<Newer>> {
    #[derive(Deserialize)]
    struct Package {
        version: String,
    }
    let (version, ready) = match read::<Published>(&format!("{published}/update.json")).await {
        Some(found) => (found.version, true),
        None => (read::<Package>(main).await?.version, false),
    };
    Some((numbers(&version)? > numbers(current)?).then_some(Newer { version, ready }))
}

async fn read<T: serde::de::DeserializeOwned>(address: &str) -> Option<T> {
    client().ok()?.get(address).timeout(Duration::from_secs(20)).send().await.ok()?.error_for_status().ok()?.json().await.ok()
}

fn client() -> reqwest::Result<reqwest::Client> {
    reqwest::Client::builder().connect_timeout(Duration::from_secs(20)).read_timeout(Duration::from_secs(60)).build()
}

fn numbers(version: &str) -> Option<Vec<u32>> {
    version.split('.').map(|part| part.parse().ok()).collect()
}

/// Downloads the installer of the published version into `folder` and checks that it is complete.
pub async fn download(folder: &Path, progress: impl Fn(f64)) -> Result<PathBuf, String> {
    download_from(&published(), folder, progress).await
}

async fn download_from(published: &str, folder: &Path, progress: impl Fn(f64)) -> Result<PathBuf, String> {
    const FAILED: &str = "Could not download the update. Check your internet connection and try again.";
    let failed = |_: reqwest::Error| FAILED.to_string();
    let written = |e: std::io::Error| format!("Could not save the update: {e}");
    let expected = read::<Published>(&format!("{published}/update.json")).await.ok_or(FAILED)?.sha256;
    let mut answer = client().map_err(failed)?.get(format!("{published}/{INSTALLER}")).send().await.map_err(failed)?.error_for_status().map_err(failed)?;
    let total = answer.content_length().unwrap_or(0);
    fs::create_dir_all(folder).map_err(written)?;
    let path = folder.join(INSTALLER);
    let mut file = File::create(&path).map_err(written)?;
    let (mut hash, mut done, mut shown) = (Sha256::new(), 0, 0);
    while let Some(part) = answer.chunk().await.map_err(failed)? {
        file.write_all(&part).map_err(written)?;
        hash.update(&part);
        done += part.len() as u64;
        let percent = (done * 100).checked_div(total).unwrap_or(0);
        if percent > shown {
            shown = percent;
            progress(percent as f64 / 100.0);
        }
    }
    drop(file);
    let found: String = hash.finalize().iter().map(|byte| format!("{byte:02x}")).collect();
    if !found.eq_ignore_ascii_case(&expected) {
        let _ = fs::remove_file(&path);
        return Err("The downloaded update is damaged, so it was not installed. Try again.".into());
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    /// A small website with these files.
    fn site(files: &'static [(&'static str, &'static str)]) -> String {
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", server.local_addr().unwrap());
        std::thread::spawn(move || {
            for stream in server.incoming() {
                let mut stream = stream.unwrap();
                let mut request = [0; 2048];
                let size = stream.read(&mut request).unwrap_or(0);
                let request = String::from_utf8_lossy(&request[..size]).into_owned();
                let path = request.split(' ').nth(1).unwrap_or("");
                let found = files.iter().find(|(name, _)| *name == path);
                let (status, body) = found.map_or(("404 Not Found", ""), |(_, body)| ("200 OK", *body));
                let _ = write!(stream, "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            }
        });
        address
    }

    #[tokio::test]
    async fn only_a_higher_version_is_newer() {
        let main = site(&[("/package.json", r#"{"version": "0.20.0"}"#), ("/update.json", r#"{"version": "0.21.0", "sha256": ""}"#), ("/bad", "<html>")]);
        let package = format!("{main}/package.json");
        let nothing = "http://127.0.0.1:9";
        let newer = |version: &str, ready| Some(Some(Newer { version: version.into(), ready }));
        assert_eq!(find(nothing, &package, "0.9.5").await, newer("0.20.0", false));
        assert_eq!(find(nothing, &package, "0.20.0").await, Some(None));
        assert_eq!(find(nothing, &package, "0.20.1").await, Some(None));
        assert_eq!(find(&main, &package, "0.20.0").await, newer("0.21.0", true));
        assert_eq!(find(nothing, &format!("{main}/bad"), "0.20.0").await, None);
        assert_eq!(find(nothing, nothing, "0.20.0").await, None);
    }

    #[tokio::test]
    async fn a_damaged_download_is_refused() {
        let folder = tempfile::tempdir().unwrap();
        let good = site(&[
            ("/update.json", r#"{"version": "1.0.0", "sha256": "BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD"}"#),
            ("/Kadrigo-setup.exe", "abc"),
        ]);
        let path = download_from(&good, folder.path(), |part| assert_eq!(part, 1.0)).await.unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"abc");
        let bad = site(&[("/update.json", r#"{"version": "1.0.0", "sha256": "00"}"#), ("/Kadrigo-setup.exe", "abc")]);
        assert!(download_from(&bad, folder.path(), |_| ()).await.unwrap_err().contains("damaged"));
        assert!(!path.exists());
    }
}
