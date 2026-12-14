use super::simple_parser::parse_ssh_config;
use super::{HostEntry, SshConfig};
use anyhow::Result;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

static SSH_CONFIG_LOCK: Mutex<()> = Mutex::new(());
static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

/// Resolve ~/.ssh/config without falling back to a relative path in CWD.
fn get_ssh_config_path() -> Result<PathBuf> {
    get_ssh_config_path_with_home(None)
}

fn get_ssh_config_path_with_home(home_override: Option<&Path>) -> Result<PathBuf> {
    let home = home_override
        .map(|h| h.to_path_buf())
        .or_else(dirs::home_dir)
        .ok_or_else(|| anyhow::anyhow!("Cannot determine user home directory"))?;
    Ok(home.join(".ssh").join("config"))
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

fn atomic_write_ssh_config(config_path: &Path, content: &str) -> Result<()> {
    let parent = config_path
        .parent()
        .ok_or_else(|| anyhow::anyhow!("Config path has no parent directory"))?;
    std::fs::create_dir_all(parent)?;
    set_dir_private(parent);

    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let temp_path = parent.join(format!(".config.sshui-{}-{}.tmp", std::process::id(), seq));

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
        std::fs::rename(&temp_path, config_path)?;
        Ok(())
    })();

    if write_res.is_err() {
        let _ = std::fs::remove_file(&temp_path);
    }
    write_res
}

