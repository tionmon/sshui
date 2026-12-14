use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

use super::devtools::write_file;
use super::proc::blocking;

static SETTINGS_LOCK: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    #[serde(default = "default_true")]
    pub auto_backup: bool,
    #[serde(default = "default_backup_limit")]
    pub backup_limit: u32,
    #[serde(default = "default_true")]
    pub confirm_delete: bool,
    /// Show the GitHub page in the sidebar
    #[serde(default = "default_true")]
    pub show_github: bool,
    /// Developer tool pages, off until the user enables them
    #[serde(default)]
    pub show_npm: bool,
    #[serde(default)]
    pub show_docker: bool,
    #[serde(default)]
    pub show_pip: bool,
    /// Proxy profiles page
    #[serde(default = "default_true")]
    pub show_proxy: bool,
    /// Environment variables page (Windows)
    #[serde(default)]
    pub show_env: bool,
    #[serde(default)]
    pub show_rust: bool,
    #[serde(default)]
    pub show_go: bool,
    /// WSL page (Windows)
    #[serde(default)]
    pub show_wsl: bool,
    /// AI coding agents
    #[serde(default)]
    pub show_codex: bool,
    #[serde(default)]
    pub show_claude: bool,
    /// sing-box config editor
    #[serde(default)]
    pub show_singbox: bool,
}

fn default_true() -> bool {
    true
}

fn default_backup_limit() -> u32 {
    10
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            auto_backup: true,
            backup_limit: 10,
            confirm_delete: true,
            show_github: true,
            show_npm: false,
            show_docker: false,
            show_pip: false,
            show_proxy: true,
            show_env: false,
            show_rust: false,
            show_go: false,
            show_wsl: false,
            show_codex: false,
            show_claude: false,
            show_singbox: false,
        }
    }
}

fn settings_path() -> Result<PathBuf, String> {
    let home_dir = dirs::home_dir().ok_or("Failed to get home directory")?;
    Ok(home_dir.join(".ssh-at").join("settings.json"))
}

pub(super) fn load_settings_blocking() -> Result<AppSettings, String> {
    let _guard = SETTINGS_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let path = settings_path()?;
    match fs::read_to_string(&path) {
        Ok(content) => {
            let mut settings: AppSettings = serde_json::from_str(&content)
                .map_err(|e| format!("Failed to parse settings: {}", e))?;
            settings.backup_limit = settings.backup_limit.clamp(1, 50);
            Ok(settings)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(AppSettings::default()),
        Err(e) => Err(format!("Failed to read settings: {}", e)),
    }
}

#[tauri::command]
pub async fn load_settings() -> Result<AppSettings, String> {
    blocking(load_settings_blocking).await?
}

#[tauri::command]
pub async fn save_settings(mut settings: AppSettings) -> Result<(), String> {
    settings.backup_limit = settings.backup_limit.clamp(1, 50);
    blocking(move || {
        let _guard = SETTINGS_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let path = settings_path()?;
        let content = serde_json::to_string_pretty(&settings)
            .map_err(|e| format!("Failed to serialize settings: {}", e))?;
        write_file(&path, &content)
    })
    .await?
}
