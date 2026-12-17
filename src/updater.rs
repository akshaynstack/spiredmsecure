use egui::ViewportCommand;
use serde_json::Value;
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

/// GitHub repository that hosts releases. The app checks the "latest" release
/// here on startup, manually, and every 15 minutes; when a newer version is
/// published the UI shows an update icon and popup, and can download the new
/// `spiredmsecure.exe`, replace itself and restart.
pub const REPO: &str = "akshaynstack/spiredmsecure";
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
const ASSET_NAME: &str = "spiredmsecure.exe";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Clone, Default)]
pub struct UpdateState {
    /// A version newer than `CURRENT_VERSION` was found on GitHub.
    pub latest: Option<String>,
    pub url: Option<String>,
    pub size: u64,
    pub notes: String,
    pub checking: bool,
    pub error: Option<String>,
    /// Download progress 0.0..=1.0 while downloading/installing.
    pub progress: Option<f32>,
    pub installing: bool,
    /// Incremented whenever a check completes, so the UI can react to manual checks.
    pub check_seq: u64,
    pub checked_once: bool,
    pub last_checked: String,
}

impl UpdateState {
    pub fn has_update(&self) -> bool {
        self.latest.is_some()
    }
}

pub struct CheckHandle {
    tx: Sender<()>,
}

impl CheckHandle {
    pub fn check_now(&self) {
        let _ = self.tx.send(());
    }
}

/// Spawns the background release checker. Runs one check immediately, then
/// polls every 15 minutes or whenever woken with `CheckHandle::check_now`.
pub fn spawn(ctx: egui::Context, state: Arc<Mutex<UpdateState>>) -> CheckHandle {
    let (tx, rx) = mpsc::channel::<()>();
    thread::spawn(move || loop {
        run_check(&ctx, &state);
        match rx.recv_timeout(Duration::from_secs(900)) {
            Ok(()) | Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => break,
        }
    });
    CheckHandle { tx }
}

fn api_url() -> String {
    // Optional override useful for testing a local/staging release feed.
    std::env::var("SPIREDMSECURE_UPDATE_URL")
        .unwrap_or_else(|_| format!("https://api.github.com/repos/{REPO}/releases/latest"))
}

fn creation_flags(cmd: &mut Command) {
    cmd.creation_flags(CREATE_NO_WINDOW);
}

