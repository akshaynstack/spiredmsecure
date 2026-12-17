# SpiredmSecure — Rust Windows Security Suite Build Plan

> Lightweight native Windows monitor + cleanup engine with a dark, game-launcher-style UI in lime green.

---

## 1. Product Vision

**SpiredmSecure** is a single, native Rust `.exe` that shows everything running on a Windows PC in real time and flags anything suspicious:

- Processes (CPU, GPU, RAM, disk, signature, parent, path)
- Network connections (remote IP, port, owning process, C2/blocklist hits)
- Persistence (Run keys, Startup folder, Scheduled Tasks, Services, WMI)
- System load (CPU / GPU / RAM / disk / network) with live graphs
- Threat findings with one-click **Kill**, **Quarantine**, **Remove Task**, **Block IP**

It should feel instant and look like a modern game server browser — not like Windows Task Manager, and not like an Electron app.

### Non-goals for v1

- Not a full antivirus replacement (no kernel minifilter at launch).
- No mandatory cloud account or telemetry.
- No Electron / WebView2 runtime dependency.
- No kernel driver in v1 (optional hardened driver in later versions).

---

## 2. Performance Targets ("1000x faster" made measurable)

Web/Electron dashboards typically take 3–8 seconds to start and 150–400 MB RAM. SpiredmSecure targets:

| Metric | Target |
|---|---|
| Cold start to first frame | **< 150 ms** |
| Idle memory (tray + UI hidden) | **< 25 MB** |
| Idle CPU | **< 0.2%** |
| UI frame rate | **60+ FPS** |
| Process snapshot (1,000+ procs) | **< 15 ms** |
| Event-to-alert latency (ETW) | **< 100 ms** |
| Remediation action (kill / task remove) | **< 50 ms** |
| Installer / binary size | **< 15 MB** single exe |
| GPU polling overhead | **< 1%** |

How we actually hit these numbers:

1. **Native Rust** with zero runtime, no JS/DOM.
2. **ETW real-time events** for process/network/DNS/file changes instead of polling WMI.
3. **Win32 table APIs** (`GetExtendedTcpTable`) instead of slow `netstat`/WMI queries.
4. **PDH counters** for GPU usage in one batched call.
5. **Bounded channels + ring buffer**; no per-frame allocations in the render loop.
6. **Event-driven repaint** — UI only redraws when data changes or animation is active.
7. **Release profile**: LTO, single codegen unit, strip symbols.

Benchmark against a baseline (Electron/Next.js prototype or Task Manager) and publish measured numbers rather than a marketing multiple.

---

## 3. Tech Stack

### Core

| Layer | Choice | Why |
|---|---|---|
| Language | Rust stable (edition 2021/2024) | Memory safety + native speed |
| UI | **`eframe` / `egui`** with `wgpu` backend | Single exe, GPU-rendered, tiny RAM, easy custom widgets |
| Windowing | `winit` (via eframe) | Native Win32, DPI aware, borderless custom title bar |
| Tray / hotkeys | `tray-icon`, `global-hotkey` | Background resident mode |
| Serialization | `serde`, `serde_json` | Config, rules, logs |
| Errors | `thiserror`, `anyhow` | Clean error handling |
| Concurrency | `crossbeam-channel`, `parking_lot` | Lock-free-ish telemetry pipeline |
| Logging | `tracing`, `tracing-subscriber` | Structured logs + UI feed |
| Hashing / signing | `sha2`, `hex`, Win32 `WinVerifyTrust` | File integrity & Authenticode state |
| Persistence | `winreg` + Task Scheduler COM (`windows` crate) | Run keys, tasks, services |
| Time | `time` or `chrono` | Timestamps |
| Config files | `ron` or JSON | Human-readable rules/theme |

### Windows APIs (`windows` crate)

