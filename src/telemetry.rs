use crate::model::{
    Action, ConnectionInfo, FeedItem, Finding, Notice, PersistenceInfo, ProcessInfo, Severity,
    Snapshot,
};
use std::collections::{HashMap, HashSet, VecDeque};
use std::ffi::c_void;
use std::net::Ipv4Addr;
use std::path::Path;
use std::ptr::{null, null_mut};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
use windows_sys::Win32::NetworkManagement::IpHelper::{
    GetExtendedTcpTable, MIB_TCPTABLE_OWNER_PID, TCP_TABLE_OWNER_PID_ALL,
};
use windows_sys::Win32::Networking::WinSock::AF_INET;
use windows_sys::Win32::System::Performance::{
    PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY, PDH_MORE_DATA,
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW,
    PdhOpenQueryW,
};
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WRITE};
use winreg::RegKey;

const C2_IP: &str = "130.12.183.48";
const MAX_PROCESS_ROWS: usize = 600;

const IOC_PATH_FRAGMENTS: &[&str] = &[
    "\\odix\\",
    "\\odmy\\",
    "\\odi5\\",
    "\\onedrivecloud\\",
    "\\diagnosissync\\",
    "\\diagnosis sync\\",
];

const IOC_SERVICE_NAMES: &[&str] = &[
    "ODIx.exe",
    "ODMy.exe",
    "ODI5.exe",
    "OneDriveCloud",
    "DiagnosisSync",
];

const IOC_TASK_NAMES: &[&str] = &[
    "Adobe-Genuine-Software-Integrity-Scheduler-1.0_ODIx",
    "BitLocker Encrypt All Drives",
    "CloudDrive_ODMy",
    "TaskScheduler_ODI5",
    "WindowsActionsDialog",
];

