//! Per-user installation, shortcuts, startup entry and uninstall support.
//!
//! When the app is launched from anywhere other than its installed location
//! (for example straight from the Downloads folder), it copies itself to
//! `%LOCALAPPDATA%\Programs\SpiredmSecure`, creates Desktop and Start Menu
//! shortcuts, registers itself in "Add or remove programs" and as a startup
//! app, then relaunches from the installed location.

use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

pub const APP_NAME: &str = "SpiredmSecure";
pub const EXE_NAME: &str = "spiredmsecure.exe";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
const UNINSTALL_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\SpiredmSecure";

pub fn install_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Users\Public"));
    base.join("Programs").join(APP_NAME)
}

pub fn installed_exe() -> PathBuf {
    install_dir().join(EXE_NAME)
}

pub fn current_exe() -> PathBuf {
    std::env::current_exe().unwrap_or_else(|_| installed_exe())
}

fn norm(p: &Path) -> String {
    p.to_string_lossy()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_ascii_lowercase()
}

/// True when the running exe already lives in the install folder (or when the
/// developer opts out with `SPIREDMSECURE_PORTABLE=1`).
pub fn is_installed_running() -> bool {
    if std::env::var_os("SPIREDMSECURE_PORTABLE").is_some() {
        return true;
    }
    let cur = current_exe();
    let inst = installed_exe();
    match (fs::canonicalize(&cur), fs::canonicalize(&inst)) {
        (Ok(a), Ok(b)) => norm(&a) == norm(&b),
        _ => norm(&cur) == norm(&inst),
    }
}

pub fn started_in_background() -> bool {
    std::env::args().any(|a| a == "--background")
}

fn hidden(cmd: &mut Command) {
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW);
}

fn run_hidden(program: &str, args: &[&str]) -> bool {
    let mut cmd = Command::new(program);
    cmd.args(args);
    hidden(&mut cmd);
    cmd.status().map(|s| s.success()).unwrap_or(false)
}

fn reg_add(key: &str, value_name: &str, reg_type: &str, data: &str) -> bool {
    run_hidden(
        "reg.exe",
        &[
            "add", key, "/v", value_name, "/t", reg_type, "/d", data, "/f",
        ],
    )
}

fn reg_delete(key: &str, value_name: Option<&str>) -> bool {
    let mut args: Vec<&str> = vec!["delete", key];
    if let Some(v) = value_name {
        args.push("/v");
        args.push(v);
    }
    args.push("/f");
    run_hidden("reg.exe", &args)
}

fn ps_quote(s: &str) -> String {
    s.replace('\'', "''")
}

fn run_powershell_file(dir: &Path, name: &str, script: &str) -> bool {
    let path = dir.join(name);
    if fs::write(&path, script).is_err() {
        return false;
    }
    let ok = run_hidden(
        "powershell.exe",
        &[
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-WindowStyle",
            "Hidden",
            "-File",
            &path.to_string_lossy(),
        ],
    );
    let _ = fs::remove_file(&path);
    ok
}

fn shortcut_script(exe: &Path) -> String {
    let exe_q = ps_quote(&exe.to_string_lossy());
    let dir_q = ps_quote(&install_dir().to_string_lossy());
    format!(
        r#"$ErrorActionPreference = 'SilentlyContinue'
$exe = '{exe_q}'
$wd = '{dir_q}'
Unblock-File -LiteralPath $exe
$ws = New-Object -ComObject WScript.Shell
foreach ($folder in @([Environment]::GetFolderPath('Desktop'), [Environment]::GetFolderPath('Programs'))) {{
    if (-not $folder) {{ continue }}
    $path = Join-Path $folder '{name}.lnk'
    $l = $ws.CreateShortcut($path)
    $l.TargetPath = $exe
    $l.WorkingDirectory = $wd
    $l.IconLocation = "$exe,0"
    $l.Description = '{name} - real-time Windows security monitor'
    $l.Save()
    Unblock-File -LiteralPath $path
}}
"#,
        exe_q = exe_q,
        dir_q = dir_q,
        name = APP_NAME
    )
}

fn remove_shortcut_script() -> String {
    format!(
        r#"$ErrorActionPreference = 'SilentlyContinue'
foreach ($folder in @([Environment]::GetFolderPath('Desktop'), [Environment]::GetFolderPath('Programs'))) {{
    if (-not $folder) {{ continue }}
    Remove-Item -LiteralPath (Join-Path $folder '{name}.lnk') -Force -ErrorAction SilentlyContinue
}}
"#,
        name = APP_NAME
    )
}

