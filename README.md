# SpiredmSecure

Lightweight native Windows security and system-monitoring app built in Rust with a dark crimson UI. It watches processes, CPU/GPU/RAM, network connections and persistence in real time, cleans known IOC artifacts, installs like a regular Windows app, runs in the system tray, and updates itself automatically from GitHub Releases.

## Promo film

[![SpiredmSecure promo film](https://github.com/akshaynstack/spiredmsecure/releases/download/v0.1.3/SpiredmSecure-Promo-poster.png)](https://github.com/akshaynstack/spiredmsecure/releases/download/v0.1.3/SpiredmSecure-Promo-1080p.mp4)

A 41-second motion-graphics promo — no voice-over, cut to a custom trap soundtrack synced beat-for-beat. It walks through the app as it actually looks: the live guard overview, process filtering and detail card, network C2 hits, one-click cleanup from AT RISK to PROTECTED, the native Rust internals, tray mode and the auto-update popup.

**[▶ Watch the promo film — 1920×1080 MP4 →](https://github.com/akshaynstack/spiredmsecure/releases/download/v0.1.3/SpiredmSecure-Promo-1080p.mp4)**

## Download & install

Grab the latest release from the [Releases page](https://github.com/akshaynstack/spiredmsecure/releases/latest):

| File | What it does |
|---|---|
| `SpiredmSecure-Setup-<version>.exe` | **Recommended.** Installer (per-user, no admin needed): installs to `%LOCALAPPDATA%\Programs\SpiredmSecure`, creates Desktop and Start Menu shortcuts, adds an **Add or remove programs** entry, and optionally starts with Windows. |
| `spiredmsecure.exe` | Portable-style exe. On first launch it installs itself to `%LOCALAPPDATA%\Programs\SpiredmSecure` (with shortcuts, startup entry and uninstall entry) and relaunches from there. |

After installing, SpiredmSecure runs in the system tray:

- **Closing the window (X) keeps the app running** in the tray — protection continues.
- **Left-click the tray icon** to reopen the window. **Right-click → Open SpiredmSecure / Exit SpiredmSecure** to reopen or quit completely.
- Starts with Windows hidden in the tray (`--background`).

Run `spiredmsecure.exe --uninstall` (or **Settings → UNINSTALL** inside the app / **Add or remove programs**) to remove the app, shortcuts, startup entry and tray icon.

## Auto-update

- On launch, every 15 minutes, and whenever you click the download icon in the title bar, the app checks the latest GitHub Release.
- When a newer version is published, an update icon with a red dot appears and an **Update available** popup opens (also reachable from **Settings → UPDATE AVAILABLE**).
- Click **UPDATE & RESTART**: the app downloads the new `spiredmsecure.exe`, replaces itself and restarts automatically.

## Features

- Live guard: processes, GPU/CPU/RAM load, sockets, Run keys, Startup folders and scheduled tasks.
- Overview dashboard, Processes, Network, Persistence and Logs views.
- Targeted IOC cleanup (processes, Run/RunOnce keys, Startup files, scheduled-task files, IOC folders).
- Uses Windows' bundled `curl.exe` for release checks/downloads; no extra runtime required.

## Build locally

Requires Rust (stable). On Windows, build with:

```powershell
cargo build --release
```

The exe is written to `target\release\spiredmsecure.exe` (app icon and Windows version info are embedded by `build.rs` from `assets/icon.ico`). Toolchain helpers used during development live in `scripts/` (`dev-env.ps1`, `build.ps1`, `run.ps1`).

The Windows installer is built with [Inno Setup](https://jrsoftware.org/isinfo.php) from `installer\SpiredmSecure.iss`:

```powershell
Copy-Item target\release\spiredmsecure.exe installer\spiredmsecure.exe
& "C:\Program Files (x86)\Inno Setup 6\ISCC.exe" "installer\SpiredmSecure.iss" /DAppVersion=0.1.2
```

## Release pipeline

Pushing to `main` triggers [`.github/workflows/release.yml`](.github/workflows/release.yml), which:

1. Builds a self-contained release exe on Windows (static CRT, MSVC).
2. Reads the `version` from `Cargo.toml`.
3. Builds `SpiredmSecure-Setup-<version>.exe` with Inno Setup.
4. Creates GitHub Release `v<version>` (or updates its assets and notes) with both `spiredmsecure.exe` and the setup exe.

To ship an update that users are notified about, bump `version` in `Cargo.toml`, commit and push to `main`. Existing apps detect the new release automatically.

## Cleanup script quick use

The standalone PowerShell cleanup script and daily scheduled task helpers are also included:

| Action | File |
|---|---|
| Preview only (no admin needed) | `powershell -ExecutionPolicy Bypass -File .\scripts\SpiredmSecure-Cleanup.ps1 -DryRun` |
| Clean now | Double-click `scripts\Run-Cleanup-Now.cmd` |
| Install daily task (03:30) | Double-click `scripts\Install-DailyCleanup.cmd` |
| Clean + Defender quick scan | `powershell -ExecutionPolicy Bypass -File .\scripts\SpiredmSecure-Cleanup.ps1 -Scan` |
| Remove daily task | Double-click `scripts\Uninstall-DailyCleanup.cmd` |

Logs: `C:\ProgramData\SpiredmSecure\logs\cleanup-YYYY-MM-DD.log`

Full build notes: [`docs/PLAN.md`](docs/PLAN.md)