pub fn spawn(ctx: egui::Context, shared: Arc<Mutex<Snapshot>>, actions: Receiver<Action>) {
    std::thread::spawn(move || {
        let mut system = match System::new_all() {
            Ok(s) => s,
            Err(e) => {
                if let Ok(mut snap) = shared.lock() {
                    snap.last_error = Some(format!("sysinfo init failed: {e}"));
                }
                return;
            }
        };
        system.refresh_all();
        std::thread::sleep(Duration::from_millis(500));

        let gpu = GpuCollector::new();
        let mut cpu_history: VecDeque<f32> = VecDeque::with_capacity(60);
        let mut gpu_history: VecDeque<f32> = VecDeque::with_capacity(60);
        let mut feed: VecDeque<FeedItem> = VecDeque::with_capacity(40);
        let mut last_keys: HashSet<String> = HashSet::new();
        let mut persistence_cache: Vec<PersistenceInfo> = Vec::new();
        let mut tick: u64 = 0;
        let mut notice_seq: u64 = 0;
        let mut notice: Option<Notice> = None;
        let mut pending_notice: Option<(String, bool)> = None;
        let cpu_cores =
            std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1) as f32;
        let refresh_kind = ProcessRefreshKind::nothing()
            .with_cpu()
            .with_memory()
            .with_exe(UpdateKind::OnlyIfNotSet)
            .with_cmd(UpdateKind::OnlyIfNotSet);

        feed.push_back(FeedItem {
            time: now_time(),
            text: "Guard online - real-time telemetry started".to_string(),
            severity: Severity::Info,
        });

        let mut pending_actions: Vec<Action> = Vec::new();

        loop {
            let mut force_persist = false;
            let mut scan_requested = false;
            let mut cleanup_requested = false;
            // Drain any queued UI actions before the sweep.
            while let Ok(a) = actions.try_recv() {
                pending_actions.push(a);
            }
            for action in pending_actions.drain(..) {
                match action {
                    Action::ScanNow => scan_requested = true,
                    Action::Cleanup => cleanup_requested = true,
                }
            }

            if cleanup_requested {
                let stamp = now_time();
                feed.push_back(FeedItem {
                    time: stamp.clone(),
                    text: "CLEANUP STARTED - neutralizing known IOC artifacts".to_string(),
                    severity: Severity::Info,
                });
                let summary = run_cleanup(&mut system, &mut feed, &stamp, refresh_kind);
                let msg = if summary.removed == 0 && summary.failed == 0 {
                    "Cleanup complete: nothing to remove - system already clean".to_string()
                } else if summary.failed == 0 {
                    format!(
                        "Cleanup complete: {} item(s) neutralized",
                        summary.removed
                    )
                } else {
                    format!(
                        "Cleanup finished: {} neutralized, {} failed (run as admin)",
                        summary.removed, summary.failed
                    )
                };
                feed.push_back(FeedItem {
                    time: now_time(),
                    text: msg.clone(),
                    severity: if summary.failed == 0 {
                        Severity::Info
                    } else {
                        Severity::High
                    },
                });
                pending_notice = Some((msg, summary.failed == 0));
                force_persist = true;
            }
            if scan_requested {
                force_persist = true;
            }

            system.refresh_processes_specifics(ProcessesToUpdate::All, true, refresh_kind);
            system.refresh_cpu_usage();
            system.refresh_memory();

            let (gpu_pct, gpu_map, gpu_available) = match gpu.as_ref() {
                Some(g) => {
                    let (total, map) = g.sample();
                    (total, map, true)
                }
                None => (0.0, HashMap::new(), false),
            };

            let mut findings: Vec<Finding> = Vec::new();
            let stamp = now_time();

            let mut processes: Vec<ProcessInfo> = Vec::with_capacity(system.processes().len());
            for (pid, p) in system.processes() {
                let pid_u32 = pid.as_u32();
                let name = p.name().to_string_lossy().to_string();
                let exe = p
                    .exe()
                    .map(|e| e.to_string_lossy().to_string())
                    .unwrap_or_default();
                let cmd = p
                    .cmd()
                    .iter()
                    .map(|a| a.to_string_lossy())
                    .collect::<Vec<_>>()
                    .join(" ");
                // sysinfo reports % of a single core; normalise to Task Manager style 0-100%.
                let cpu = (p.cpu_usage() / cpu_cores).clamp(0.0, 100.0);
                let gpu_use = *gpu_map.get(&pid_u32).unwrap_or(&0.0);

                let (severity, reason) = analyze_process(&name, &exe, &cmd);
                if let Some(sev) = severity {
                    let rule_id = if name.eq_ignore_ascii_case("regasm.exe") {
                        "PROC_LOLBIN_REGMASM"
                    } else if name.eq_ignore_ascii_case("wscript.exe") {
                        "RUNKEY_SCRIPT_PROXY"
                    } else if exe.to_lowercase().contains("\\start menu\\programs\\startup\\updater.exe") {
                        "STARTUP_FAKE_UPDATER"
                    } else {
                        "EXEC_MALICIOUS_PATH"
                    };
                    findings.push(Finding {
                        rule_id: rule_id.to_string(),
                        title: format!("{name} (PID {pid_u32})"),
                        detail: reason.clone(),
                        severity: sev,
                        target: if exe.is_empty() { cmd.clone() } else { exe.clone() },
                        time: stamp.clone(),
                    });
                }

                processes.push(ProcessInfo {
                    pid: pid_u32,
                    ppid: p.parent().map(|x| x.as_u32()),
                    name,
                    exe,
                    cmd,
                    cpu,
                    gpu: gpu_use,
                    memory: p.memory(),
                    suspicious: severity.is_some(),
                    reason,
                    severity,
                });
            }

            processes.sort_by(|a, b| {
                b.suspicious
                    .cmp(&a.suspicious)
                    .then_with(|| b.cpu.partial_cmp(&a.cpu).unwrap_or(std::cmp::Ordering::Equal))
                    .then_with(|| b.memory.cmp(&a.memory))
            });
            let total_proc_count = processes.len();
            processes.truncate(MAX_PROCESS_ROWS);

            let name_by_pid: HashMap<u32, String> = processes
                .iter()
                .map(|p| (p.pid, p.name.clone()))
                .collect();

            let mut connections = collect_tcp_connections(&name_by_pid);
            connections.sort_by(|a, b| {
                b.suspicious
                    .cmp(&a.suspicious)
                    .then_with(|| a.name.cmp(&b.name))
                    .then_with(|| a.remote.cmp(&b.remote))
            });
            let total_conn_count = connections.len();

            for c in &connections {
                if c.suspicious {
                    findings.push(Finding {
                        rule_id: "NET_C2_BLOCKLIST".to_string(),
                        title: format!("C2 connection -> {}", c.remote),
                        detail: format!("{} (PID {}) connected to known C2 {}", c.name, c.pid, C2_IP),
                        severity: Severity::Critical,
                        target: format!("{} -> {}", c.name, c.remote),
                        time: stamp.clone(),
                    });
                }
            }

            if tick % 5 == 0 || force_persist {
                persistence_cache = collect_persistence(&mut findings, &stamp);
            } else {
                // Keep persistence findings visible between full sweeps.
                for item in &persistence_cache {
                    if item.suspicious {
                        findings.push(Finding {
                            rule_id: "PERSIST_KNOWN_IOC".to_string(),
                            title: format!("{}: {}", item.kind, item.name),
                            detail: format!("{} ({})", item.reason, item.command),
                            severity: Severity::High,
                            target: item.command.clone(),
                            time: stamp.clone(),
                        });
                    }
                }
            }

            // Feed: detect new / cleared findings
            let current_keys: HashSet<String> = findings
                .iter()
                .map(|f| format!("{}|{}", f.rule_id, f.target))
                .collect();
            for f in &findings {
                let key = format!("{}|{}", f.rule_id, f.target);
                if !last_keys.contains(&key) {
                    feed.push_back(FeedItem {
                        time: stamp.clone(),
                        text: format!("[{}] {}", f.severity.label(), f.title),
                        severity: f.severity,
                    });
                }
            }
            for old in &last_keys {
                if !current_keys.contains(old) {
                    let title = old.split('|').nth(1).unwrap_or(old);
                    feed.push_back(FeedItem {
                        time: stamp.clone(),
                        text: format!("CLEARED: {title}"),
                        severity: Severity::Info,
                    });
                }
            }
            while feed.len() > 80 {
                feed.pop_front();
            }
            if scan_requested {
                let summary = if findings.is_empty() {
                    "Manual scan complete: 0 findings - system clean".to_string()
                } else {
                    format!(
                        "Manual scan complete: {} finding(s) need attention",
                        findings.len()
                    )
                };
                feed.push_back(FeedItem {
                    time: now_time(),
                    text: summary.clone(),
                    severity: if findings.is_empty() {
                        Severity::Info
                    } else {
                        Severity::High
                    },
                });
                if pending_notice.is_none() {
                    pending_notice = Some((summary, findings.is_empty()));
                }
            }
            if let Some((text, ok)) = pending_notice.take() {
                notice_seq += 1;
                notice = Some(Notice {
                    seq: notice_seq,
                    text,
                    ok,
                });
            }
            last_keys = current_keys;

            let cpu_pct = system.global_cpu_usage();
            push_history(&mut cpu_history, cpu_pct);
            push_history(&mut gpu_history, gpu_pct);

            let snapshot = Snapshot {
                updated: stamp,
                cpu_pct,
                gpu_pct,
                ram_used: system.used_memory(),
                ram_total: system.total_memory(),
                process_count: total_proc_count,
                connection_count: total_conn_count,
                persistence_count: persistence_cache.len(),
                scan_count: tick + 1,
                processes,
                connections,
                persistence: persistence_cache.clone(),
                findings,
                feed: feed.iter().cloned().collect(),
                cpu_history: cpu_history.clone(),
                gpu_history: gpu_history.clone(),
                gpu_available,
                last_error: None,
                notice: notice.clone(),
                cleanup_running: false,
            };

            if let Ok(mut guard) = shared.lock() {
                *guard = snapshot;
            }
            ctx.request_repaint();
            tick += 1;

            // Wait up to one second for the next tick; wake early if the UI
            // sends ScanNow / Cleanup.
            if let Ok(a) = actions.recv_timeout(Duration::from_secs(1)) {
                pending_actions.push(a);
                while let Ok(a) = actions.try_recv() {
                    pending_actions.push(a);
                }
                ctx.request_repaint();
            }
        }
    });
}

