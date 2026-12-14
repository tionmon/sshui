pub mod crud;
pub mod simple_parser;

use serde::{Deserialize, Deserializer, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SshConfig {
    pub hosts: Vec<HostEntry>,
    #[serde(default)]
    pub global_options: HashMap<String, String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub includes: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub preserved_blocks: Vec<String>,
}

/// Accepts `null`, a single string (legacy single-value form) or an array of strings.
/// Empty strings are dropped.
fn deserialize_string_list<'de, D>(deserializer: D) -> Result<Vec<String>, D::Error>
where
    D: Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum OneOrMany {
        One(String),
        Many(Vec<String>),
    }

    let values = match Option::<OneOrMany>::deserialize(deserializer)? {
        None => Vec::new(),
        Some(OneOrMany::One(s)) => vec![s],
        Some(OneOrMany::Many(v)) => v,
    };
    Ok(values
        .into_iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect())
}

// Custom deserializer for PathBuf that accepts both String and PathBuf
fn deserialize_pathbuf<'de, D>(deserializer: D) -> Result<Option<PathBuf>, D::Error>
where
    D: Deserializer<'de>,
{
    use serde::de::Error;
    let value: Option<serde_json::Value> = Option::deserialize(deserializer)?;

    match value {
        None => Ok(None),
        Some(serde_json::Value::String(s)) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                Ok(None)
            } else {
                Ok(Some(PathBuf::from(trimmed)))
            }
        }
        Some(v) => Err(D::Error::custom(format!(
            "Expected string for identity_file, got: {:?}",
            v
        ))),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HostEntry {
    pub host: String,
    pub hostname: Option<String>,
    pub user: Option<String>,
    pub port: Option<u16>,
    #[serde(default, deserialize_with = "deserialize_pathbuf")]
    pub identity_file: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extra_identity_files: Vec<PathBuf>,
    pub proxy_jump: Option<String>,
    pub proxy_command: Option<String>,
    pub forward_agent: Option<bool>,
    pub strict_host_key_checking: Option<String>,
    pub server_alive_interval: Option<u32>,
    pub server_alive_count_max: Option<u32>,
    pub compression: Option<bool>,
    pub connection_attempts: Option<u32>,
    pub connect_timeout: Option<u32>,
    // SSH allows several of each forward per host; one entry per config line
    #[serde(default, deserialize_with = "deserialize_string_list")]
    pub local_forward: Vec<String>,
    #[serde(default, deserialize_with = "deserialize_string_list")]
    pub remote_forward: Vec<String>,
    #[serde(default, deserialize_with = "deserialize_string_list")]
    pub dynamic_forward: Vec<String>,
    pub pubkey_accepted_key_types: Option<String>,
    pub host_key_algorithms: Option<String>,
    #[serde(default)]
    pub extra_options: HashMap<String, String>,
}

impl HostEntry {
    pub fn new(host: String) -> Self {
        Self {
            host,
            hostname: None,
            user: None,
            port: None,
            identity_file: None,
            extra_identity_files: Vec::new(),
            proxy_jump: None,
            proxy_command: None,
            forward_agent: None,
            strict_host_key_checking: None,
            server_alive_interval: None,
            server_alive_count_max: None,
            compression: None,
            connection_attempts: None,
            connect_timeout: None,
            local_forward: Vec::new(),
            remote_forward: Vec::new(),
            dynamic_forward: Vec::new(),
            pubkey_accepted_key_types: None,
            host_key_algorithms: None,
            extra_options: HashMap::new(),
        }
    }
}

// Re-export CRUD functions
pub use crud::{
    add_host, delete_host, load_config, load_config_sync, save_config, search_hosts,
    serialize_ssh_config, update_host,
};

#[cfg(test)]
mod tests {
    use super::HostEntry;

    #[test]
    fn forwards_accept_legacy_string_null_and_array() {
        let legacy: HostEntry = serde_json::from_str(
            r#"{"host":"a","local_forward":"8080 localhost:80","remote_forward":null,"dynamic_forward":["1080","  "]}"#,
        )
        .unwrap();
        assert_eq!(legacy.local_forward, vec!["8080 localhost:80"]);
        assert!(legacy.remote_forward.is_empty());
        assert_eq!(legacy.dynamic_forward, vec!["1080"]);

        let minimal: HostEntry = serde_json::from_str(r#"{"host":"b"}"#).unwrap();
        assert!(minimal.local_forward.is_empty());
        assert!(minimal.extra_options.is_empty());
        assert!(minimal.identity_file.is_none());
    }
}