- **Processes:** `CreateToolhelp32Snapshot`, `Process32FirstW/NextW`, `OpenProcess`, `QueryFullProcessImageNameW`, `GetProcessTimes`, `GetProcessMemoryInfo`, `NtQuerySystemInformation` (for fast CPU totals).
- **Network:** `GetExtendedTcpTable`, `GetExtendedUdpTable` from `iphlpapi.dll`, `GetOwnerModuleFromTcpEntry` for PID mapping.
- **GPU:** PDH counters — `\GPU Engine(*)\Utilization Percentage`, `\GPU Adapter Memory(*)\Dedicated Usage`, `\GPU Adapter Memory(*)\Shared Usage` (parser handles `pid_1234_..._engtype_3d` instance names).
- **ETW:** `Microsoft-Windows-Kernel-Process`, `Microsoft-Windows-TCPIP`, `Microsoft-Windows-DNS-Client`, `Microsoft-Windows-Kernel-File`, `Microsoft-Windows-EventLog` via `StartTraceW` / `OpenTraceW` / `ProcessTrace`.
- **Signature verification:** `WinVerifyTrust` + `CryptQueryObject` for signer name.
- **Scheduled Tasks:** Task Scheduler 2.0 COM (`ITaskService`, `ITaskFolder`, `IRegisteredTask`) for enumeration, removal, and creation.
- **Services:** SCM API (`OpenSCManagerW`, `EnumServicesStatusExW`, `QueryServiceConfigW`, `ControlService`, `DeleteService`).
- **Firewall:** `INetFwPolicy2` COM or `netsh advfirewall` via direct API wrappers (avoid shelling out where possible).
- **AMSI / Defender history:** read Windows Defender Operational event log (`Microsoft-Windows-Windows Defender/Operational`) via `EvtSubscribe`/`EvtQuery`.

### Why egui/eframe over Tauri

- Tauri still needs **WebView2** (Edge runtime) → 60–150 MB RAM baseline and slower startup.
- egui renders directly through GPU (`wgpu`/glow), produces a **~8–15 MB exe**, starts in milliseconds, and gives full control over custom cards, glows, and animations.
- For the screenshot's dark gaming aesthetic, egui with custom painting (`Painter`, rounded rects, gradients, blur-like layers) is enough. Use embedded fonts and SVG/PNG icons.

### Crate list (Cargo.toml outline)

```toml
[package]
name = "spiredmsecure"
version = "0.1.0"
edition = "2021"

[dependencies]
eframe = { version = "0.31", default-features = false, features = ["wgpu", "default_fonts"] }
egui = "0.31"
egui_extras = "0.31"
egui_plot = "0.31"
windows = { version = "0.60", features = [
  "Win32_Foundation",
  "Win32_System_ProcessStatus",
  "Win32_System_Threading",
  "Win32_System_Diagnostics_ToolHelp",
  "Win32_System_Performance",
  "Win32_NetworkManagement_IpHelper",
  "Win32_NetworkManagement_NetManagement",
  "Win32_Security",
  "Win32_System_Registry",
  "Win32_System_Com",
  "Win32_System_Ole",
  "Win32_System_TaskScheduler",
  "Win32_Security_WinTrust",
  "Win32_System_EventLog",
] }
winreg = "0.55"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
crossbeam-channel = "0.5"
parking_lot = "0.12"
tracing = "0.1"
tracing-subscriber = "0.3"
sha2 = "0.10"
hex = "0.4"
thiserror = "2"
anyhow = "1"
time = { version = "0.3", features = ["formatting"] }
tray-icon = "0.19"
global-hotkey = "0.7"
```

> Pin exact versions during scaffolding; the above is a starting point.

### Release profile

```toml
[profile.release]
opt-level = 3
lto = "fat"
codegen-units = 1
panic = "abort"
strip = true
```

---

## 4. Architecture