// ---------------------------------------------------------------------------
// Active cleanup (targeted IOCs only)
// ---------------------------------------------------------------------------
struct CleanupSummary {
    removed: usize,
    failed: usize,
}

fn run_cleanup(
    system: &mut System,
    feed: &mut VecDeque<FeedItem>,
    stamp: &str,
    refresh_kind: ProcessRefreshKind,
) -> CleanupSummary {
    let mut summary = CleanupSummary {
        removed: 0,
        failed: 0,
    };

    // 1. Terminate processes matching malicious rules.
    system.refresh_processes_specifics(ProcessesToUpdate::All, true, refresh_kind);
    let mut to_kill: Vec<(u32, String)> = Vec::new();
    for (pid, p) in system.processes() {
        let name = p.name().to_string_lossy().to_string();
        let exe = p
            .exe()
            .map(|e| e.to_string_lossy().to_string())
            .unwrap_or_default();
        let cmd = p
            .cmd()
            .iter()
            .map(|a| a.to_string_lossy())
            .collect::<Vec<_>>()
            .join(" ");
        let pid_u32 = pid.as_u32();
        if pid_u32 == std::process::id() {
            continue;
        }
        let (severity, _) = analyze_process(&name, &exe, &cmd);
        if severity.is_some() {
            to_kill.push((pid_u32, name));
        }
    }
    for (pid, name) in to_kill {
        let key = sysinfo::Pid::from_u32(pid);
        let killed = system
            .process(key)
            .map(|p| p.kill())
            .unwrap_or(false);
        if killed {
            summary.removed += 1;
            feed.push_back(FeedItem {
                time: stamp.to_string(),
                text: format!("CLEANUP: terminated {name} (PID {pid})"),
                severity: Severity::High,
            });
        } else {
            summary.failed += 1;
            feed.push_back(FeedItem {
                time: stamp.to_string(),
                text: format!("CLEANUP FAILED: could not terminate {name} (PID {pid})"),
                severity: Severity::Critical,
            });
        }
    }

    // 2. Remove suspicious Run / RunOnce registry values.
    let run_locations: [(&str, &str); 6] = [
        ("HKCU", "Software\\Microsoft\\Windows\\CurrentVersion\\Run"),
        ("HKCU", "Software\\Microsoft\\Windows\\CurrentVersion\\RunOnce"),
        ("HKLM", "Software\\Microsoft\\Windows\\CurrentVersion\\Run"),
        ("HKLM", "Software\\Microsoft\\Windows\\CurrentVersion\\RunOnce"),
        ("HKLM", "Software\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Run"),
        ("HKLM", "Software\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\RunOnce"),
    ];
    for (hive, subkey) in run_locations {
        let root = if hive == "HKCU" {
            RegKey::predef(HKEY_CURRENT_USER)
        } else {
            RegKey::predef(HKEY_LOCAL_MACHINE)
        };
        let Ok(key) = root.open_subkey_with_flags(subkey, KEY_READ | KEY_WRITE) else {
            continue;
        };
        let mut targets: Vec<String> = Vec::new();
        for value in key.enum_values().flatten() {
            let (name, reg_val) = value;
            let cmd: String =
                winreg::types::FromRegValue::from_reg_value(&reg_val).unwrap_or_default();
            let (suspicious, _) = persistence_is_suspicious(&name, &cmd);
            if suspicious {
                targets.push(name);
            }
        }
        for name in targets {
            match key.delete_value(&name) {
                Ok(_) => {
                    summary.removed += 1;
                    feed.push_back(FeedItem {
                        time: stamp.to_string(),
                        text: format!("CLEANUP: removed Run value '{name}' ({hive})"),
                        severity: Severity::High,
                    });
                }
                Err(e) => {
                    summary.failed += 1;
                    feed.push_back(FeedItem {
                        time: stamp.to_string(),
                        text: format!("CLEANUP FAILED: Run value '{name}' ({hive}): {e}"),
                        severity: Severity::Critical,
                    });
                }
            }
        }
    }

    // 3. Remove suspicious files from Startup folders.
    let startup_dirs = [
        std::env::var("APPDATA")
            .map(|p| format!("{p}\\Microsoft\\Windows\\Start Menu\\Programs\\Startup"))
            .unwrap_or_default(),
        std::env::var("PROGRAMDATA")
            .map(|p| format!("{p}\\Microsoft\\Windows\\Start Menu\\Programs\\Startup"))
            .unwrap_or_default(),
    ];
    for dir in startup_dirs {
        if dir.is_empty() {
            continue;
        }
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let fname = entry.file_name().to_string_lossy().to_string();
            let lower = fname.to_ascii_lowercase();
            let suspicious = lower == "updater.exe"
                || lower.ends_with(".vbs")
                || lower.ends_with(".scr")
                || lower.ends_with(".hta");
            if !suspicious {
                continue;
            }
            let path = entry.path();
            match std::fs::remove_file(&path) {
                Ok(_) => {
                    summary.removed += 1;
                    feed.push_back(FeedItem {
                        time: stamp.to_string(),
                        text: format!("CLEANUP: removed Startup item '{fname}'"),
                        severity: Severity::High,
                    });
                }
                Err(e) => {
                    summary.failed += 1;
                    feed.push_back(FeedItem {
                        time: stamp.to_string(),
                        text: format!("CLEANUP FAILED: Startup item '{fname}': {e}"),
                        severity: Severity::Critical,
                    });
                }
            }
        }
    }

    // 4. Remove known malicious scheduled task files.
    let tasks_dir = std::env::var("SystemRoot")
        .map(|p| format!("{p}\\System32\\Tasks"))
        .unwrap_or_else(|_| "C:\\Windows\\System32\\Tasks".to_string());
    for task in IOC_TASK_NAMES {
        let path = format!("{tasks_dir}\\{task}");
        if !Path::new(&path).exists() {
            continue;
        }
        match std::fs::remove_file(&path) {
            Ok(_) => {
                summary.removed += 1;
                feed.push_back(FeedItem {
                    time: stamp.to_string(),
                    text: format!("CLEANUP: removed malicious task '{task}'"),
                    severity: Severity::High,
                });
            }
            Err(e) => {
                summary.failed += 1;
                feed.push_back(FeedItem {
                    time: stamp.to_string(),
                    text: format!("CLEANUP FAILED: task '{task}': {e}"),
                    severity: Severity::Critical,
                });
            }
        }
    }

    // 5. Remove known malicious folders on disk.
    let mut ioc_dirs: Vec<String> = Vec::new();
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        ioc_dirs.push(format!("{local}\\ODIx"));
        ioc_dirs.push(format!("{local}\\ODMy"));
        ioc_dirs.push(format!("{local}\\ODI5"));
        ioc_dirs.push(format!("{local}\\Programs\\Common\\OneDriveCloud"));
    }
    if let Ok(pd) = std::env::var("PROGRAMDATA") {
        ioc_dirs.push(format!("{pd}\\DiagnosisSync"));
    }
    for d in ioc_dirs {
        if !Path::new(&d).exists() {
            continue;
        }
        match std::fs::remove_dir_all(&d) {
            Ok(_) => {
                summary.removed += 1;
                feed.push_back(FeedItem {
                    time: stamp.to_string(),
                    text: format!("CLEANUP: removed malware folder {d}"),
                    severity: Severity::High,
                });
            }
            Err(e) => {
                summary.failed += 1;
                feed.push_back(FeedItem {
                    time: stamp.to_string(),
                    text: format!("CLEANUP FAILED: folder {d}: {e}"),
                    severity: Severity::Critical,
                });
            }
        }
    }

    summary
}

