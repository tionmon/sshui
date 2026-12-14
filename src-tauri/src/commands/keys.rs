use ssh_at_core::keys::{KeyInfo, KeyType};
use std::path::{Path, PathBuf};

use super::proc::blocking;

fn allowed_key_dirs() -> Result<Vec<PathBuf>, String> {
    let home = dirs::home_dir().ok_or("Failed to get home directory")?;
    let mut dirs = Vec::new();
    for dir in [home.join(".ssh"), home.join(".ssh-at").join("creds")] {
        if let Ok(canon) = std::fs::canonicalize(&dir) {
            dirs.push(canon);
        }
    }
    Ok(dirs)
}

/// Ensure `path` resolves inside `~/.ssh/` or `~/.ssh-at/creds/` to prevent arbitrary file access.
fn ensure_in_key_dir(path: &Path) -> Result<PathBuf, String> {
    let canon = std::fs::canonicalize(path)
        .map_err(|_| format!("Key file not found: {}", path.display()))?;
    let dirs = allowed_key_dirs()?;
    if !dirs.iter().any(|dir| canon.starts_with(dir)) {
        return Err("Access denied: key path must be inside ~/.ssh or ~/.ssh-at/creds".to_string());
    }
    if !canon.is_file() {
        return Err(format!("Path is not a file: {}", path.display()));
    }
    Ok(canon)
}

fn is_valid_key_name(name: &str) -> Result<(), String> {
    if name.is_empty() || name.len() > 100 {
        return Err("Key name must be between 1 and 100 characters".to_string());
    }
    if name == "."
        || name == ".."
        || name.starts_with('.')
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
    {
        return Err("Key name may only contain letters, numbers, '.', '-' and '_'".to_string());
    }
    let stem = name.split('.').next().unwrap_or(name).to_ascii_uppercase();
    const RESERVED: &[&str] = &[
        "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7",
        "COM8", "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
    ];
    if RESERVED.contains(&stem.as_str()) {
        return Err(format!("Key name '{}' is reserved", name));
    }
    Ok(())
}

fn looks_like_private_key(path: &Path) -> bool {
    let Ok(meta) = std::fs::metadata(path) else {
        return false;
    };
    if meta.len() == 0 || meta.len() > 64 * 1024 {
        return false;
    }
    let Ok(content) = std::fs::read_to_string(path) else {
        return false;
    };
    content.lines().any(|line| {
        let t = line.trim();
        t.starts_with("-----BEGIN ") && t.ends_with("PRIVATE KEY-----")
    })
}

#[tauri::command]
pub async fn scan_ssh_keys() -> Result<Vec<KeyInfo>, String> {
    blocking(|| ssh_at_core::keys::scan_keys_sync().map_err(|e| e.to_string())).await?
}

#[tauri::command]
pub async fn get_key_fingerprint(path: String) -> Result<String, String> {
    let checked = blocking(move || ensure_in_key_dir(Path::new(&path))).await??;
    let path_str = checked
        .to_str()
        .ok_or_else(|| "Invalid key path".to_string())?
        .to_string();
    ssh_at_core::keys::get_fingerprint(&path_str)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn generate_ssh_key(
    key_type: KeyType,
    name: String,
    comment: Option<String>,
    passphrase: Option<String>,
    bits: Option<u32>,
) -> Result<(), String> {
    let trimmed = name.trim().to_string();
    is_valid_key_name(&trimmed)?;

    let path_str = blocking(move || {
        let home = dirs::home_dir().ok_or("Failed to get home directory")?;
        let ssh_at = home.join(".ssh-at");
        let creds_dir = ssh_at.join("creds");

        std::fs::create_dir_all(&creds_dir)
            .map_err(|e| format!("Failed to create directory {}: {}", creds_dir.display(), e))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&ssh_at, std::fs::Permissions::from_mode(0o700));
            let _ = std::fs::set_permissions(&creds_dir, std::fs::Permissions::from_mode(0o700));
        }

        let path = creds_dir.join(&trimmed);
        path.to_str()
            .map(str::to_string)
            .ok_or_else(|| "Invalid key path".to_string())
    })
    .await??;

    ssh_at_core::keys::generate_key(
        key_type,
        &path_str,
        comment.as_deref(),
        passphrase.as_deref(),
        bits,
    )
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn delete_ssh_key(path: String) -> Result<(), String> {
    blocking(move || {
        let private_key_path = ensure_in_key_dir(Path::new(&path))?;
        if !looks_like_private_key(&private_key_path) {
            return Err("Refusing to delete a file that is not an SSH private key".to_string());
        }

        std::fs::remove_file(&private_key_path)
            .map_err(|e| format!("Failed to delete private key {}: {}", path, e))?;

        let mut pub_os = private_key_path.as_os_str().to_os_string();
        pub_os.push(".pub");
        let pub_path = PathBuf::from(pub_os);
        if pub_path.is_file() {
            if let Ok(canon_pub) = ensure_in_key_dir(&pub_path) {
                std::fs::remove_file(&canon_pub)
                    .map_err(|e| format!("Failed to delete public key: {}", e))?;
            }
        }

        Ok(())
    })
    .await?
}

#[tauri::command]
pub async fn read_public_key(private_key_path: String) -> Result<String, String> {
    blocking(move || {
        let private_key = ensure_in_key_dir(Path::new(&private_key_path))?;
        let mut pub_os = private_key.as_os_str().to_os_string();
        pub_os.push(".pub");
        let pub_path = ensure_in_key_dir(&PathBuf::from(pub_os))
            .map_err(|_| format!("Public key not found: {}.pub", private_key_path))?;

        std::fs::read_to_string(&pub_path)
            .map_err(|e| format!("Failed to read public key: {}", e))
    })
    .await?
}
