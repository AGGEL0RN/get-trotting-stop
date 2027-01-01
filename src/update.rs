use std::sync::mpsc::{self, Receiver, TryRecvError};

use eframe::egui;
use serde::Deserialize;

const LATEST_RELEASE_URL: &str =
    "https://api.github.com/repos/AGGEL0RN/get-trotting-stop/releases/latest";

#[derive(Debug, Clone)]
pub struct UpdateInfo {
    pub version: String,
    pub notes: String,
    pub release_url: String,
    pub windows_download: Option<String>,
    pub linux_download: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GitHubRelease {
    tag_name: String,
    #[serde(default)]
    body: String,
    html_url: String,
    #[serde(default)]
    assets: Vec<ReleaseAsset>,
}

#[derive(Debug, Deserialize)]
struct ReleaseAsset {
    name: String,
    browser_download_url: String,
}

pub struct UpdateChecker {
    started: bool,
    receiver: Receiver<Result<Option<UpdateInfo>, String>>,
    sender: mpsc::Sender<Result<Option<UpdateInfo>, String>>,
    info: Option<UpdateInfo>,
    error: Option<String>,
}

impl UpdateChecker {
    pub fn new() -> Self {
        let (sender, receiver) = mpsc::channel();
        Self { started: false, receiver, sender, info: None, error: None }
    }

    pub fn start(&mut self, ctx: &egui::Context) {
        if self.started { return; }
        self.started = true;

        let sender = self.sender.clone();
        let repaint = ctx.clone();
        let mut request = ehttp::Request::get(LATEST_RELEASE_URL);
        request.headers.headers.push(("User-Agent".to_string(), "Get-Trotting-Stop".to_string()));
        request.headers.headers.push(("Accept".to_string(), "application/vnd.github+json".to_string()));

        ehttp::fetch(request, move |result| {
            let parsed = match result {
                Ok(response) if response.status == 200 => {
                    match response.text().and_then(|text| serde_json::from_str::<GitHubRelease>(text).ok()) {
                        Some(release) => {
                            let latest = normalize_version(&release.tag_name);
                            let current = normalize_version(env!("CARGO_PKG_VERSION"));
                            if is_newer(&latest, &current) {
                                let windows_download = release.assets.iter()
                                    .find(|asset| asset.name.contains("windows") && asset.name.ends_with(".zip"))
                                    .map(|asset| asset.browser_download_url.clone());
                                let linux_download = release.assets.iter()
                                    .find(|asset| asset.name.contains("linux") && asset.name.ends_with(".zip"))
                                    .map(|asset| asset.browser_download_url.clone());
                                Ok(Some(UpdateInfo {
                                    version: release.tag_name,
                                    notes: if release.body.trim().is_empty() {
                                        "Для этой версии пока нет описания изменений.".to_string()
                                    } else { release.body },
                                    release_url: release.html_url,
                                    windows_download,
                                    linux_download,
                                }))
                            } else { Ok(None) }
                        }
                        None => Err("Не удалось прочитать информацию о релизе.".to_string()),
                    }
                }
                Ok(response) => Err(format!("GitHub вернул HTTP {}.", response.status)),
                Err(error) => Err(format!("Не удалось проверить обновления: {error}")),
            };
            let _ = sender.send(parsed);
            repaint.request_repaint();
        });
    }

    /// Starts a fresh manual check, allowing users to retry after an earlier result or error.
    pub fn check_now(&mut self, ctx: &egui::Context) {
        self.started = false;
        self.info = None;
        self.error = None;
        self.start(ctx);
    }

    pub fn poll(&mut self) {
        loop {
            match self.receiver.try_recv() {
                Ok(Ok(info)) => { self.info = info; self.error = None; }
                Ok(Err(error)) => self.error = Some(error),
                Err(TryRecvError::Empty) | Err(TryRecvError::Disconnected) => break,
            }
        }
    }

    pub fn info(&self) -> Option<UpdateInfo> { self.info.clone() }
    pub fn error(&self) -> Option<&str> { self.error.as_deref() }
}

impl Default for UpdateChecker {
    fn default() -> Self { Self::new() }
}

fn normalize_version(version: &str) -> Vec<u64> {
    version.trim()
        .trim_start_matches(|character| character == 'v' || character == 'V')
        .split('.')
        .map(|part| {
            let digits: String = part.chars().take_while(|character| character.is_ascii_digit()).collect();
            digits.parse::<u64>().unwrap_or(0)
        })
        .collect()
}

fn is_newer(latest: &[u64], current: &[u64]) -> bool {
    let count = latest.len().max(current.len());
    for index in 0..count {
        let remote = latest.get(index).copied().unwrap_or(0);
        let local = current.get(index).copied().unwrap_or(0);
        if remote != local { return remote > local; }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_newer_release() {
        assert!(is_newer(&normalize_version("v0.3.0"), &normalize_version("0.2.0")));
    }

    #[test]
    fn does_not_offer_same_or_older_release() {
        assert!(!is_newer(&normalize_version("v0.2.0"), &normalize_version("0.2.0")));
        assert!(!is_newer(&normalize_version("v0.1.9"), &normalize_version("0.2.0")));
    }
}