fn push_history(history: &mut VecDeque<f32>, value: f32) {
    history.push_back(value.clamp(0.0, 100.0));
    while history.len() > 60 {
        history.pop_front();
    }
}

fn now_time() -> String {
    chrono::Local::now().format("%H:%M:%S").to_string()
}

fn analyze_process(name: &str, exe: &str, cmd: &str) -> (Option<Severity>, String) {
    let lower_name = name.to_ascii_lowercase();
    let lower_exe = exe.to_ascii_lowercase();
    let lower_cmd = cmd.to_ascii_lowercase();

    if lower_name == "regasm.exe" {
        let legit = lower_cmd.contains(".dll");
        if lower_cmd.contains("#system32") || !legit {
            return (
                Some(Severity::Critical),
                "RegAsm.exe LOLBin execution (#system32 / missing DLL argument)".to_string(),
            );
        }
    }

    for frag in IOC_PATH_FRAGMENTS {
        if lower_exe.contains(frag) || lower_cmd.contains(frag) {
            return (
                Some(Severity::Critical),
                format!("Runs from known malicious directory ({frag})"),
            );
        }
    }

    if lower_name == "wscript.exe" && lower_cmd.contains("validate.vbs") {
        return (
            Some(Severity::High),
            "Windows Script Host running npm-cache validate.vbs".to_string(),
        );
    }

    if lower_exe.ends_with("\\start menu\\programs\\startup\\updater.exe") {
        return (
            Some(Severity::High),
            "Fake Runtime Broker Updater.exe in Startup folder".to_string(),
        );
    }

    (None, String::new())
}

