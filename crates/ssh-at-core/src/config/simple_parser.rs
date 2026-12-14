use super::{HostEntry, SshConfig};
use anyhow::Result;
use std::path::PathBuf;

/// Split an OpenSSH config directive line into `(keyword, value)` while preserving
/// internal whitespace inside `value` and supporting `Key Value`, `Key=Value`, and `Key = Value`.
fn split_directive(trimmed: &str) -> Option<(&str, &str)> {
    let sep_idx = trimmed.find(|c: char| c.is_whitespace() || c == '=')?;
    let key = &trimmed[..sep_idx];
    if key.is_empty() {
        return None;
    }

    let mut rest = trimmed[sep_idx..].trim_start();
    if let Some(after_eq) = rest.strip_prefix('=') {
        rest = after_eq.trim_start();
    }

    let value = rest.trim_end();
    if value.is_empty() {
        return None;
    }

    Some((key, value))
}

fn unquote_path(value: &str) -> &str {
    if value.len() >= 2 && value.starts_with('"') && value.ends_with('"') {
        &value[1..value.len() - 1]
    } else {
        value
    }
}

/// Line-by-line OpenSSH config parser.
///
/// Preserves `Include` directives and `Match` blocks instead of flattening external
/// files or absorbing `Match` clauses into the preceding `Host` entry.
pub fn parse_ssh_config(content: &str) -> Result<SshConfig> {
    let mut config = SshConfig::default();
    let mut current_host: Option<HostEntry> = None;
    let mut current_match: Option<Vec<String>> = None;

    for raw_line in content.lines() {
        let trimmed = raw_line.trim();

        // Preserve lines inside a Match block until the next Host or Match header
        if let Some(ref mut match_lines) = current_match {
            if !trimmed.is_empty() && !trimmed.starts_with('#') {
                if let Some((key, value)) = split_directive(trimmed) {
                    if key.eq_ignore_ascii_case("Host") {
                        let block = current_match.take().unwrap();
                        config.preserved_blocks.push(block.join("\n"));
                        current_host = Some(HostEntry::new(value.to_string()));
                        continue;
                    }
                    if key.eq_ignore_ascii_case("Match") {
                        let block = current_match.take().unwrap();
                        config.preserved_blocks.push(block.join("\n"));
                        current_match = Some(vec![raw_line.trim_end().to_string()]);
                        continue;
                    }
                }
            }
            if !trimmed.is_empty() || !match_lines.is_empty() {
                match_lines.push(raw_line.trim_end().to_string());
            }
            continue;
        }

        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }

        let Some((key, value)) = split_directive(trimmed) else {
            continue;
        };

        if key.eq_ignore_ascii_case("Host") {
            if let Some(host) = current_host.take() {
                config.hosts.push(host);
            }
            current_host = Some(HostEntry::new(value.to_string()));
            continue;
        }

        if key.eq_ignore_ascii_case("Match") {
            if let Some(host) = current_host.take() {
                config.hosts.push(host);
            }
            current_match = Some(vec![raw_line.trim_end().to_string()]);
            continue;
        }

        if key.eq_ignore_ascii_case("Include") {
            if current_host.is_none() {
                config.includes.push(value.to_string());
            } else if let Some(ref mut host) = current_host {
                // Keep conditional Include inside its Host entry
                host.extra_options
                    .insert(key.to_string(), value.to_string());
            }
            continue;
        }

        if let Some(ref mut host) = current_host {
            apply_option_to_host(host, key, value);
        } else {
            config
                .global_options
                .insert(key.to_string(), value.to_string());
        }
    }

    if let Some(host) = current_host {
        config.hosts.push(host);
    }

    if let Some(mut block) = current_match {
        while block.last().is_some_and(|l| l.trim().is_empty()) {
            block.pop();
        }
        if !block.is_empty() {
            config.preserved_blocks.push(block.join("\n"));
        }
    }

    Ok(config)
}