/// Installs the app for the current user and returns the installed exe path.
pub fn install() -> Result<PathBuf, String> {
    let cur = current_exe();
    let dir = install_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Cannot create {}: {e}", dir.display()))?;
    let target = dir.join(EXE_NAME);

    if norm(&cur) != norm(&target) {
        // If an older installed copy is running, Windows blocks the overwrite.
        fs::copy(&cur, &target).map_err(|e| {
            format!(
                "Cannot copy app files to {}: {e}. If an installed copy is running, exit it from the tray and try again.",
                dir.display()
            )
        })?;
    }

    // Best-effort shortcuts (Desktop + Start Menu); never fail installation for these.
    let _ = run_powershell_file(&dir, "_shortcuts.ps1", &shortcut_script(&target));

    let version = env!("CARGO_PKG_VERSION");
    let quoted_exe = format!("\"{}\"", target.display());
    // Start with Windows (hidden straight to the tray).
    reg_add(
        RUN_KEY,
        APP_NAME,
        "REG_SZ",
        &format!("{quoted_exe} --background"),
    );

    // Add or remove programs entry.
    let size_kb = fs::metadata(&target).map(|m| m.len() / 1024).unwrap_or(0);
    reg_add(UNINSTALL_KEY, "DisplayName", "REG_SZ", APP_NAME);
    reg_add(UNINSTALL_KEY, "DisplayVersion", "REG_SZ", version);
    reg_add(UNINSTALL_KEY, "Publisher", "REG_SZ", APP_NAME);
    reg_add(
        UNINSTALL_KEY,
        "InstallLocation",
        "REG_SZ",
        &dir.to_string_lossy(),
    );
    reg_add(
        UNINSTALL_KEY,
        "DisplayIcon",
        "REG_SZ",
        &format!("{quoted_exe},0"),
    );
    reg_add(
        UNINSTALL_KEY,
        "UninstallString",
        "REG_SZ",
        &format!("{quoted_exe} --uninstall"),
    );
    reg_add(UNINSTALL_KEY, "NoModify", "REG_DWORD", "1");
    reg_add(UNINSTALL_KEY, "NoRepair", "REG_DWORD", "1");
    reg_add(
        UNINSTALL_KEY,
        "EstimatedSize",
        "REG_DWORD",
        &size_kb.to_string(),
    );

    Ok(target)
}

/// Launches the freshly installed exe (visible, normal window).
pub fn spawn_installed(exe: &Path) -> Result<(), String> {
    Command::new(exe)
        .arg("--installed")
        .current_dir(exe.parent().unwrap_or_else(|| Path::new(".")))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Installed, but could not start {}: {e}", exe.display()))
}

/// Returns the Inno Setup uninstaller (`unins000.exe` etc.) if this copy was
/// installed with `SpiredmSecure-Setup-*.exe`.
pub fn inno_uninstaller() -> Option<PathBuf> {
    let dir = install_dir();
    let entries = fs::read_dir(&dir).ok()?;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if name.starts_with("unins") && name.ends_with(".exe") && entry.path().is_file() {
            return Some(entry.path());
        }
    }
    None
}

/// Removes shortcuts, startup entry, uninstall registration and (after this
/// process exits) the install folder itself.
pub fn uninstall() -> Result<(), String> {
    let dir = install_dir();
    let temp = std::env::temp_dir();
    let _ = run_powershell_file(&temp, "spiredmsecure_rm_shortcuts.ps1", &remove_shortcut_script());
    reg_delete(RUN_KEY, Some(APP_NAME));
    reg_delete(UNINSTALL_KEY, None);

    // Wait for this process to exit, then delete the installed executable and folder.
    let exe_q = ps_quote(&installed_exe().to_string_lossy());
    let dir_q = ps_quote(&dir.to_string_lossy());
    let script = format!(
        r#"$ErrorActionPreference = 'SilentlyContinue'
Start-Sleep -Milliseconds 400
for ($i = 0; $i -lt 80; $i++) {{
    try {{
        Remove-Item -LiteralPath '{exe_q}' -Force -ErrorAction Stop
        break
    }} catch {{
        Start-Sleep -Milliseconds 250
    }}
}}
for ($i = 0; $i -lt 20; $i++) {{
    if (-not (Test-Path -LiteralPath '{dir_q}')) {{ break }}
    Remove-Item -LiteralPath '{dir_q}' -Recurse -Force -ErrorAction SilentlyContinue
    if (Test-Path -LiteralPath '{dir_q}') {{ Start-Sleep -Milliseconds 250 }}
}}
Remove-Item -LiteralPath $PSCommandPath -Force -ErrorAction SilentlyContinue
"#,
        exe_q = exe_q,
        dir_q = dir_q
    );
    let script_path = temp.join("spiredmsecure_uninstall.ps1");
    fs::write(&script_path, script).map_err(|e| format!("Cannot write uninstall script: {e}"))?;
    let mut cmd = Command::new("powershell.exe");
    cmd.args([
        "-NoProfile",
        "-ExecutionPolicy",
        "Bypass",
        "-WindowStyle",
        "Hidden",
        "-File",
    ])
    .arg(&script_path);
    hidden(&mut cmd);
    cmd.spawn()
        .map_err(|e| format!("Could not start uninstaller: {e}"))?;
    // Tiny pause so the helper is definitely running before we exit.
    std::thread::sleep(Duration::from_millis(120));
    Ok(())
}