// ---------------------------------------------------------------------------
// Persistence (Run keys, Startup folders, known IOC tasks, IOC folders)
// ---------------------------------------------------------------------------
fn collect_persistence(findings: &mut Vec<Finding>, stamp: &str) -> Vec<PersistenceInfo> {
    let mut items: Vec<PersistenceInfo> = Vec::new();

    let run_locations: [(&str, &str, &str); 4] = [
        ("HKCU", "Software\\Microsoft\\Windows\\CurrentVersion\\Run", "HKCU\\...\\Run"),
        ("HKCU", "Software\\Microsoft\\Windows\\CurrentVersion\\RunOnce", "HKCU\\...\\RunOnce"),
        ("HKLM", "Software\\Microsoft\\Windows\\CurrentVersion\\Run", "HKLM\\...\\Run"),
        ("HKLM", "Software\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Run", "HKLM\\WOW6432Node\\...\\Run"),
    ];

    for (hive, subkey, source) in run_locations {
        let root = if hive == "HKCU" {
            RegKey::predef(HKEY_CURRENT_USER)
        } else {
            RegKey::predef(HKEY_LOCAL_MACHINE)
        };
        let Ok(key) = root.open_subkey(subkey) else {
            continue;
        };
        for value in key.enum_values().flatten() {
            let (name, reg_val) = value;
            let cmd: String = winreg::types::FromRegValue::from_reg_value(&reg_val)
                .unwrap_or_default();
            let (suspicious, reason) = persistence_is_suspicious(&name, &cmd);
            items.push(PersistenceInfo {
                kind: "RUN KEY".to_string(),
                name,
                command: cmd,
                source: source.to_string(),
                suspicious,
                reason,
            });
        }
    }

    // Startup folders
    let startup_dirs = [
        std::env::var("APPDATA")
            .map(|p| format!("{p}\\Microsoft\\Windows\\Start Menu\\Programs\\Startup"))
            .unwrap_or_default(),
        std::env::var("PROGRAMDATA")
            .map(|p| format!("{p}\\Microsoft\\Windows\\Start Menu\\Programs\\Startup"))
            .unwrap_or_default(),
    ];
    for dir in startup_dirs {
        if dir.is_empty() {
            continue;
        }
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let fname = entry.file_name().to_string_lossy().to_string();
                if fname.eq_ignore_ascii_case("desktop.ini") || fname.eq_ignore_ascii_case("autorunsdisabled") {
                    continue;
                }
                let lower = fname.to_ascii_lowercase();
                let suspicious = lower == "updater.exe"
                    || lower.ends_with(".vbs")
                    || lower.ends_with(".scr")
                    || lower.ends_with(".hta");
                let reason = if suspicious {
                    "Suspicious executable type in Startup folder".to_string()
                } else {
                    String::new()
                };
                items.push(PersistenceInfo {
                    kind: "STARTUP".to_string(),
                    name: fname,
                    command: entry.path().to_string_lossy().to_string(),
                    source: dir.clone(),
                    suspicious,
                    reason,
                });
            }
        }
    }

    // Known malicious task files
    let tasks_dir = std::env::var("SystemRoot")
        .map(|p| format!("{p}\\System32\\Tasks"))
        .unwrap_or_else(|_| "C:\\Windows\\System32\\Tasks".to_string());
    for task in IOC_TASK_NAMES {
        let path = format!("{tasks_dir}\\{task}");
        if Path::new(&path).exists() {
            items.push(PersistenceInfo {
                kind: "TASK".to_string(),
                name: (*task).to_string(),
                command: path.clone(),
                source: "Scheduled Tasks".to_string(),
                suspicious: true,
                reason: "Known malicious masquerading scheduled task".to_string(),
            });
            findings.push(Finding {
                rule_id: "TASK_KNOWN_IOC".to_string(),
                title: format!("Malicious task: {task}"),
                detail: "Known masquerading scheduled task is present on disk".to_string(),
                severity: Severity::Critical,
                target: path,
                time: stamp.to_string(),
            });
        }
    }

    // Known malicious folders on disk
    let mut ioc_dirs: Vec<String> = Vec::new();
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        ioc_dirs.push(format!("{local}\\ODIx"));
        ioc_dirs.push(format!("{local}\\ODMy"));
        ioc_dirs.push(format!("{local}\\ODI5"));
        ioc_dirs.push(format!("{local}\\Programs\\Common\\OneDriveCloud"));
    }
    if let Ok(pd) = std::env::var("PROGRAMDATA") {
        ioc_dirs.push(format!("{pd}\\DiagnosisSync"));
    }
    for d in ioc_dirs {
        if Path::new(&d).exists() {
            findings.push(Finding {
                rule_id: "FILE_MALWARE_ARTIFACT".to_string(),
                title: format!("Malware folder present: {d}"),
                detail: "Known malicious folder exists on disk - run cleanup".to_string(),
                severity: Severity::Critical,
                target: d,
                time: stamp.to_string(),
            });
        }
    }

    items.sort_by(|a, b| b.suspicious.cmp(&a.suspicious).then_with(|| a.kind.cmp(&b.kind)));
    items
}