```
┌──────────────────────────────────────────────────────────────────────┐
│                            UI THREAD (egui)                          │
│  Overview │ Processes │ Network │ Persistence │ Firewall │ Logs      │
│  - reads latest snapshot (ArcSwap / RwLock)                          │
│  - sends user actions through action channel                         │
└───────────────▲──────────────────────────────────────┬───────────────┘
                │ snapshots + findings                 │ actions
┌───────────────┴──────────────────────────────────────▼───────────────┐
│                         CORE / ENGINE THREADS                        │
│                                                                      │
│  Collectors (threads/tasks)          Rule Engine                     │
│  ┌──────────────────────────┐       ┌─────────────────────────────┐  │
│  │ process.rs  (ETW + 1s)   │       │ 20+ built-in rules          │  │
│  │ network.rs  (ETW + 1s)   │──────▶│ scoring + dedup + cooldown  │  │
│  │ gpu.rs      (PDH 1s)     │       │ evidence collection         │  │
│  │ system.rs   (CPU/RAM)    │       └─────────────┬───────────────┘  │
│  │ persistence.rs (5min +  │                     │ Finding           │
│  │   ETW triggers)          │                     ▼                   │
│  │ defender.rs (EventLog)   │       ┌─────────────────────────────┐  │
│  └──────────────────────────┘       │ Alert store (ring + JSONL)  │  │
│                                     └─────────────────────────────┘  │
│  Action Broker (elevated helper)                                     │
│  ┌────────────────────────────────────────────────────────────────┐  │
│  │ kill_tree · quarantine · delete_task · remove_run_key ·        │  │
│  │ delete_service · block_ip · restore_point · audit log          │  │
│  └────────────────────────────────────────────────────────────────┘  │
└──────────────────────────────────────────────────────────────────────┘
```

### Data model (sketch)

```rust
struct ProcessSnapshot {
    pid: u32,
    parent_pid: u32,
    name: String,
    path: Option<PathBuf>,
    cmdline: String,
    user: String,
    cpu_pct: f32,
    gpu_pct: f32,
    ram_bytes: u64,
    start_time: SystemTime,
    signature: SignatureState, // Valid(name) | Unsigned | Invalid | Unknown
    sha256: Option<[u8; 32]>,
}

struct Connection {
    pid: u32,
    proto: Tcp | Udp,
    local: SocketAddr,
    remote: SocketAddr,
    state: String,
    remote_host: Option<String>,
}

struct PersistenceItem {
    kind: RunKey | StartupFolder | ScheduledTask | Service | WmiSub,
    name: String,
    command: String,
    target_exists: bool,
    signature: SignatureState,
    last_run: Option<SystemTime>,
}

struct Finding {
    id: u64,
    rule_id: &'static str,
    severity: Severity, // Info | Low | Medium | High | Critical
    title: String,
    evidence: Vec<Evidence>,
    pids: Vec<u32>,
    paths: Vec<PathBuf>,
    ips: Vec<IpAddr>,
    first_seen: SystemTime,
    last_seen: SystemTime,
    actions: Vec<ActionKind>,
}
```

### Threading rules

- Telemetry threads never block the UI; they publish immutable snapshots via `ArcSwap` or `RwLock<Arc<Snapshot>>`.
- UI renders at 60 FPS only while visible + animating; otherwise `request_repaint_after(1s)`.
- Poll intervals: CPU/RAM/GPU/network **1 s**; persistence full sweep **5 min** or on ETW process start / registry event; Defender log **30 s**.
- Ring buffers fixed capacity (e.g., 300 points per graph) to avoid unbounded memory.

---

## 5. Detection Rules (v1)

Rules are pure functions over normalized telemetry, each with an ID, severity, MITRE-ish tag, and suggested actions.

| Rule ID | Trigger | Severity | Action |
|---|---|---|---|
| `PROC_LOLBIN_REGMASM` | `RegAsm.exe`/`mshta.exe`/`rundll32.exe` with unusual args (`#system32`, no `.dll`) or outbound connection | Critical | Kill tree, block IP |
| `TASK_MASQUERADE` | Task name contains Windows/Adobe/BitLocker/Update but action runs from AppData/ProgramData/Temp or unsigned binary | High | Remove task |
| `EXEC_UNSIGNED_APPDATA` | Unsigned exe running from `AppData`, `ProgramData`, `Temp` | Medium/High | Quarantine, kill |
| `RUNKEY_SCRIPT_PROXY` | Run key launches `wscript`/`cscript`/`mshta`/`powershell -enc` from cache/temp | High | Remove value |
| `SIGNED_BINARY_MISPLACED` | Validly signed MS binary (e.g., Teams/`taskhostw`) running from user-writable dir | High | Quarantine |
| `NET_C2_BLOCKLIST` | Established outbound TCP/UDP to IOC IP/domain feed | Critical | Block IP, kill process |
| `NET_RARE_PORT` | Unsigned process connecting to uncommon high port with long-lived socket | Medium | Inspect |
| `GPU_SUSTAINED_UNKNOWN` | Non-allowlisted unsigned process > 40% GPU for > 60 s | High | Kill / inspect |
| `MINER_HEURISTIC` | High CPU/GPU + pool-like ports (3333, 4444, 14444, 45700) or `stratum` strings | High | Kill, block |
| `SERVICE_USER_PATH` | Service binary in user-writable path | High | Disable/delete |
| `TASK_STALE` | Task action points to missing path (leftover persistence) | Low | Remove |
| `DEFENDER_THREAT_HISTORY` | Defender event log shows `DidThreatExecute = true` without remediation | Critical | Surface + scan |
| `PROC_NAME_MISMATCH` | Process masquerades as system binary but wrong path/signature | High | Kill, quarantine |
| `PERSIST_NEW` | New Run key / task / service created since baseline | Info/Medium | Review |

