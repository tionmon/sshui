use serde::Serialize;
use ssh_at_core::config::{HostEntry, SshConfig};
use std::net::IpAddr;

// Structured validation errors translated by code on the frontend
#[derive(Serialize)]
#[serde(tag = "code", content = "params")]
enum ValidationError {
    HostRequired,
    HostNameRequired,
    HostNameEmpty,
    HostNameInvalidDomain { value: String },
    HostNameTooLong { length: usize },
    HostNameInvalidIp { value: String },
    HostNameConsecutiveDots,
    HostNameLabelTooLong { label: String },
    HostNameLabelInvalidHyphen { label: String },
    HostNameInvalidChar { ch: String, label: String },
    PortInvalid,
    IdentityFileExpandFailed,
    IdentityFileNotExist { path: String },
    ForwardInvalid { kind: String, value: String },
    InvalidControlChars { field: String },
}

impl std::fmt::Display for ValidationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}",
            serde_json::to_string(self).unwrap_or_else(|_| "{}".to_string())
        )
    }
}

impl From<ValidationError> for String {
    fn from(err: ValidationError) -> String {
        serde_json::to_string(&err).unwrap_or_else(|_| "{}".to_string())
    }
}

fn check_no_control_chars(field: &str, value: &str) -> Result<(), ValidationError> {
    if value.contains(['\r', '\n', '\0']) {
        return Err(ValidationError::InvalidControlChars {
            field: field.to_string(),
        });
    }
    Ok(())
}

/// Validate hostname: accepts IPv4/IPv6 (non-unspecified), single-label hostnames
/// (e.g. `localhost`, `bastion`), RFC 1035 domains, and OpenSSH `%` tokens.
fn validate_hostname(hostname: &str) -> Result<(), ValidationError> {
    let trimmed = hostname.trim();

    if trimmed.is_empty() {
        return Err(ValidationError::HostNameEmpty);
    }

    check_no_control_chars("HostName", trimmed)?;

    if trimmed.contains(char::is_whitespace) {
        return Err(ValidationError::HostNameInvalidDomain {
            value: trimmed.to_string(),
        });
    }

    // Try parse as IP address
    if let Ok(ip) = trimmed.parse::<IpAddr>() {
        let unspec = match ip {
            IpAddr::V4(v4) => v4.is_unspecified(),
            IpAddr::V6(v6) => v6.is_unspecified(),
        };
        if unspec {
            return Err(ValidationError::HostNameInvalidIp {
                value: trimmed.to_string(),
            });
        }
        return Ok(());
    }

    // OpenSSH supports tokens like %h / %n in HostName
    if trimmed.contains('%') {
        return Ok(());
    }

    if trimmed.len() > 253 {
        return Err(ValidationError::HostNameTooLong {
            length: trimmed.len(),
        });
    }

    // Validate each label (supports both single-label like `localhost` and multi-label domains)
    for label in trimmed.split('.') {
        if label.is_empty() {
            return Err(ValidationError::HostNameConsecutiveDots);
        }
        if label.len() > 63 {
            return Err(ValidationError::HostNameLabelTooLong {
                label: label.to_string(),
            });
        }
        if label.starts_with('-') || label.ends_with('-') {
            return Err(ValidationError::HostNameLabelInvalidHyphen {
                label: label.to_string(),
            });
        }
        for ch in label.chars() {
            if !ch.is_ascii_alphanumeric() && ch != '-' && ch != '_' {
                return Err(ValidationError::HostNameInvalidChar {
                    ch: ch.to_string(),
                    label: label.to_string(),
                });
            }
        }
    }

    Ok(())
}

fn validate_port(port: u16) -> Result<(), ValidationError> {
    if port == 0 {
        return Err(ValidationError::PortInvalid);
    }
    Ok(())
}

/// IdentityFile is optional so users can add hosts using SSH password auth or default keys/ssh-agent.
/// When specified, expand `~/` or `~\` and verify the file exists.
fn validate_identity_file(
    identity_file: &Option<std::path::PathBuf>,
) -> Result<(), ValidationError> {
    let Some(identity_file) = identity_file.as_ref() else {
        return Ok(());
    };

    let path_str = identity_file.to_string_lossy();
    let trimmed = path_str.trim();

    if trimmed.is_empty() {
        return Ok(());
    }

    check_no_control_chars("IdentityFile", trimmed)?;

    let expanded_path = if let Some(stripped) = trimmed
        .strip_prefix("~/")
        .or_else(|| trimmed.strip_prefix("~\\"))
    {
        if let Some(home) = dirs::home_dir() {
            home.join(stripped)
        } else {
            return Err(ValidationError::IdentityFileExpandFailed);
        }
    } else {
        std::path::PathBuf::from(trimmed)
    };

    if !expanded_path.exists() {
        return Err(ValidationError::IdentityFileNotExist {
            path: trimmed.to_string(),
        });
    }

    Ok(())
}

fn is_socket_path(s: &str) -> bool {
    s.starts_with('/') || s.starts_with('~')
}

fn is_port(s: &str) -> bool {
    s.parse::<u16>().is_ok_and(|p| p > 0)
}

fn is_listen_spec(s: &str) -> bool {
    if is_socket_path(s) || is_port(s) {
        return true;
    }
    match s.rsplit_once(':') {
        Some((bind, port)) => !bind.is_empty() && is_port(port),
        None => false,
    }
}

fn is_destination_spec(s: &str) -> bool {
    if is_socket_path(s) {
        return true;
    }
    match s.rsplit_once(':') {
        Some((host, port)) => !host.is_empty() && is_port(port),
        None => false,
    }
}