fn apply_option_to_host(host: &mut HostEntry, key: &str, value: &str) {
    match key.to_ascii_lowercase().as_str() {
        "hostname" => host.hostname = Some(value.to_string()),
        "user" => host.user = Some(value.to_string()),
        "port" => host.port = value.parse().ok(),
        "identityfile" => {
            let path = PathBuf::from(unquote_path(value));
            if host.identity_file.is_none() {
                host.identity_file = Some(path);
            } else {
                host.extra_identity_files.push(path);
            }
        }
        "proxyjump" => host.proxy_jump = Some(value.to_string()),
        "proxycommand" => host.proxy_command = Some(value.to_string()),
        "forwardagent" => host.forward_agent = parse_yes_no(value),
        "stricthostkeychecking" => host.strict_host_key_checking = Some(value.to_string()),
        "serveraliveinterval" => host.server_alive_interval = value.parse().ok(),
        "serveralivecountmax" => host.server_alive_count_max = value.parse().ok(),
        "compression" => host.compression = parse_yes_no(value),
        "connectionattempts" => host.connection_attempts = value.parse().ok(),
        "connecttimeout" => host.connect_timeout = value.parse().ok(),
        "localforward" => host.local_forward.push(value.to_string()),
        "remoteforward" => host.remote_forward.push(value.to_string()),
        "dynamicforward" => host.dynamic_forward.push(value.to_string()),
        // PubkeyAcceptedAlgorithms is the OpenSSH 8.5+ name for the same option
        "pubkeyacceptedkeytypes" | "pubkeyacceptedalgorithms" => {
            host.pubkey_accepted_key_types = Some(value.to_string())
        }
        "hostkeyalgorithms" => host.host_key_algorithms = Some(value.to_string()),
        _ => {
            host.extra_options
                .insert(key.to_string(), value.to_string());
        }
    }
}

fn parse_yes_no(value: &str) -> Option<bool> {
    match value.to_ascii_lowercase().as_str() {
        "yes" | "true" => Some(true),
        "no" | "false" => Some(false),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::parse_ssh_config;

    #[test]
    fn keeps_every_forward_line() {
        let config = parse_ssh_config(
            "Host tunnel\n  LocalForward 8080 localhost:80\n  LocalForward 8443 localhost:443\n  DynamicForward 1080\n",
        )
        .unwrap();
        assert_eq!(
            config.hosts[0].local_forward,
            vec!["8080 localhost:80", "8443 localhost:443"]
        );
        assert_eq!(config.hosts[0].dynamic_forward, vec!["1080"]);
    }

    #[test]
    fn maps_pubkey_accepted_algorithms_alias() {
        let config = parse_ssh_config("Host old\n  PubkeyAcceptedAlgorithms +ssh-rsa\n").unwrap();
        assert_eq!(
            config.hosts[0].pubkey_accepted_key_types.as_deref(),
            Some("+ssh-rsa")
        );
        assert!(config.hosts[0].extra_options.is_empty());
    }

    #[test]
    fn parses_key_equals_value_and_quoted_paths() {
        let config = parse_ssh_config(
            "Host=prod\n  HostName=10.0.0.1\n  Port = 2222\n  IdentityFile \"/Users/John Doe/.ssh/id_ed25519\"\n  IdentityFile ~/.ssh/backup_key\n  ProxyCommand ssh  -W %h:%p bastion\n",
        )
        .unwrap();
        assert_eq!(config.hosts.len(), 1);
        let host = &config.hosts[0];
        assert_eq!(host.host, "prod");
        assert_eq!(host.hostname.as_deref(), Some("10.0.0.1"));
        assert_eq!(host.port, Some(2222));
        assert_eq!(
            host.identity_file.as_deref().and_then(|p| p.to_str()),
            Some("/Users/John Doe/.ssh/id_ed25519")
        );
        assert_eq!(host.extra_identity_files.len(), 1);
        assert_eq!(
            host.proxy_command.as_deref(),
            Some("ssh  -W %h:%p bastion")
        );
    }

    #[test]
    fn preserves_include_and_match_blocks() {
        let input = "Include config.d/*\n\nHost web\n  HostName web.internal\n\nMatch host *.corp user admin\n  ForwardAgent yes\n\nHost db\n  HostName db.internal\n";
        let config = parse_ssh_config(input).unwrap();
        assert_eq!(config.includes, vec!["config.d/*"]);
        assert_eq!(config.hosts.len(), 2);
        assert_eq!(config.hosts[0].host, "web");
        assert!(config.hosts[0].extra_options.is_empty());
        assert_eq!(config.hosts[1].host, "db");
        assert_eq!(config.preserved_blocks.len(), 1);
        assert!(config.preserved_blocks[0].contains("Match host *.corp user admin"));
        assert!(config.preserved_blocks[0].contains("ForwardAgent yes"));
    }
}
