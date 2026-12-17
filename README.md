# SpiredmSecure

Lightweight native Windows security and system-monitoring app built in Rust with a dark crimson UI. It watches processes, CPU/GPU/RAM, network connections and persistence in real time, cleans known IOC artifacts, and updates itself automatically from GitHub Releases.

## Download

Grab the latest `spiredmsecure.exe` from the [Releases page](https://github.com/akshaynstack/spiredmsecure/releases/latest). No installer is needed — run the exe directly.

## Auto-update

- On launch, every 15 minutes, and whenever you click the download icon in the title bar, the app checks the latest GitHub Release.
- When a newer version is published, an update icon with a red dot appears and an **Update available** popup opens.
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

The exe is written to `target\release\spiredmsecure.exe`. Toolchain helpers used during development live in `scripts/` (`dev-env.ps1`, `build.ps1`, `run.ps1`).

## Release pipeline

Pushing to `main` triggers [`.github/workflows/release.yml`](.github/workflows/release.yml), which:

1. Builds a self-contained release exe on Windows (static CRT).
2. Reads the `version` from `Cargo.toml`.
3. Creates GitHub Release `v<version>` (or updates its `spiredmsecure.exe` asset).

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
