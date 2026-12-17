pub mod logs;
pub mod network;
pub mod overview;
pub mod persistence;
pub mod processes;
pub mod sidebar;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ProcFilter {
    All,
    Suspicious,
    Network,
}

pub struct UiState {
    pub proc_search: String,
    pub proc_filter: ProcFilter,
    pub selected_pid: Option<u32>,
    pub net_search: String,
    pub pers_search: String,
    pub pers_only_suspicious: bool,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            proc_search: String::new(),
            proc_filter: ProcFilter::All,
            selected_pid: None,
            net_search: String::new(),
            pers_search: String::new(),
            pers_only_suspicious: false,
        }
    }
}