fn persistence_is_suspicious(name: &str, command: &str) -> (bool, String) {
    let lower_name = name.to_ascii_lowercase();
    let lower_cmd = command.to_ascii_lowercase();

    if lower_name == "nodecachevalidator" || lower_cmd.contains("npm-cache\\validate.vbs") {
        return (true, "Runs validate.vbs from npm-cache".to_string());
    }
    for frag in IOC_PATH_FRAGMENTS {
        if lower_cmd.contains(frag) {
            return (true, format!("Launches from known malicious directory ({frag})"));
        }
    }
    if (lower_cmd.contains("wscript") || lower_cmd.contains("cscript") || lower_cmd.contains("mshta"))
        && (lower_cmd.contains("\\temp\\") || lower_cmd.contains("\\appdata\\"))
    {
        return (true, "Script proxy launched from user path".to_string());
    }
    (false, String::new())
}

// ---------------------------------------------------------------------------
// Network: GetExtendedTcpTable (IPv4, owner PID)
// ---------------------------------------------------------------------------
fn collect_tcp_connections(names: &HashMap<u32, String>) -> Vec<ConnectionInfo> {
    let mut out = Vec::new();
    unsafe {
        let mut size: u32 = 0;
        let mut status = GetExtendedTcpTable(
            null_mut(),
            &mut size,
            0,
            AF_INET as u32,
            TCP_TABLE_OWNER_PID_ALL,
            0,
        );
        if status != 122 && status != 0 {
            return out;
        }
        if size == 0 {
            return out;
        }
        let mut buf = vec![0u8; size as usize];
        status = GetExtendedTcpTable(
            buf.as_mut_ptr() as *mut c_void,
            &mut size,
            0,
            AF_INET as u32,
            TCP_TABLE_OWNER_PID_ALL,
            0,
        );
        if status != 0 {
            return out;
        }
        let table = &*(buf.as_ptr() as *const MIB_TCPTABLE_OWNER_PID);
        let count = table.dwNumEntries as usize;
        let rows = std::slice::from_raw_parts(table.table.as_ptr(), count);
        for row in rows {
            let local_ip = Ipv4Addr::from(row.dwLocalAddr.to_ne_bytes());
            let remote_ip = Ipv4Addr::from(row.dwRemoteAddr.to_ne_bytes());
            let local_port = u16::from_be((row.dwLocalPort & 0xFFFF) as u16);
            let remote_port = u16::from_be((row.dwRemotePort & 0xFFFF) as u16);
            let state = tcp_state_name(row.dwState);
            let pid = row.dwOwningPid;
            let name = names
                .get(&pid)
                .cloned()
                .unwrap_or_else(|| "System / Unknown".to_string());
            let remote_str = format!("{remote_ip}:{remote_port}");
            let suspicious = remote_ip.to_string() == C2_IP;
            out.push(ConnectionInfo {
                pid,
                name,
                proto: "TCP",
                local: format!("{local_ip}:{local_port}"),
                remote: if remote_ip.is_unspecified() && remote_port == 0 {
                    "-".to_string()
                } else {
                    remote_str
                },
                state,
                suspicious,
            });
        }
    }
    out
}