**Scoring:** findings roll up into a 0–100 risk score shown in the hero card; critical active items pin the UI to red/amber warning state and system tray badge.

Rules live in `src/detect/rules/` as Rust modules, with optional data-driven thresholds in `%ProgramData%\SpiredmSecure\rules.toml`. Start with code-defined rules; add hot-reload later.

---

## 6. Remediation & Privilege Model

### Actions

- **Kill process tree:** resolve descendants, attempt graceful close, then `TerminateProcess`; report failures.
- **Quarantine:** move file to `C:\ProgramData\SpiredmSecure\Quarantine\<sha256>\`, strip execute permission, write manifest (original path, hash, signature, reason, timestamp); restore from UI.
- **Remove scheduled task:** Task Scheduler COM `DeleteTask`.
- **Remove Run key:** export backup `.reg` / JSON first, then delete value.
- **Delete service:** stop + `DeleteService`.
- **Block IP/domain:** add Windows Firewall inbound+outbound rule; log rule name.
- **Scan:** call Defender via `MpCmdRun.exe` or WMI `MSFT_MpScan` (optional, user-triggered).

### Privilege model

- Read-only monitoring works as a normal user (with some path restrictions).
- Remediation requires elevation. For v1: manifest `requireAdministrator` (simplest, secure).
- v2 hardening: split into **UI process (normal user)** + **worker Windows service (SYSTEM)** communicating over a restricted named pipe with explicit command allowlist, UI never executes arbitrary shell.
- Never invoke `cmd.exe /c`, `powershell -Command` for actions; use Win32 COM/API directly.
- Validate every path is absolute, canonicalized, and matches the expected IOC/rule target before deletion.
- Every action writes an append-only audit log (`actions-YYYY-MM-DD.jsonl`).

---

## 7. UI / UX Design

### Visual direction

Inspired by the reference launcher screenshot: near-black background, soft dark cards, condensed uppercase headings, lime green primary accent, subtle lime glows, compact data density, generous card spacing, custom title bar.

### Color tokens (lime theme from Spiredm logo)

| Token | Hex | Use |
|---|---|---|
| `bg.void` | `#050705` | App background |
| `bg.base` | `#090C08` | Window background |
| `surface.card` | `#11150F` | Cards |
| `surface.elevated` | `#171D13` | Hover / inner cards |
| `border.subtle` | `#222A1E` | Card borders |
| `lime.500` | `#C6FF00` | Primary accent (buttons, active tab, glow) |
| `lime.400` | `#D7FF4F` | Hover / highlights |
| `lime.600` | `#9BE000` | Pressed / secondary |
| `text.primary` | `#F4F7EF` | Headings, values |
| `text.muted` | `#8D9784` | Labels, captions |
| `danger` | `#FF4D4D` | Critical alerts |
| `warning` | `#FFB020` | Warnings |
| `info` | `#5CC8FF` | Network/info |
| `ok` | `#C6FF00` | Healthy/protected |

### Typography