fn validate_forward(kind: &str, value: &str) -> Result<(), ValidationError> {
    check_no_control_chars(kind, value)?;
    let parts: Vec<&str> = value.split_whitespace().collect();
    let ok = match (kind, parts.as_slice()) {
        ("DynamicForward", [listen]) => is_listen_spec(listen),
        ("RemoteForward", [listen]) => is_listen_spec(listen),
        ("LocalForward" | "RemoteForward", [listen, dest]) => {
            is_listen_spec(listen) && is_destination_spec(dest)
        }
        _ => false,
    };
    if ok {
        Ok(())
    } else {
        Err(ValidationError::ForwardInvalid {
            kind: kind.to_string(),
            value: value.to_string(),
        })
    }
}

fn is_wildcard_pattern(host: &str) -> bool {
    host.contains('*') || host.contains('?')
}

/// Unified validation for HostEntry.
/// Allows omitting `IdentityFile` (password / ssh-agent / default key auth) and omitting
/// `User` (defaults to current OS username) or `HostName` on wildcard patterns like `Host *`.
fn validate_entry(entry: &HostEntry) -> Result<(), ValidationError> {
    for (kind, values) in [
        ("LocalForward", &entry.local_forward),
        ("RemoteForward", &entry.remote_forward),
        ("DynamicForward", &entry.dynamic_forward),
    ] {
        for value in values {
            validate_forward(kind, value)?;
        }
    }

    if entry.host.trim().is_empty() {
        return Err(ValidationError::HostRequired);
    }
    check_no_control_chars("Host", &entry.host)?;

    if let Some(ref hostname) = entry.hostname {
        if !hostname.trim().is_empty() {
            validate_hostname(hostname)?;
        } else if !is_wildcard_pattern(&entry.host) {
            return Err(ValidationError::HostNameRequired);
        }
    } else if !is_wildcard_pattern(&entry.host) {
        return Err(ValidationError::HostNameRequired);
    }

    if let Some(ref user) = entry.user {
        check_no_control_chars("User", user)?;
    }

    if let Some(port) = entry.port {
        validate_port(port)?;
    }

    validate_identity_file(&entry.identity_file)?;

    for (field, opt) in [
        ("ProxyJump", &entry.proxy_jump),
        ("ProxyCommand", &entry.proxy_command),
        ("StrictHostKeyChecking", &entry.strict_host_key_checking),
        ("PubkeyAcceptedKeyTypes", &entry.pubkey_accepted_key_types),
        ("HostKeyAlgorithms", &entry.host_key_algorithms),
    ] {
        if let Some(v) = opt {
            check_no_control_chars(field, v)?;
        }
    }

    for (k, v) in &entry.extra_options {
        check_no_control_chars("ExtraOptionKey", k)?;
        check_no_control_chars(k, v)?;
    }

    Ok(())
}

#[tauri::command]
pub async fn load_ssh_config() -> Result<SshConfig, String> {
    ssh_at_core::config::load_config()
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn save_ssh_config(config: SshConfig) -> Result<(), String> {
    ssh_at_core::config::save_config(config)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn add_host(entry: HostEntry) -> Result<(), String> {
    validate_entry(&entry)?;

    ssh_at_core::config::add_host(entry)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn update_host(name: String, entry: HostEntry) -> Result<(), String> {
    validate_entry(&entry)?;

    ssh_at_core::config::update_host(&name, entry)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn delete_host(name: String) -> Result<(), String> {
    ssh_at_core::config::delete_host(&name)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn search_hosts(query: String) -> Result<Vec<HostEntry>, String> {
    ssh_at_core::config::search_hosts(&query)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn serialize_ssh_config(config: SshConfig) -> Result<String, String> {
    ssh_at_core::config::serialize_ssh_config(&config).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn parse_ssh_config(content: String) -> Result<SshConfig, String> {
    ssh_at_core::config::simple_parser::parse_ssh_config(&content).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_valid_forwards() {
        for (kind, value) in [
            ("LocalForward", "8080 localhost:80"),
            ("LocalForward", "127.0.0.1:8080 db.internal:5432"),
            ("LocalForward", "[::1]:8080 [2001:db8::1]:443"),
            ("LocalForward", "*:3000 /var/run/app.sock"),
            ("RemoteForward", "9090 localhost:90"),
            ("RemoteForward", "1080"),
            ("DynamicForward", "1080"),
            ("DynamicForward", "127.0.0.1:1080"),
        ] {
            assert!(validate_forward(kind, value).is_ok(), "{kind} {value}");
        }
    }

    #[test]
    fn rejects_invalid_forwards() {
        for (kind, value) in [
            ("LocalForward", "8080:localhost:80"),
            ("LocalForward", "8080"),
            ("LocalForward", "8080 localhost"),
            ("LocalForward", "99999 localhost:80"),
            ("DynamicForward", "1080 localhost:80"),
            ("DynamicForward", "socks"),
            ("RemoteForward", "a b c"),
        ] {
            assert!(validate_forward(kind, value).is_err(), "{kind} {value}");
        }
    }

    #[test]
    fn allows_password_auth_hosts_and_single_label_hostnames() {
        let mut entry = HostEntry::new("localbox".into());
        entry.hostname = Some("localhost".into());
        entry.user = Some("root".into());
        entry.port = Some(22);
        entry.identity_file = None;
        assert!(validate_entry(&entry).is_ok());

        // Wildcard Host * without hostname/user/identity_file
        let wildcard = HostEntry::new("*".into());
        assert!(validate_entry(&wildcard).is_ok());

        // Newline injection is rejected
        let mut evil = HostEntry::new("evil".into());
        evil.hostname = Some("10.0.0.1".into());
        evil.user = Some("root\nProxyCommand sh".into());
        assert!(validate_entry(&evil).is_err());
    }
}