fn load_raw_and_parsed(config_path: &Path) -> Result<(Option<String>, SshConfig)> {
    match std::fs::read_to_string(config_path) {
        Ok(raw) => {
            let parsed = parse_ssh_config(&raw)?;
            Ok((Some(raw), parsed))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok((None, SshConfig::default())),
        Err(e) => Err(anyhow::anyhow!("Failed to read config: {}", e)),
    }
}

/// Load SSH config from ~/.ssh/config (synchronous version)
pub fn load_config_sync() -> Result<SshConfig> {
    let config_path = get_ssh_config_path()?;
    let (_, config) = load_raw_and_parsed(&config_path)?;
    Ok(config)
}

/// Load SSH config from ~/.ssh/config
pub async fn load_config() -> Result<SshConfig> {
    tokio::task::spawn_blocking(load_config_sync)
        .await
        .map_err(|e| anyhow::anyhow!("Join error: {}", e))?
}

fn write_config_locked(
    config_path: &Path,
    previous_raw: Option<&str>,
    config: &SshConfig,
    backup: bool,
) -> Result<()> {
    // Serialize & validate before touching backups or disk
    let serialized = serialize_ssh_config(config)?;

    if backup {
        if let Some(raw) = previous_raw {
            ssh_at_storage::backup::create_backup_sync(raw)?;
        }
    }

    atomic_write_ssh_config(config_path, &serialized)
}

/// Save SSH config to ~/.ssh/config
pub async fn save_config(config: SshConfig) -> Result<()> {
    tokio::task::spawn_blocking(move || {
        let _guard = SSH_CONFIG_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let config_path = get_ssh_config_path()?;
        let previous_raw = match std::fs::read_to_string(&config_path) {
            Ok(raw) => Some(raw),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(anyhow::anyhow!("Failed to read existing config: {}", e)),
        };
        write_config_locked(&config_path, previous_raw.as_deref(), &config, true)
    })
    .await
    .map_err(|e| anyhow::anyhow!("Join error: {}", e))?
}

/// Add a new host entry
pub async fn add_host(entry: HostEntry) -> Result<()> {
    tokio::task::spawn_blocking(move || {
        let _guard = SSH_CONFIG_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let config_path = get_ssh_config_path()?;
        let (previous_raw, mut config) = load_raw_and_parsed(&config_path)?;
        config.hosts.push(entry);
        write_config_locked(&config_path, previous_raw.as_deref(), &config, true)
    })
    .await
    .map_err(|e| anyhow::anyhow!("Join error: {}", e))?
}

/// Update an existing host entry
pub async fn update_host(name: &str, entry: HostEntry) -> Result<()> {
    let name = name.to_string();
    tokio::task::spawn_blocking(move || {
        let _guard = SSH_CONFIG_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let config_path = get_ssh_config_path()?;
        let (previous_raw, mut config) = load_raw_and_parsed(&config_path)?;
        if let Some(pos) = config.hosts.iter().position(|h| h.host == name) {
            config.hosts[pos] = entry;
            write_config_locked(&config_path, previous_raw.as_deref(), &config, true)
        } else {
            anyhow::bail!("Host '{}' not found", name)
        }
    })
    .await
    .map_err(|e| anyhow::anyhow!("Join error: {}", e))?
}

/// Delete a host entry
pub async fn delete_host(name: &str) -> Result<()> {
    let name = name.to_string();
    tokio::task::spawn_blocking(move || {
        let _guard = SSH_CONFIG_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let config_path = get_ssh_config_path()?;
        let (previous_raw, mut config) = load_raw_and_parsed(&config_path)?;
        config.hosts.retain(|h| h.host != name);
        write_config_locked(&config_path, previous_raw.as_deref(), &config, true)
    })
    .await
    .map_err(|e| anyhow::anyhow!("Join error: {}", e))?
}

/// Search hosts by query (matches host, hostname, or user)
pub async fn search_hosts(query: &str) -> Result<Vec<HostEntry>> {
    let query = query.to_string();
    tokio::task::spawn_blocking(move || {
        let config = load_config_sync()?;
        let query_lower = query.to_lowercase();

        let results = config
            .hosts
            .into_iter()
            .filter(|h| {
                h.host.to_lowercase().contains(&query_lower)
                    || h.hostname
                        .as_ref()
                        .is_some_and(|hn| hn.to_lowercase().contains(&query_lower))
                    || h.user
                        .as_ref()
                        .is_some_and(|u| u.to_lowercase().contains(&query_lower))
            })
            .collect();

        Ok(results)
    })
    .await
    .map_err(|e| anyhow::anyhow!("Join error: {}", e))?
}

fn reject_control_chars(field: &str, value: &str) -> Result<()> {
    if value.contains(['\r', '\n', '\0']) {
        anyhow::bail!("Invalid {} value: line breaks and null bytes are not allowed", field);
    }
    Ok(())
}

fn validate_option_key(key: &str) -> Result<()> {
    let trimmed = key.trim();
    if trimmed.is_empty()
        || trimmed.contains(|c: char| c.is_whitespace() || c == '=' || c == '\0')
    {
        anyhow::bail!("Invalid SSH option key: {:?}", key);
    }
    Ok(())
}

fn format_identity_path(path: &Path) -> Result<String> {
    let s = path.display().to_string();
    reject_control_chars("IdentityFile", &s)?;
    if s.contains(char::is_whitespace) && !(s.starts_with('"') && s.ends_with('"')) {
        Ok(format!("\"{}\"", s))
    } else {
        Ok(s)
    }
}

/// Serialize SSH config to string, rejecting newline/control-character injection.
pub fn serialize_ssh_config(config: &SshConfig) -> Result<String> {
    let mut output = String::new();

    for include in &config.includes {
        reject_control_chars("Include", include)?;
        output.push_str(&format!("Include {}\n", include));
    }
    if !config.includes.is_empty() {
        output.push('\n');
    }

    // Write global options deterministically
    let mut global: Vec<_> = config.global_options.iter().collect();
    global.sort_by_key(|(key, _)| key.to_ascii_lowercase());
    for (key, value) in &global {
        validate_option_key(key)?;
        reject_control_chars(key, value)?;
        output.push_str(&format!("{} {}\n", key.trim(), value));
    }
    if !global.is_empty() {
        output.push('\n');
    }

    // Write host entries
    for host in &config.hosts {
        reject_control_chars("Host", &host.host)?;
        if host.host.trim().is_empty() {
            anyhow::bail!("Host pattern cannot be empty");
        }
        output.push_str(&format!("Host {}\n", host.host.trim()));

        if let Some(ref hostname) = host.hostname {
            let trimmed = hostname.trim();
            if !trimmed.is_empty() {
                reject_control_chars("HostName", trimmed)?;
                output.push_str(&format!("  HostName {}\n", trimmed));
            }
        }
        if let Some(ref user) = host.user {
            let trimmed = user.trim();
            if !trimmed.is_empty() {
                reject_control_chars("User", trimmed)?;
                output.push_str(&format!("  User {}\n", trimmed));
            }
        }
        if let Some(port) = host.port {
            output.push_str(&format!("  Port {}\n", port));
        }
        if let Some(ref identity_file) = host.identity_file {
            if !identity_file.as_os_str().is_empty() {
                output.push_str(&format!(
                    "  IdentityFile {}\n",
                    format_identity_path(identity_file)?
                ));
            }
        }
        for extra_id in &host.extra_identity_files {
            if !extra_id.as_os_str().is_empty() {
                output.push_str(&format!(
                    "  IdentityFile {}\n",
                    format_identity_path(extra_id)?
                ));
            }
        }
        if let Some(ref proxy_jump) = host.proxy_jump {
            let trimmed = proxy_jump.trim();
            if !trimmed.is_empty() {
                reject_control_chars("ProxyJump", trimmed)?;
                output.push_str(&format!("  ProxyJump {}\n", trimmed));
            }
        }
        if let Some(ref proxy_command) = host.proxy_command {
            let trimmed = proxy_command.trim();
            if !trimmed.is_empty() {
                reject_control_chars("ProxyCommand", trimmed)?;
                output.push_str(&format!("  ProxyCommand {}\n", trimmed));
            }
        }
        if let Some(forward_agent) = host.forward_agent {
            output.push_str(&format!(
                "  ForwardAgent {}\n",
                if forward_agent { "yes" } else { "no" }
            ));
        }
        if let Some(ref strict) = host.strict_host_key_checking {
            let trimmed = strict.trim();
            if !trimmed.is_empty() {
                reject_control_chars("StrictHostKeyChecking", trimmed)?;
                output.push_str(&format!("  StrictHostKeyChecking {}\n", trimmed));
            }
        }
        if let Some(interval) = host.server_alive_interval {
            output.push_str(&format!("  ServerAliveInterval {}\n", interval));
        }
        if let Some(count) = host.server_alive_count_max {
            output.push_str(&format!("  ServerAliveCountMax {}\n", count));
        }
        if let Some(compression) = host.compression {
            output.push_str(&format!(
                "  Compression {}\n",
                if compression { "yes" } else { "no" }
            ));
        }
        if let Some(attempts) = host.connection_attempts {
            output.push_str(&format!("  ConnectionAttempts {}\n", attempts));
        }
        if let Some(timeout) = host.connect_timeout {
            output.push_str(&format!("  ConnectTimeout {}\n", timeout));
        }
        for local_fwd in &host.local_forward {
            reject_control_chars("LocalForward", local_fwd)?;
            output.push_str(&format!("  LocalForward {}\n", local_fwd));
        }
        for remote_fwd in &host.remote_forward {
            reject_control_chars("RemoteForward", remote_fwd)?;
            output.push_str(&format!("  RemoteForward {}\n", remote_fwd));
        }
        for dynamic_fwd in &host.dynamic_forward {
            reject_control_chars("DynamicForward", dynamic_fwd)?;
            output.push_str(&format!("  DynamicForward {}\n", dynamic_fwd));
        }
        if let Some(ref pubkey_types) = host.pubkey_accepted_key_types {
            let trimmed = pubkey_types.trim();
            if !trimmed.is_empty() {
                reject_control_chars("PubkeyAcceptedKeyTypes", trimmed)?;
                output.push_str(&format!("  PubkeyAcceptedKeyTypes {}\n", trimmed));
            }
        }
        if let Some(ref host_key_algos) = host.host_key_algorithms {
            let trimmed = host_key_algos.trim();
            if !trimmed.is_empty() {
                reject_control_chars("HostKeyAlgorithms", trimmed)?;
                output.push_str(&format!("  HostKeyAlgorithms {}\n", trimmed));
            }
        }

        // Extra options, sorted so repeated saves produce the same file
        let mut extra: Vec<_> = host.extra_options.iter().collect();
        extra.sort_by_key(|(key, _)| key.to_ascii_lowercase());
        for (key, value) in extra {
            validate_option_key(key)?;
            reject_control_chars(key, value)?;
            output.push_str(&format!("  {} {}\n", key.trim(), value));
        }

        output.push('\n');
    }

    for block in &config.preserved_blocks {
        output.push_str(block);
        output.push_str("\n\n");
    }

    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use tempfile::TempDir;

    fn create_test_host(name: &str) -> HostEntry {
        HostEntry {
            host: name.to_string(),
            hostname: Some("example.com".to_string()),
            user: Some("testuser".to_string()),
            port: Some(22),
            ..HostEntry::new(name.to_string())
        }
    }

    fn save_config_to_path(config: &SshConfig, config_path: &Path) -> Result<()> {
        write_config_locked(config_path, None, config, false)
    }

    fn load_config_from_path(config_path: &Path) -> Result<SshConfig> {
        let (_, config) = load_raw_and_parsed(config_path)?;
        Ok(config)
    }

    #[test]
    fn test_serialize_and_parse_roundtrip() {
        let mut config = SshConfig {
            hosts: vec![create_test_host("server1"), create_test_host("server2")],
            global_options: HashMap::new(),
            includes: vec!["config.d/*".to_string()],
            preserved_blocks: vec!["Match host *.internal\n  ForwardAgent yes".to_string()],
        };
        config
            .global_options
            .insert("AddKeysToAgent".to_string(), "yes".to_string());

        let serialized = serialize_ssh_config(&config).unwrap();
        let parsed = parse_ssh_config(&serialized).unwrap();

        assert_eq!(parsed.hosts.len(), 2);
        assert_eq!(parsed.hosts[0].host, "server1");
        assert_eq!(parsed.hosts[1].host, "server2");
        assert_eq!(
            parsed.global_options.get("AddKeysToAgent"),
            Some(&"yes".to_string())
        );
        assert_eq!(parsed.includes, vec!["config.d/*"]);
        assert_eq!(parsed.preserved_blocks.len(), 1);
    }

    #[test]
    fn test_serialize_rejects_newline_injection() {
        let mut host = create_test_host("evil");
        host.hostname = Some("example.com\n  ProxyCommand sh -c evil".to_string());
        let config = SshConfig {
            hosts: vec![host],
            ..SshConfig::default()
        };
        assert!(serialize_ssh_config(&config).is_err());
    }

    #[test]
    fn test_serialize_quotes_spaced_identity_file() {
        let mut host = create_test_host("spaced");
        host.identity_file = Some(PathBuf::from("/Users/John Doe/.ssh/id_ed25519"));
        let config = SshConfig {
            hosts: vec![host],
            ..SshConfig::default()
        };
        let serialized = serialize_ssh_config(&config).unwrap();
        assert!(serialized.contains("IdentityFile \"/Users/John Doe/.ssh/id_ed25519\"\n"));
        let reparsed = parse_ssh_config(&serialized).unwrap();
        assert_eq!(
            reparsed.hosts[0].identity_file,
            Some(PathBuf::from("/Users/John Doe/.ssh/id_ed25519"))
        );
    }

    #[test]
    fn test_serialize_all_fields() {
        let host = HostEntry {
            host: "full".to_string(),
            hostname: Some("full.com".to_string()),
            user: Some("admin".to_string()),
            port: Some(2222),
            identity_file: Some(PathBuf::from("~/.ssh/id_rsa")),
            extra_identity_files: vec![],
            proxy_jump: Some("bastion".to_string()),
            proxy_command: Some("ssh -W %h:%p bastion".to_string()),
            forward_agent: Some(true),
            strict_host_key_checking: Some("yes".to_string()),
            server_alive_interval: Some(60),
            server_alive_count_max: Some(3),
            compression: Some(false),
            connection_attempts: Some(5),
            connect_timeout: Some(30),
            local_forward: vec![
                "8080 localhost:80".to_string(),
                "8443 localhost:443".to_string(),
            ],
            remote_forward: vec!["9090 localhost:90".to_string()],
            dynamic_forward: vec!["1080".to_string()],
            pubkey_accepted_key_types: None,
            host_key_algorithms: None,
            extra_options: {
                let mut map = HashMap::new();
                map.insert("CustomOption".to_string(), "value".to_string());
                map
            },
        };

        let config = SshConfig {
            hosts: vec![host],
            ..SshConfig::default()
        };

        let serialized = serialize_ssh_config(&config).unwrap();

        assert!(serialized.contains("Host full"));
        assert!(serialized.contains("HostName full.com"));
        assert!(serialized.contains("User admin"));
        assert!(serialized.contains("Port 2222"));
        assert!(serialized.contains("IdentityFile"));
        assert!(serialized.contains("ProxyJump bastion"));
        assert!(serialized.contains("ProxyCommand"));
        assert!(serialized.contains("ForwardAgent yes"));
        assert!(serialized.contains("StrictHostKeyChecking yes"));
        assert!(serialized.contains("ServerAliveInterval 60"));
        assert!(serialized.contains("ServerAliveCountMax 3"));
        assert!(serialized.contains("Compression no"));
        assert!(serialized.contains("ConnectionAttempts 5"));
        assert!(serialized.contains("ConnectTimeout 30"));
        assert!(serialized.contains("LocalForward 8080 localhost:80\n"));
        assert!(serialized.contains("LocalForward 8443 localhost:443\n"));
        assert!(serialized.contains("RemoteForward 9090"));
        assert!(serialized.contains("DynamicForward 1080"));
        assert!(serialized.contains("CustomOption value"));
    }

    #[test]
    fn test_add_update_delete_and_atomic_write_in_tempdir() {
        let temp_dir = TempDir::new().unwrap();
        let config_path = temp_dir.path().join(".ssh").join("config");

        let mut config = SshConfig::default();
        config.hosts.push(create_test_host("server1"));
        config.hosts.push(create_test_host("server2"));
        save_config_to_path(&config, &config_path).unwrap();

        assert!(config_path.exists());
        // No leftover temp files in .ssh/
        let leftovers: Vec<_> = std::fs::read_dir(config_path.parent().unwrap())
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(leftovers.is_empty());

        let mut loaded = load_config_from_path(&config_path).unwrap();
        assert_eq!(loaded.hosts.len(), 2);

        loaded.hosts[0].hostname = Some("updated.com".to_string());
        loaded.hosts.retain(|h| h.host != "server2");
        save_config_to_path(&loaded, &config_path).unwrap();

        let final_cfg = load_config_from_path(&config_path).unwrap();
        assert_eq!(final_cfg.hosts.len(), 1);
        assert_eq!(final_cfg.hosts[0].hostname.as_deref(), Some("updated.com"));
    }

    #[test]
    fn test_load_empty_config() {
        let temp_dir = TempDir::new().unwrap();
        let config_path = temp_dir.path().join(".ssh").join("config");

        let config = load_config_from_path(&config_path).unwrap();
        assert!(config.hosts.is_empty());
        assert!(config.global_options.is_empty());
    }

    #[test]
    fn test_get_ssh_config_path_with_home_override() {
        let temp_dir = TempDir::new().unwrap();
        let config_path = get_ssh_config_path_with_home(Some(temp_dir.path())).unwrap();
        assert_eq!(config_path, temp_dir.path().join(".ssh").join("config"));
    }

    #[test]
    fn test_serialize_empty_config() {
        let serialized = serialize_ssh_config(&SshConfig::default()).unwrap();
        assert_eq!(serialized.trim(), "");
    }
}
