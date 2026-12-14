use anyhow::Result;
use serde::{Deserialize, Serialize};
use sha2::Digest;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupInfo {
    pub id: i64,
    pub timestamp: String,
    pub file_path: String,
    pub config_hash: String,
    pub host_count: i32,
    pub size_bytes: i64,
}

fn default_true() -> bool {
    true
}

fn default_backup_limit() -> u32 {
    10
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct AppSettings {
    #[serde(default = "default_true")]
    pub auto_backup: bool,
    #[serde(default = "default_backup_limit")]
    pub backup_limit: u32,
    #[serde(default = "default_true")]
    pub confirm_delete: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            auto_backup: true,
            backup_limit: 10,
            confirm_delete: true,
        }
    }
}

fn resolve_home(home: Option<&Path>) -> Result<PathBuf> {
    home.map(|h| h.to_path_buf())
        .or_else(dirs::home_dir)
        .ok_or_else(|| anyhow::anyhow!("Cannot determine user home directory"))
}

fn get_backup_dir_impl(home: Option<&Path>) -> Result<PathBuf> {
    Ok(resolve_home(home)?.join(".ssh-at").join("backups"))
}

/// Deterministic 52-bit positive ID derived from the backup filename stem
/// (fits safely in JS IEEE-754 number without colliding on same-second mtime).
fn backup_id_from_stem(stem: &str) -> i64 {
    let digest = sha2::Sha256::digest(stem.as_bytes());
    let mut bytes = [0u8; 8];
    bytes.copy_from_slice(&digest[..8]);
    let raw = u64::from_be_bytes(bytes) & ((1u64 << 52) - 1);
    if raw == 0 { 1 } else { raw as i64 }
}

fn count_hosts(content: &str) -> i32 {
    content
        .lines()
        .filter(|line| {
            let trimmed = line.trim_start();
            if trimmed.len() < 5 {
                return false;
            }
            let bytes = trimmed.as_bytes();
            trimmed[..4].eq_ignore_ascii_case("host")
                && matches!(bytes[4], b' ' | b'\t' | b'=')
        })
        .count() as i32
}

#[cfg(unix)]
fn set_dir_private(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700));
}

#[cfg(not(unix))]
fn set_dir_private(_path: &Path) {}

#[cfg(unix)]
fn set_file_private(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
}

#[cfg(not(unix))]
fn set_file_private(_path: &Path) {}

fn atomic_write_private(target: &Path, content: &str) -> Result<()> {
    let parent = target
        .parent()
        .ok_or_else(|| anyhow::anyhow!("Target path has no parent directory"))?;
    std::fs::create_dir_all(parent)?;
    set_dir_private(parent);

    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let file_name = target
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("config");
    let temp_path = parent.join(format!(
        ".{}.sshui-{}-{}.tmp",
        file_name,
        std::process::id(),
        seq
    ));

    let write_res = (|| -> Result<()> {
        #[cfg(unix)]
        {
            use std::io::Write;
            use std::os::unix::fs::OpenOptionsExt;
            let mut file = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&temp_path)?;
            file.write_all(content.as_bytes())?;
            file.sync_all()?;
        }
        #[cfg(not(unix))]
        {
            use std::io::Write;
            let mut file = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temp_path)?;
            file.write_all(content.as_bytes())?;
            file.sync_all()?;
        }
        set_file_private(&temp_path);
        std::fs::rename(&temp_path, target)?;
        Ok(())
    })();

    if write_res.is_err() {
        let _ = std::fs::remove_file(&temp_path);
    }
    write_res
}

fn load_settings_sync(home: Option<&Path>) -> AppSettings {
    let Ok(home_dir) = resolve_home(home) else {
        return AppSettings::default();
    };
    let settings_path = home_dir.join(".ssh-at").join("settings.json");

    if let Ok(content) = std::fs::read_to_string(&settings_path) {
        if let Ok(settings) = serde_json::from_str::<AppSettings>(&content) {
            return settings;
        }
    }

    AppSettings::default()
}