- **Display / nav / headings:** `Barlow Condensed` Bold ExtraBold, uppercase, tight tracking (like screenshot's "BROWSE SERVERS", "MOST POPULAR").
- **Body:** `Inter` Regular/Medium.
- **Metrics / IDs / paths:** `JetBrains Mono` bold, tabular numerals.
- Embed fonts in the binary via `include_bytes!` so zero runtime font install.

### Layout skeleton

```
┌──────────────────────────────────────────────────────────────────────────────┐
│ [S] SPIREDMSECURE   OVERVIEW  PROCESSES  NETWORK  PERSISTENCE  FIREWALL  LOGS│
│                                   [● PROTECTED]  [bell] [gear]  [-] [□] [X]  │
├───────────────────────────────────────────────┬──────────────────────────────┤
│ ┌──────────────┐ ┌──────────────────────────┐ │ ┌──────────────────────────┐ │
│ │ SYSTEM STATUS│ │ ACTIVE THREATS           │ │ │ SYSTEM HEALTH            │ │
│ │  RISK SCORE  │ │ [!] RegAsm.exe → C2      │ │ │ CPU  ███░░ 12%           │ │
│ │    0 / 100   │ │ [!] 5 bad tasks          │ │ │ GPU  ██░░░ 10%           │ │
│ │ [SCAN NOW]   │ │ [KILL ALL] [CLEAN ALL]   │ │ │ RAM  ██████░ 35%         │ │
│ └──────────────┘ └──────────────────────────┘ │ │ NET  ▼ 2.1 MB/s          │ │
│ ┌────────────────────────────────────────────┐ │ └──────────────────────────┘ │
│ │ TOP PROCESSES                    SEE ALL > │ │ ┌──────────────────────────┐ │
│ │ 1  chrome.exe      CPU 12%  GPU 4%  1.2GB │ │ │ LIVE FEED                │ │
│ │ 2  obs64.exe       CPU  8%  GPU 4%  420MB │ │ │ 11:51 RegAsm C2 blocked  │ │
│ │ 3  Code.exe        CPU  5%  GPU 2%  650MB │ │ │ 11:50 Task removed       │ │
│ │ 4  brave.exe       CPU  3%  GPU 6%  900MB │ │ │ 03:00 Manifest updated   │ │
│ └────────────────────────────────────────────┘ │ └──────────────────────────┘ │
│ ┌────────────────────────────────────────────┐ │ ┌──────────────────────────┐ │
│ │ TOP CONNECTIONS                  SEE ALL > │ │ │ GPU LOAD (last 60s)      │ │
│ │ brave.exe → 142.251.x.x:443    ESTABLISHED │ │ │   ▁▂▁▁▃▁▁▂▁▁▁▁          │ │
│ └────────────────────────────────────────────┘ │ └──────────────────────────┘ │
└───────────────────────────────────────────────┴──────────────────────────────┘
```

### Views

1. **Overview** — hero risk card, active threats, top processes, connections, live feed, GPU sparkline, quick actions.
2. **Processes** — virtualized table (only visible rows painted), search, filters (`All / Suspicious / Unsigned / Network / GPU / Elevated`), sort by CPU/GPU/RAM/start time, row expand shows cmdline, parent chain, signature, SHA-256, open connections; actions Kill / Quarantine / Properties.
3. **Network** — established/listening connections grouped by process, remote geo/ASN optional offline MMDB, block IP button, per-process bandwidth.
4. **Persistence** — tabs/tables for Run keys, Startup, Scheduled Tasks, Services, WMI subscriptions; highlight unsigned/missing targets/masquerade names; inline remove action.
5. **Firewall** — SpiredmSecure-created block rules, add/remove domain/IP, status.
6. **Logs / History** — detections timeline, action audit log, export report JSON.
7. **Settings** — refresh intervals, tray behavior, allowlist, theme intensity, rule toggles, daily cleanup schedule.

### Micro-interactions

- Lime scan-line shimmer on active scan.
- Health ring / pulse on "PROTECTED".
- New critical finding slides into the feed + tray toast + optional sound.
- Window fade-in 150 ms, hover transitions ≤ 120 ms.
- Custom icon for `S` mark in lime with black cutout.

---

## 8. Repository Layout

```
spiredmsecure/
├─ Cargo.toml
├─ Cargo.lock
├─ build.rs                  # embed icon/manifest, requireAdministrator
├─ assets/
│  ├─ fonts/ (BarlowCondensed-*.ttf, Inter-*.ttf, JetBrainsMono-*.ttf)
│  ├─ icons/
│  └─ logo.svg
├─ src/
│  ├─ main.rs                # eframe boot, tray, single-instance
│  ├─ app.rs                 # root App + navigation state
│  ├─ theme.rs               # color tokens, fonts, spacing
│  ├─ widgets/
│  │  ├─ card.rs
│  │  ├─ metric.rs
│  │  ├─ pill.rs
│  │  ├─ table.rs
│  │  ├─ sparkline.rs
│  │  └─ title_bar.rs
│  ├─ views/
│  │  ├─ overview.rs
│  │  ├─ processes.rs
│  │  ├─ network.rs
│  │  ├─ persistence.rs
│  │  ├─ firewall.rs
│  │  ├─ logs.rs
│  │  └─ settings.rs
│  ├─ model.rs               # snapshots, findings, enums
│  ├─ core/
│  │  ├─ engine.rs           # scheduler, channels, snapshot publishing
│  │  ├─ store.rs            # ring buffers, allowlist, history
│  │  └─ rules_config.rs
│  ├─ telemetry/
│  │  ├─ process.rs
│  │  ├─ network.rs
│  │  ├─ gpu.rs
│  │  ├─ system.rs
│  │  ├─ persistence/
│  │  │  ├─ registry.rs
│  │  │  ├─ tasks.rs
│  │  │  ├─ services.rs
│  │  │  └─ startup.rs
│  │  ├─ signature.rs
│  │  ├─ etw.rs
│  │  └─ defender.rs
│  ├─ detect/
│  │  ├─ engine.rs
│  │  ├─ score.rs
│  │  └─ rules/
│  │     ├─ mod.rs
│  │     ├─ lolbins.rs
│  │     ├─ masquerade.rs
│  │     ├─ network.rs
│  │     ├─ gpu_miner.rs
│  │     └─ persistence.rs
│  ├─ actions/
│  │  ├─ mod.rs
│  │  ├─ kill.rs
│  │  ├─ quarantine.rs
│  │  ├─ firewall.rs
│  │  ├─ tasks.rs
│  │  ├─ registry.rs
│  │  └─ audit.rs
│  └─ util/
├─ docs/
│  ├─ PLAN.md
│  └─ RULES.md
├─ scripts/
│  ├─ SpiredmSecure-Cleanup.ps1
│  ├─ Run-Cleanup-Now.cmd
│  ├─ Install-DailyCleanup.cmd
│  └─ Uninstall-DailyCleanup.cmd
└─ tests/
   ├─ fixtures/
   └─ detection_tests.rs
```

Runtime files (`%ProgramData%\SpiredmSecure\`):

```
config.toml
rules.toml
allowlist.json
logs/app-YYYY-MM-DD.log
logs/actions-YYYY-MM-DD.jsonl
quarantine/<sha256>/...
```

---

## 9. Delivery Roadmap

### Phase 0 — Scaffold & design shell (1–2 days)

- `cargo new spiredmsecure`, window opens 1280×800 dark lime shell.
- Embedded fonts, custom title bar, top nav, card widget, pill widget.
- Mock data for overview page; 60 FPS verified.
- **Done when:** `cargo run --release` shows pixel-close theme shell, <150 ms start, <30 MB RAM.

### Phase 1 — Live telemetry core (4–5 days)

- Process collector (Win32 snapshot + CPU delta + RAM + path + cmdline + parent + signature).
- GPU collector via PDH (per-process `engtype_3d` mapped by PID).
- System CPU/RAM counters.
- Network collector via `GetExtendedTcpTable` + PID.
- Background thread + `ArcSwap` snapshots; wire real data into Overview and Processes.
- **Done when:** numbers match Task Manager within 1 s, idle CPU <0.5%, 1,000 processes refresh <15 ms.

### Phase 2 — ETW + persistence collectors (4–5 days)

- ETW real-time session for process start/stop and TCP connects (fallback polling if session fails).
- Run keys (HKCU/HKLM/WOW6432Node), Startup folders, Scheduled Tasks (COM), Services (SCM), WMI subscriptions.
- Authenticode state + SHA-256 lazy cache.
- **Done when:** new process appears in UI <250 ms; persistence page lists all items with signatures and flags unsigned paths.

### Phase 3 — Detection engine + rules (4 days)

- Rule trait, evidence model, dedup/cooldown, risk score, allowlist.
- Implement v1 rules table (Section 5), including all IOCs from the December 2026 infection as regression fixtures.
- Defender event log ingestion.
- Unit tests with synthetic snapshots.
- **Done when:** test fixture reproducing the infection triggers all expected critical/high findings.

### Phase 4 — Slick UI completion (5–6 days)

- Overview hero, active threats cards, live feed, sparklines/plots.
- Processes virtualized table with filters + row detail panel.
- Network, Persistence, Firewall, Logs, Settings views.
- Tray icon + menu, minimize-to-tray, single instance, keyboard shortcuts.
- **Done when:** all views usable with 1,000+ processes at 60 FPS; no layout jank.

### Phase 5 — Remediation + safety (4–5 days)

- Kill tree, quarantine/restore, remove task, remove Run key, delete service, firewall block, Defender scan trigger.
- Backup-before-delete, audit log, confirmation modals for destructive actions.
- Elevated helper strategy (manifest v1, service split v2).
- **Done when:** every action verified on VM with harmless test artifacts and restores cleanly from quarantine.

### Phase 6 — Hardening, installer, benchmarks (4–5 days)

- `build.rs` manifest (DPI aware, long path aware, requireAdministrator), icon, version info.
- Inno Setup / WiX installer; optional autostart; uninstaller.
- Criterion benches for collectors/rules; 24h soak test for leaks; false-positive pass on clean Windows VM.
- Code signing cert; release CI workflow.
- Daily cleanup parity: app can schedule its own built-in cleanup task (replacing PowerShell script later).

### Phase 7 — v1.0 release

- Docs, screenshots, demo, changelog, checksums.
- Optional: signed rule updates, offline GeoIP/ASN DB, upload to VirusTotal by hash (explicit consent only).

---

## 10. Testing & Validation

- **Unit tests:** rules given synthetic events; path canonicalization; signature states; config parsing.
- **Integration tests:** spawn harmless test processes and a local TCP listener; assert detection + remediation (use temp files only).
- **VM lab:** clean Windows 11 VM snapshot; install, run full scan, performance benchmark, uninstall cleanly.
- **Regression fixture:** encode the exact IOC set discovered on this PC (task names, paths, RegAsm `#system32`, C2 IP, fake Runtime Broker) as test data — not live malware.
- **Benchmarks:** `cargo bench` + PowerShell timing:
  - cold start: measure from `Start-Process` to first log line / window ready
  - memory: `WorkingSet64`, private bytes after 10 min idle
  - CPU: `Get-Counter` idle average over 60 s
  - collector timing: microbench marks per 1,000 processes / 5,000 connections

---

## 11. Security & Safety Checklist

- [ ] Every remediation target validated (absolute path, allowlist of IOC/action scope, canonicalized).
- [ ] Backup before registry/service/task deletion.
- [ ] No `cmd /c` or PowerShell string interpolation for actions.
- [ ] Signed binaries only; verify signature + hash before killing/quarantining system-lookalike signed files.
- [ ] Self-protection later: worker service; signed rule updates; tamper-resistant config.
- [ ] Audit log immutable append-only; UI shows action history.
- [ ] No telemetry/cloud by default; all data local.
- [ ] Tested against false positives (OBS, Discord, VS Code, games, NVIDIA Broadcast, Brave/Chrome).
- [ ] DPI scaling 100–200%, multi-monitor, low-end GPU fallback.

---

## 12. First Sprint Checklist (start here)

1. `cargo new spiredmsecure --bin` in repo root; add release profile.
2. Copy theme tokens + fonts into `theme.rs`; build `Card`, `Pill`, `TitleBar` widgets.
3. Implement `Overview` mock with lime hero card and live feed card.
4. Implement `telemetry/process.rs` (snapshot + CPU delta) and replace mock rows.
5. Implement `telemetry/gpu.rs` (PDH) and system metrics.
6. Add `telemetry/network.rs` (`GetExtendedTcpTable`).
7. Add `detect/rules/lolbins.rs` + `masquerade.rs`, feed findings into active threats card.
8. Add tray icon + minimize-to-tray.
9. Benchmark vs targets and record numbers in `docs/BENCHMARKS.md`.

**Definition of done for prototype:** opens in <150 ms, shows real processes with CPU/GPU/RAM, lists network connections with owning process, flags `RegAsm.exe #system32` + masquerading tasks from the IOC rule set, and stays under 35 MB RAM while visible.