fn tcp_state_name(state: u32) -> String {
    match state {
        1 => "CLOSED",
        2 => "LISTEN",
        3 => "SYN_SENT",
        4 => "SYN_RCVD",
        5 => "ESTABLISHED",
        6 => "FIN_WAIT1",
        7 => "FIN_WAIT2",
        8 => "CLOSE_WAIT",
        9 => "CLOSING",
        10 => "LAST_ACK",
        11 => "TIME_WAIT",
        12 => "DELETE_TCB",
        _ => "UNKNOWN",
    }
    .to_string()
}

// ---------------------------------------------------------------------------
// GPU via PDH (GPU Engine(*)\Utilization Percentage)
// ---------------------------------------------------------------------------
struct GpuCollector {
    query: PDH_HQUERY,
    counter: PDH_HCOUNTER,
}

impl GpuCollector {
    fn new() -> Option<Self> {
        unsafe {
            let mut query: PDH_HQUERY = null_mut();
            if PdhOpenQueryW(null(), 0, &mut query) != 0 {
                return None;
            }
            let path_wide: Vec<u16> = "\\GPU Engine(*)\\Utilization Percentage"
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
            let mut counter: PDH_HCOUNTER = null_mut();
            let status = PdhAddEnglishCounterW(query, path_wide.as_ptr(), 0, &mut counter);
            if status != 0 {
                PdhCloseQuery(query);
                return None;
            }
            PdhCollectQueryData(query);
            Some(Self { query, counter })
        }
    }

