use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersistedState {
    pub last_folder: Option<String>,
    pub terminal_height: f32,
    pub word_wrap: bool,
    #[serde(default = "default_true")]
    pub diff_split: bool,
    #[serde(default)]
    pub open_tabs: Vec<String>,
    #[serde(default)]
    pub active_tab_path: Option<String>,
}

impl Default for PersistedState {
    fn default() -> Self {
        Self {
            last_folder: None,
            terminal_height: 220.0,
            word_wrap: true,
            diff_split: true,
            open_tabs: Vec::new(),
            active_tab_path: None,
        }
    }
}

fn state_file_path() -> Option<PathBuf> {
    std::env::var_os("APPDATA")
        .map(|appdata| PathBuf::from(appdata).join("lightcode").join("state.json"))
}

pub fn load() -> PersistedState {
    let Some(path) = state_file_path() else {
        return PersistedState::default();
    };
    let Ok(raw) = std::fs::read_to_string(path) else {
        return PersistedState::default();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

pub fn save(
    last_folder: Option<&Path>,
    terminal_height: f32,
    word_wrap: bool,
    diff_split: bool,
    open_tabs: Vec<String>,
    active_tab_path: Option<String>,
) {
    let Some(path) = state_file_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let state = PersistedState {
        last_folder: last_folder.map(|p| p.to_string_lossy().to_string()),
        terminal_height,
        word_wrap,
        diff_split,
        open_tabs,
        active_tab_path,
    };
    if let Ok(json) = serde_json::to_string_pretty(&state) {
        let _ = std::fs::write(path, json);
    }
}