/// Fetch the latest release JSON using the curl.exe bundled with Windows
/// (falls back to PowerShell if curl is unavailable).
fn fetch_release_json(url: &str) -> Result<Option<Value>, String> {
    let mut curl = Command::new("curl.exe");
    curl.args([
        "-sS",
        "-L",
        "--max-time",
        "25",
        "-H",
        "User-Agent: SpiredmSecure",
        "-H",
        "Accept: application/vnd.github+json",
        url,
    ])
    .stdin(Stdio::null())
    .stdout(Stdio::piped())
    .stderr(Stdio::piped());
    creation_flags(&mut curl);
    let output = match curl.output() {
        Ok(out) => out,
        Err(_) => {
            // Fallback for systems without curl.exe.
            let mut ps = Command::new("powershell.exe");
            ps.args([
                "-NoProfile",
                "-ExecutionPolicy",
                "Bypass",
                "-Command",
                &format!(
                    "[Console]::OutputEncoding=[Text.Encoding]::UTF8; (Invoke-WebRequest -UseBasicParsing -Uri '{}' -Headers @{{'User-Agent'='SpiredmSecure';'Accept'='application/vnd.github+json'}}).Content",
                    url.replace('\'', "''")
                ),
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
            creation_flags(&mut ps);
            ps.output()
                .map_err(|e| format!("Could not start curl or PowerShell: {e}"))?
        }
    };

    let stdout = output.stdout;
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let code = output.status.code().unwrap_or(-1);

    if !output.status.success() {
        // 404 / "Not Found" simply means no release has been published yet.
        let body = String::from_utf8_lossy(&stdout);
        if code == 22 && (body.contains("Not Found") || body.contains("404")) {
            return Ok(None);
        }
        // curl --fail exits 22 on HTTP errors and suppresses the body, so probe
        // the response code separately when we don't have a body to inspect.
        if code == 22 && stderr.is_empty() {
            return Ok(None);
        }
        return Err(if stderr.is_empty() {
            format!("GitHub returned HTTP error {code}")
        } else {
            stderr
        });
    }

    let text = String::from_utf8_lossy(&stdout);
    match serde_json::from_str::<Value>(&text) {
        Ok(v) => Ok(Some(v)),
        Err(e) => Err(format!("Invalid release response: {e}")),
    }
}

/// Turns GitHub's markdown release notes into compact plain text for the popup.
fn clean_notes(raw: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    for line in raw.lines() {
        let cleaned = line
            .trim()
            .trim_start_matches('#')
            .trim()
            .trim_start_matches(['-', '*', ' '])
            .replace("**", "")
            .replace('`', "");
        if !cleaned.is_empty() {
            out.push(cleaned);
        }
    }
    let joined = out.join("\n");
    joined.chars().take(420).collect::<String>().trim().to_string()
}

fn parse_version(v: &str) -> Vec<u64> {
    v.trim()
        .trim_start_matches(['v', 'V'])
        .split(['.', '-', '+'])
        .map_while(|part| part.parse::<u64>().ok())
        .collect()
}

pub fn is_newer(candidate: &str, current: &str) -> bool {
    let a = parse_version(candidate);
    let b = parse_version(current);
    if a.is_empty() {
        return false;
    }
    let len = a.len().max(b.len());
    for i in 0..len {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        if x != y {
            return x > y;
        }
    }
    false
}

fn run_check(ctx: &egui::Context, shared: &Arc<Mutex<UpdateState>>) {
    {
        let mut st = match shared.lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        if st.progress.is_some() || st.installing {
            return;
        }
        st.checking = true;
        st.error = None;
    }
    ctx.request_repaint();

    let result = fetch_release_json(&api_url());
    let mut set_error: Option<String> = None;

    {
        let mut st = match shared.lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        st.checking = false;
        st.checked_once = true;
        st.check_seq = st.check_seq.wrapping_add(1);
        st.last_checked = chrono::Local::now().format("%H:%M:%S").to_string();

        match result {
            Ok(Some(json)) => {
                // GitHub "message: Not Found" can still arrive with HTTP 200 via
                // some fallbacks; treat a missing tag_name as no release yet.
                let tag = json
                    .get("tag_name")
                    .and_then(|t| t.as_str())
                    .unwrap_or("")
                    .trim()
                    .trim_start_matches(['v', 'V'])
                    .to_string();
                if !tag.is_empty() && is_newer(&tag, CURRENT_VERSION) {
                    let assets = json
                        .get("assets")
                        .and_then(|a| a.as_array())
                        .cloned()
                        .unwrap_or_default();
                    let mut chosen: Option<(&Value, bool)> = None;
                    for asset in &assets {
                        let name = asset.get("name").and_then(|n| n.as_str()).unwrap_or("");
                        if name.eq_ignore_ascii_case(ASSET_NAME) {
                            chosen = Some((asset, true));
                            break;
                        }
                        let is_exe = name.to_ascii_lowercase().ends_with(".exe");
                        if is_exe && chosen.is_none() {
                            chosen = Some((asset, false));
                        }
                    }
                    if let Some((asset, _)) = chosen {
                        let url = asset
                            .get("browser_download_url")
                            .and_then(|u| u.as_str())
                            .unwrap_or("")
                            .to_string();
                        let size = asset.get("size").and_then(|s| s.as_u64()).unwrap_or(0);
                        if !url.is_empty() {
                            st.latest = Some(tag.clone());
                            st.url = Some(url);
                            st.size = size;
                            st.notes = clean_notes(
                                json.get("body").and_then(|b| b.as_str()).unwrap_or(""),
                            );
                            st.error = None;
                        } else {
                            set_error = Some("Release has no downloadable exe asset".into());
                        }
                    } else {
                        set_error = Some(format!(
                            "Release v{tag} has no {ASSET_NAME} asset attached"
                        ));
                    }
                } else {
                    // Already on the latest published version (or no release yet).
                    st.latest = None;
                    st.url = None;
                    st.notes.clear();
                    st.size = 0;
                }
            }
            Ok(None) => {
                st.latest = None;
                st.url = None;
                st.notes.clear();
                st.size = 0;
            }
            Err(e) => {
                set_error = Some(e);
            }
        }
        if let Some(err) = set_error {
            st.error = Some(err);
        }
    }

    ctx.request_repaint();
}

/// Downloads the latest release exe, swaps it in after the current process
/// exits and restarts the app. Progress/errors are published into `shared`.
pub fn start_update(ctx: egui::Context, shared: Arc<Mutex<UpdateState>>) {
    let url = {
        let mut st = match shared.lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        if st.progress.is_some() || st.installing {
            return;
        }
        match st.url.clone() {
            Some(u) => {
                st.progress = Some(0.0);
                st.error = None;
                u
            }
            None => return,
        }
    };
    let expected_size = shared.lock().map(|s| s.size).unwrap_or(0);
    ctx.request_repaint();

    thread::spawn(move || {
        let result = download_and_launch(&ctx, &shared, &url, expected_size);
        if let Err(err) = result {
            if let Ok(mut st) = shared.lock() {
                st.progress = None;
                st.installing = false;
                st.error = Some(err);
            }
            ctx.request_repaint();
        }
    });
}

fn set_progress(shared: &Arc<Mutex<UpdateState>>, p: f32) {
    if let Ok(mut st) = shared.lock() {
        st.progress = Some(p.clamp(0.0, 1.0));
    }
}

fn download_and_launch(
    ctx: &egui::Context,
    shared: &Arc<Mutex<UpdateState>>,
    url: &str,
    expected_size: u64,
) -> Result<(), String> {
    let dir = std::env::temp_dir().join("spiredmsecure_update");
    fs::create_dir_all(&dir).map_err(|e| format!("Cannot create update folder: {e}"))?;
    let new_exe = dir.join("spiredmsecure_new.exe");
    let _ = fs::remove_file(&new_exe);

    let mut cmd = Command::new("curl.exe");
    cmd.args([
        "-L",
        "--fail",
        "--silent",
        "--show-error",
        "--max-time",
        "300",
        "-o",
    ])
    .arg(&new_exe)
    .arg(url)
    .stdin(Stdio::null())
    .stdout(Stdio::null())
    .stderr(Stdio::piped());
    creation_flags(&mut cmd);
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Could not start download: {e}"))?;

    set_progress(shared, 0.02);
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                let len = fs::metadata(&new_exe).map(|m| m.len()).unwrap_or(0);
                let p = if expected_size > 0 {
                    (len as f32 / expected_size as f32).clamp(0.02, 0.96)
                } else {
                    0.35
                };
                set_progress(shared, p);
                ctx.request_repaint();
                thread::sleep(Duration::from_millis(150));
            }
            Err(e) => {
                let _ = child.kill();
                return Err(format!("Download failed: {e}"));
            }
        }
    };

    if !status.success() {
        let mut stderr = String::new();
        if let Some(mut s) = child.stderr.take() {
            use std::io::Read;
            let _ = s.read_to_string(&mut stderr);
        }
        let _ = fs::remove_file(&new_exe);
        return Err(if stderr.trim().is_empty() {
            "Download failed (network error)".into()
        } else {
            format!("Download failed: {}", stderr.trim())
        });
    }

    // Sanity check: make sure we received a real Windows executable.
    let header = fs::read(&new_exe).map_err(|e| format!("Downloaded file unreadable: {e}"))?;
    if header.len() < 1024 || &header[..2] != b"MZ" {
        let _ = fs::remove_file(&new_exe);
        return Err("Downloaded file is not a valid Windows executable".into());
    }
    set_progress(shared, 1.0);

    if let Ok(mut st) = shared.lock() {
        st.installing = true;
    }
    ctx.request_repaint();

    let target_exe = std::env::current_exe().map_err(|e| format!("Cannot locate app exe: {e}"))?;
    launch_apply_script(&dir, &new_exe, &target_exe)?;

    // Give the UI a moment to paint "installing", then exit so the script can
    // replace the exe and start the new version.
    thread::sleep(Duration::from_millis(500));
    ctx.send_viewport_cmd(ViewportCommand::Close);
    ctx.request_repaint();
    Ok(())
}