    fn sample(&self) -> (f32, HashMap<u32, f32>) {
        let mut per_pid: HashMap<u32, f32> = HashMap::new();
        unsafe {
            if PdhCollectQueryData(self.query) != 0 {
                return (0.0, per_pid);
            }
            let mut buf_size: u32 = 0;
            let mut item_count: u32 = 0;
            let status = PdhGetFormattedCounterArrayW(
                self.counter,
                PDH_FMT_DOUBLE,
                &mut buf_size,
                &mut item_count,
                null_mut(),
            );
            if status != PDH_MORE_DATA && status != 0 {
                return (0.0, per_pid);
            }
            if buf_size == 0 || item_count == 0 {
                return (0.0, per_pid);
            }
            let word_count = (buf_size as usize + 7) / 8;
            let mut buf: Vec<u64> = vec![0; word_count];
            let items_ptr = buf.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
            let status = PdhGetFormattedCounterArrayW(
                self.counter,
                PDH_FMT_DOUBLE,
                &mut buf_size,
                &mut item_count,
                items_ptr,
            );
            if status != 0 {
                return (0.0, per_pid);
            }
            let items = std::slice::from_raw_parts(items_ptr, item_count as usize);
            let mut total = 0.0f32;
            for item in items {
                let name = pcwstr_to_string(item.szName);
                let value = item.FmtValue.Anonymous.doubleValue as f32;
                if value <= 0.0 {
                    continue;
                }
                if let Some(pid) = parse_pid_from_instance(&name) {
                    *per_pid.entry(pid).or_insert(0.0) += value;
                }
                total += value;
            }
            for v in per_pid.values_mut() {
                if *v > 100.0 {
                    *v = 100.0;
                }
            }
            (total.clamp(0.0, 100.0), per_pid)
        }
    }
}

impl Drop for GpuCollector {
    fn drop(&mut self) {
        unsafe {
            PdhCloseQuery(self.query);
        }
    }
}

fn pcwstr_to_string(ptr: *const u16) -> String {
    if ptr.is_null() {
        return String::new();
    }
    unsafe {
        let mut len = 0usize;
        while *ptr.add(len) != 0 {
            len += 1;
            if len > 512 {
                break;
            }
        }
        let slice = std::slice::from_raw_parts(ptr, len);
        String::from_utf16_lossy(slice)
    }
}

fn parse_pid_from_instance(name: &str) -> Option<u32> {
    let rest = name.strip_prefix("pid_")?;
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse::<u32>().ok()
}
