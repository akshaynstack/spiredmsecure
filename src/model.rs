use std::collections::VecDeque;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
    Overview,
    Processes,
    Network,
    Persistence,
    Logs,
}

impl Tab {
    pub const ALL: [Tab; 5] = [
        Tab::Overview,
        Tab::Processes,
        Tab::Network,
        Tab::Persistence,
        Tab::Logs,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Tab::Overview => "OVERVIEW",
            Tab::Processes => "PROCESSES",
            Tab::Network => "NETWORK",
            Tab::Persistence => "PERSISTENCE",
            Tab::Logs => "LOGS",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Severity {
    Critical,
    High,
    Medium,
    Low,
    Info,
}

impl Severity {
    pub fn label(self) -> &'static str {
        match self {
            Severity::Critical => "CRITICAL",
            Severity::High => "HIGH",
            Severity::Medium => "MEDIUM",
            Severity::Low => "LOW",
            Severity::Info => "INFO",
        }
    }

    pub fn weight(self) -> u32 {
        match self {
            Severity::Critical => 40,
            Severity::High => 22,
            Severity::Medium => 8,
            Severity::Low => 2,
            Severity::Info => 0,
        }
    }
}

#[derive(Clone)]
pub struct ProcessInfo {
    pub pid: u32,
    pub ppid: Option<u32>,
    pub name: String,
    pub exe: String,
    pub cmd: String,
    pub cpu: f32,
    pub gpu: f32,
    pub memory: u64,
    pub suspicious: bool,
    pub reason: String,
    pub severity: Option<Severity>,
}

#[derive(Clone)]
pub struct ConnectionInfo {
    pub pid: u32,
    pub name: String,
    pub proto: &'static str,
    pub local: String,
    pub remote: String,
    pub state: String,
    pub suspicious: bool,
}

#[derive(Clone)]
pub struct PersistenceInfo {
    pub kind: String,
    pub name: String,
    pub command: String,
    pub source: String,
    pub suspicious: bool,
    pub reason: String,
}

#[derive(Clone)]
pub struct Finding {
    pub rule_id: String,
    pub title: String,
    pub detail: String,
    pub severity: Severity,
    pub target: String,
    pub time: String,
}

#[derive(Clone)]
pub struct FeedItem {
    pub time: String,
    pub text: String,
    pub severity: Severity,
}

/// User-triggered commands sent from the UI to the telemetry worker.
#[derive(Clone, Copy, Debug)]
pub enum Action {
    ScanNow,
    Cleanup,
}

#[derive(Clone)]
pub struct Notice {
    pub seq: u64,
    pub text: String,
    pub ok: bool,
}

#[derive(Clone)]
pub struct Snapshot {
    pub updated: String,
    pub cpu_pct: f32,
    pub gpu_pct: f32,
    pub ram_used: u64,
    pub ram_total: u64,
    pub process_count: usize,
    pub connection_count: usize,
    pub persistence_count: usize,
    pub scan_count: u64,
    pub processes: Vec<ProcessInfo>,
    pub connections: Vec<ConnectionInfo>,
    pub persistence: Vec<PersistenceInfo>,
    pub findings: Vec<Finding>,
    pub feed: Vec<FeedItem>,
    pub cpu_history: VecDeque<f32>,
    pub gpu_history: VecDeque<f32>,
    pub gpu_available: bool,
    pub last_error: Option<String>,
    pub notice: Option<Notice>,
    pub cleanup_running: bool,
}

impl Default for Snapshot {
    fn default() -> Self {
        Self {
            updated: "--:--:--".to_string(),
            cpu_pct: 0.0,
            gpu_pct: 0.0,
            ram_used: 0,
            ram_total: 0,
            process_count: 0,
            connection_count: 0,
            persistence_count: 0,
            scan_count: 0,
            processes: Vec::new(),
            connections: Vec::new(),
            persistence: Vec::new(),
            findings: Vec::new(),
            feed: Vec::new(),
            cpu_history: VecDeque::new(),
            gpu_history: VecDeque::new(),
            gpu_available: false,
            last_error: None,
            notice: None,
            cleanup_running: false,
        }
    }
}

impl Snapshot {
    pub fn risk_score(&self) -> u32 {
        let score: u32 = self
            .findings
            .iter()
            .map(|f| f.severity.weight())
            .sum();
        score.min(100)
    }

    pub fn critical_count(&self) -> usize {
        self.findings
            .iter()
            .filter(|f| matches!(f.severity, Severity::Critical | Severity::High))
            .count()
    }

    pub fn ram_pct(&self) -> f32 {
        if self.ram_total == 0 {
            0.0
        } else {
            (self.ram_used as f64 / self.ram_total as f64 * 100.0) as f32
        }
    }
}
