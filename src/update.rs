use std::fs;
use std::io::Write;
use std::process::Command;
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


/// Downloads the official portable package and schedules replacement after this
/// process exits. The updater refuses to proceed when the application directory
/// is not writable; it never attempts elevation or hidden system-wide changes.
pub fn download_and_install(
    url: String,
    ctx: egui::Context,
    sender: mpsc::Sender<Result<(), String>>,
) {
    let repaint = ctx.clone();
    ehttp::fetch(ehttp::Request::get(&url), move |response| {
        let result = (|| -> Result<(), String> {
            let response = response.map_err(|error| format!("Ошибка загрузки: {error}"))?;
            if response.status != 200 {
                return Err(format!("Сервер загрузки вернул HTTP {}.", response.status));
            }
            if response.bytes.is_empty() || response.bytes.len() > 100 * 1024 * 1024 {
                return Err("Размер загруженного архива недопустим.".to_string());
            }

            let executable = std::env::current_exe().map_err(|error| format!("Не удалось определить путь GTS: {error}"))?;
            let directory = executable.parent().ok_or_else(|| "Не удалось определить папку GTS.".to_string())?;
            let marker = directory.join(format!(".gts-write-test-{}", std::process::id()));
            {
                let mut file = fs::File::create(&marker)
                    .map_err(|error| format!("Папка приложения недоступна для записи: {error}"))?;
                file.write_all(b"GTS update permission test").map_err(|error| error.to_string())?;
            }
            let _ = fs::remove_file(&marker);

            let archive = std::env::temp_dir().join(format!("gts-update-{}.zip", std::process::id()));
            fs::write(&archive, &response.bytes).map_err(|error| format!("Не удалось сохранить архив обновления: {error}"))?;
            let pid = std::process::id().to_string();

            #[cfg(target_os = "windows")]
            {
                let script = std::env::temp_dir().join(format!("gts-update-{}.ps1", std::process::id()));
                let contents = r#"param([string]$Archive, [string]$Executable, [int]$ProcessId)
while (Get-Process -Id $ProcessId -ErrorAction SilentlyContinue) { Start-Sleep -Milliseconds 350 }
$stage = Join-Path $env:TEMP ("gts-stage-" + $ProcessId)
try {
    Expand-Archive -LiteralPath $Archive -DestinationPath $stage -Force
    $replacement = Join-Path $stage "get-trotting-stop.exe"
    if (!(Test-Path -LiteralPath $replacement)) { exit 2 }
    $backup = "$Executable.gts-backup"
    Copy-Item -LiteralPath $Executable -Destination $backup -Force
    try { Copy-Item -LiteralPath $replacement -Destination $Executable -Force }
    catch { Copy-Item -LiteralPath $backup -Destination $Executable -Force; exit 3 }
    Remove-Item -LiteralPath $backup -Force -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath $Archive -Force -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath $stage -Recurse -Force -ErrorAction SilentlyContinue
    Start-Process -FilePath $Executable
} catch { exit 4 }
finally { Remove-Item -LiteralPath $PSCommandPath -Force -ErrorAction SilentlyContinue }
"#;
                fs::write(&script, contents).map_err(|error| format!("Не удалось подготовить установщик: {error}"))?;
                Command::new("powershell.exe")
                    .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-WindowStyle", "Hidden", "-File"])
                    .arg(&script).arg(&archive).arg(&executable).arg(&pid)
                    .spawn().map_err(|error| format!("Не удалось запустить установщик: {error}"))?;
            }

            #[cfg(target_os = "linux")]
            {
                if Command::new("unzip").arg("-v").stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null()).status().is_err() {
                    let _ = fs::remove_file(&archive);
                    return Err("Для установки обновления в Linux требуется утилита unzip.".to_string());
                }
                let script = std::env::temp_dir().join(format!("gts-update-{}.sh", std::process::id()));
                let contents = r#"#!/bin/sh
PID="$1"
ARCHIVE="$2"
EXECUTABLE="$3"
while kill -0 "$PID" 2>/dev/null; do sleep 0.35; done
STAGE="$(mktemp -d)" || exit 2
unzip -oq "$ARCHIVE" -d "$STAGE" || exit 3
REPLACEMENT="$STAGE/get-trotting-stop"
[ -f "$REPLACEMENT" ] || exit 4
BACKUP="$EXECUTABLE.gts-backup"
cp -p "$EXECUTABLE" "$BACKUP" || exit 5
cp "$REPLACEMENT" "$EXECUTABLE" || { cp -p "$BACKUP" "$EXECUTABLE"; exit 6; }
chmod +x "$EXECUTABLE"
rm -f "$BACKUP" "$ARCHIVE"
rm -rf "$STAGE"
nohup "$EXECUTABLE" >/dev/null 2>&1 &
rm -f "$0"
"#;
                fs::write(&script, contents).map_err(|error| format!("Не удалось подготовить установщик: {error}"))?;
                Command::new("sh").arg(&script).arg(&pid).arg(&archive).arg(&executable)
                    .spawn().map_err(|error| format!("Не удалось запустить установщик: {error}"))?;
            }

            Ok(())
        })();

        let should_close = result.is_ok();
        let _ = sender.send(result);
        repaint.request_repaint();
        if should_close {
            repaint.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    });
}