/// Create a backup of the SSH config synchronously (safe to call from spawn_blocking).
pub fn create_backup_sync(config_content: &str) -> Result<BackupInfo> {
    create_backup_sync_impl(config_content, None)
}

fn create_backup_sync_impl(config_content: &str, home: Option<&Path>) -> Result<BackupInfo> {
    let settings = load_settings_sync(home);

    if !settings.auto_backup {
        return Ok(BackupInfo {
            id: 0,
            timestamp: String::new(),
            file_path: String::new(),
            config_hash: String::new(),
            host_count: 0,
            size_bytes: 0,
        });
    }

    let limit = (settings.backup_limit as usize).max(1);
    create_backup_with_limit_sync_impl(config_content, limit, home)
}

fn create_backup_with_limit_sync_impl(
    config_content: &str,
    limit: usize,
    home: Option<&Path>,
) -> Result<BackupInfo> {
    let backup_dir = get_backup_dir_impl(home)?;
    if let Some(ssh_at_dir) = backup_dir.parent() {
        std::fs::create_dir_all(ssh_at_dir)?;
        set_dir_private(ssh_at_dir);
    }
    std::fs::create_dir_all(&backup_dir)?;
    set_dir_private(&backup_dir);

    let now = chrono::Local::now();
    let base_timestamp = now.format("%Y%m%d_%H%M%S_%3f").to_string();

    // Ensure unique filename even for back-to-back writes within the same millisecond
    let mut timestamp = base_timestamp.clone();
    let mut backup_file = backup_dir.join(format!("{}.config", timestamp));
    let mut suffix = 1u32;
    while backup_file.exists() {
        timestamp = format!("{}_{:03}", base_timestamp, suffix);
        backup_file = backup_dir.join(format!("{}.config", timestamp));
        suffix += 1;
    }

    atomic_write_private(&backup_file, config_content)?;

    let hash = format!("{:x}", sha2::Sha256::digest(config_content.as_bytes()));
    let host_count = count_hosts(config_content);
    let size_bytes = config_content.len() as i64;

    let backup_info = BackupInfo {
        id: backup_id_from_stem(&timestamp),
        timestamp,
        file_path: backup_file.to_string_lossy().to_string(),
        config_hash: hash,
        host_count,
        size_bytes,
    };

    cleanup_old_backups_with_limit_sync_impl(limit.max(1), home)?;

    Ok(backup_info)
}

/// Create a backup of the SSH config
pub async fn create_backup(config_content: &str) -> Result<BackupInfo> {
    let content = config_content.to_string();
    tokio::task::spawn_blocking(move || create_backup_sync(&content))
        .await
        .map_err(|e| anyhow::anyhow!("Task join error: {}", e))?
}

/// Create a backup of the SSH config with custom limit
pub async fn create_backup_with_limit(config_content: &str, limit: usize) -> Result<BackupInfo> {
    let content = config_content.to_string();
    tokio::task::spawn_blocking(move || create_backup_with_limit_sync_impl(&content, limit, None))
        .await
        .map_err(|e| anyhow::anyhow!("Task join error: {}", e))?
}

fn list_backups_sync_impl(home: Option<&Path>) -> Result<Vec<BackupInfo>> {
    let backup_dir = get_backup_dir_impl(home)?;

    if !backup_dir.exists() {
        return Ok(vec![]);
    }

    let mut backups = Vec::new();
    for entry in std::fs::read_dir(&backup_dir)? {
        let entry = entry?;
        let path = entry.path();

        if path.is_file() && path.extension().is_some_and(|ext| ext == "config") {
            if let Ok(content) = std::fs::read_to_string(&path) {
                let metadata = std::fs::metadata(&path)?;
                let timestamp = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("unknown")
                    .to_string();

                let hash = format!("{:x}", sha2::Sha256::digest(content.as_bytes()));
                let host_count = count_hosts(&content);

                backups.push(BackupInfo {
                    id: backup_id_from_stem(&timestamp),
                    timestamp,
                    file_path: path.to_string_lossy().to_string(),
                    config_hash: hash,
                    host_count,
                    size_bytes: metadata.len() as i64,
                });
            }
        }
    }

    backups.sort_by(|a, b| b.timestamp.cmp(&a.timestamp));

    Ok(backups)
}