fn launch_apply_script(dir: &Path, new_exe: &Path, target_exe: &Path) -> Result<(), String> {
    let script_path = dir.join("apply_update.ps1");
    let script = r#"param([int]$OldPid,[string]$NewExe,[string]$TargetExe)
for ($i = 0; $i -lt 150; $i++) {
    if (-not (Get-Process -Id $OldPid -ErrorAction SilentlyContinue)) { break }
    Start-Sleep -Milliseconds 200
}
$ok = $false
for ($i = 0; $i -lt 80; $i++) {
    try {
        Copy-Item -LiteralPath $NewExe -Destination $TargetExe -Force -ErrorAction Stop
        $ok = $true
        break
    } catch {
        Start-Sleep -Milliseconds 250
    }
}
if ($ok) {
    Remove-Item -LiteralPath $NewExe -Force -ErrorAction SilentlyContinue
}
Start-Process -FilePath $TargetExe -WorkingDirectory (Split-Path -Parent $TargetExe)
Remove-Item -LiteralPath $PSCommandPath -Force -ErrorAction SilentlyContinue
"#;
    fs::write(&script_path, script).map_err(|e| format!("Cannot write update script: {e}"))?;

    let mut cmd = Command::new("powershell.exe");
    cmd.args([
        "-NoProfile",
        "-ExecutionPolicy",
        "Bypass",
        "-WindowStyle",
        "Hidden",
        "-File",
    ])
    .arg(&script_path)
    .arg("-OldPid")
    .arg(std::process::id().to_string())
    .arg("-NewExe")
    .arg(new_exe)
    .arg("-TargetExe")
    .arg(target_exe)
    .stdin(Stdio::null())
    .stdout(Stdio::null())
    .stderr(Stdio::null());
    creation_flags(&mut cmd);
    cmd.spawn()
        .map_err(|e| format!("Could not start update installer: {e}"))?;
    Ok(())
}
