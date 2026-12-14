use std::process::Command;

use super::proc::blocking;

#[tauri::command]
pub async fn open_config_dir() -> Result<(), String> {
    blocking(|| {
        let home_dir = dirs::home_dir().ok_or("Failed to get home directory")?;
        let ssh_at_dir = home_dir.join(".ssh-at");

        if !ssh_at_dir.exists() {
            std::fs::create_dir_all(&ssh_at_dir).map_err(|e| e.to_string())?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(&ssh_at_dir, std::fs::Permissions::from_mode(0o700));
            }
        }

        open_path(&ssh_at_dir)
    })
    .await?
}

/// Open a directory in the platform file manager.
pub fn open_path(path: &std::path::Path) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(path)
            .spawn()
            .map_err(|e| format!("Failed to open directory: {}", e))?;
        Ok(())
    }

    #[cfg(target_os = "linux")]
    {
        Command::new("xdg-open")
            .arg(path)
            .spawn()
            .map_err(|e| format!("Failed to open directory: {}", e))?;
        Ok(())
    }

    #[cfg(target_os = "windows")]
    {
        Command::new("explorer")
            .arg(path)
            .spawn()
            .map_err(|e| format!("Failed to open directory: {}", e))?;
        Ok(())
    }

    #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
    {
        let _ = path;
        Err("Opening folders is not supported on this platform".to_string())
    }
}