/// List all backups
pub async fn list_backups() -> Result<Vec<BackupInfo>> {
    tokio::task::spawn_blocking(|| list_backups_sync_impl(None))
        .await
        .map_err(|e| anyhow::anyhow!("Task join error: {}", e))?
}

fn find_backup_path_by_id(backup_id: i64, home: Option<&Path>) -> Result<Option<PathBuf>> {
    let backup_dir = get_backup_dir_impl(home)?;
    if !backup_dir.exists() {
        return Ok(None);
    }

    for entry in std::fs::read_dir(&backup_dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_file() && path.extension().is_some_and(|ext| ext == "config") {
            let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("unknown");
            if backup_id_from_stem(stem) == backup_id {
                return Ok(Some(path));
            }
        }
    }
    Ok(None)
}

fn restore_backup_sync_impl(backup_id: i64, home: Option<&Path>) -> Result<()> {
    let backup_path = find_backup_path_by_id(backup_id, home)?
        .ok_or_else(|| anyhow::anyhow!("Backup not found"))?;

    // Read backup content before creating a new snapshot (cleanup might prune the old file)
    let backup_content = std::fs::read_to_string(&backup_path)?;

    let ssh_dir = resolve_home(home)?.join(".ssh");
    let config_path = ssh_dir.join("config");

    if config_path.exists() {
        let current_content = std::fs::read_to_string(&config_path)?;
        create_backup_sync_impl(&current_content, home)?;
    }

    atomic_write_private(&config_path, &backup_content)?;
    Ok(())
}

/// Restore backup by atomically writing it to ~/.ssh/config
pub async fn restore_backup(backup_id: i64) -> Result<()> {
    tokio::task::spawn_blocking(move || restore_backup_sync_impl(backup_id, None))
        .await
        .map_err(|e| anyhow::anyhow!("Task join error: {}", e))?
}

fn delete_backup_sync_impl(backup_id: i64, home: Option<&Path>) -> Result<()> {
    let backup_path = find_backup_path_by_id(backup_id, home)?
        .ok_or_else(|| anyhow::anyhow!("Backup not found"))?;

    std::fs::remove_file(&backup_path)?;
    Ok(())
}

/// Delete a backup
pub async fn delete_backup(backup_id: i64) -> Result<()> {
    tokio::task::spawn_blocking(move || delete_backup_sync_impl(backup_id, None))
        .await
        .map_err(|e| anyhow::anyhow!("Task join error: {}", e))?
}

/// Clean up old backups using filename sorting only (avoids re-reading and hashing every file).
fn cleanup_old_backups_with_limit_sync_impl(limit: usize, home: Option<&Path>) -> Result<()> {
    let backup_dir = get_backup_dir_impl(home)?;
    if !backup_dir.exists() {
        return Ok(());
    }

    let keep = limit.max(1);
    let mut files: Vec<(String, PathBuf)> = Vec::new();
    for entry in std::fs::read_dir(&backup_dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_file() && path.extension().is_some_and(|ext| ext == "config") {
            let stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or_default()
                .to_string();
            files.push((stem, path));
        }
    }

    if files.len() > keep {
        files.sort_by(|a, b| b.0.cmp(&a.0));
        for (_, path) in files.into_iter().skip(keep) {
            let _ = std::fs::remove_file(path);
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn setup_test_env() -> TempDir {
        let temp_dir = TempDir::new().unwrap();
        let settings_dir = temp_dir.path().join(".ssh-at");
        std::fs::create_dir_all(&settings_dir).unwrap();
        let settings_path = settings_dir.join("settings.json");
        let settings = AppSettings::default();
        std::fs::write(&settings_path, serde_json::to_string(&settings).unwrap()).unwrap();
        temp_dir
    }

    #[test]
    fn test_create_backup() {
        let temp_dir = setup_test_env();
        let config_content = "Host test\n    HostName example.com\n    User admin\n";
        let backup =
            create_backup_with_limit_sync_impl(config_content, 10, Some(temp_dir.path())).unwrap();

        assert_eq!(backup.host_count, 1);
        assert_eq!(backup.size_bytes, config_content.len() as i64);
        assert!(!backup.config_hash.is_empty());
        assert!(PathBuf::from(&backup.file_path).exists());
    }

    #[test]
    fn test_list_backups_empty() {
        let temp_dir = setup_test_env();
        let backups = list_backups_sync_impl(Some(temp_dir.path())).unwrap();
        assert_eq!(backups.len(), 0);
    }

    #[test]
    fn test_same_second_backups_do_not_collide() {
        let temp_dir = setup_test_env();
        let b1 = create_backup_with_limit_sync_impl("Host a\n", 10, Some(temp_dir.path())).unwrap();
        let b2 = create_backup_with_limit_sync_impl("Host b\n", 10, Some(temp_dir.path())).unwrap();

        assert_ne!(b1.file_path, b2.file_path);
        assert_ne!(b1.id, b2.id);
        assert_ne!(b1.config_hash, b2.config_hash);

        let backups = list_backups_sync_impl(Some(temp_dir.path())).unwrap();
        assert_eq!(backups.len(), 2);
    }

    #[test]
    fn test_delete_backup() {
        let temp_dir = setup_test_env();
        let backup =
            create_backup_with_limit_sync_impl("Host test\n", 10, Some(temp_dir.path())).unwrap();

        assert!(PathBuf::from(&backup.file_path).exists());
        delete_backup_sync_impl(backup.id, Some(temp_dir.path())).unwrap();

        let backups_after = list_backups_sync_impl(Some(temp_dir.path())).unwrap();
        assert_eq!(backups_after.len(), 0);
    }

    #[test]
    fn test_restore_backup_creates_ssh_dir_and_snapshots_current() {
        let temp_dir = setup_test_env();
        let original = "Host original\n  HostName original.com\n";
        let backup =
            create_backup_with_limit_sync_impl(original, 10, Some(temp_dir.path())).unwrap();

        // Restore when ~/.ssh/ does not even exist yet
        restore_backup_sync_impl(backup.id, Some(temp_dir.path())).unwrap();
        let config_path = temp_dir.path().join(".ssh").join("config");
        assert_eq!(std::fs::read_to_string(&config_path).unwrap(), original);

        // Modify and restore again -> should snapshot modified config
        std::fs::write(&config_path, "Host modified\n").unwrap();
        restore_backup_sync_impl(backup.id, Some(temp_dir.path())).unwrap();
        assert_eq!(std::fs::read_to_string(&config_path).unwrap(), original);
        assert_eq!(list_backups_sync_impl(Some(temp_dir.path())).unwrap().len(), 2);
    }

    #[test]
    fn test_cleanup_old_backups_respects_limit_and_zero_floor() {
        let temp_dir = setup_test_env();

        for i in 0..15 {
            create_backup_with_limit_sync_impl(
                &format!("Host test{}\n", i),
                10,
                Some(temp_dir.path()),
            )
            .unwrap();
        }
        assert_eq!(list_backups_sync_impl(Some(temp_dir.path())).unwrap().len(), 10);

        // limit = 0 must still retain at least 1 backup
        create_backup_with_limit_sync_impl("Host newest\n", 0, Some(temp_dir.path())).unwrap();
        assert_eq!(list_backups_sync_impl(Some(temp_dir.path())).unwrap().len(), 1);
    }

    #[test]
    fn test_backup_host_count_case_and_equals() {
        let temp_dir = setup_test_env();
        let config = "Host server1\nhost\tserver2\nHOST=server3\nHostName ignore.me\n";
        let backup =
            create_backup_with_limit_sync_impl(config, 10, Some(temp_dir.path())).unwrap();
        assert_eq!(backup.host_count, 3);
    }
}
