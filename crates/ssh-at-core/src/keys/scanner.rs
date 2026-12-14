use super::generator::get_fingerprint;
use super::types::{KeyInfo, KeyType};
use crate::config::load_config_sync;
use anyhow::Result;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// Maximum private key file size we will read during directory scanning (64 KiB).
const MAX_KEY_FILE_BYTES: u64 = 64 * 1024;

/// Scan SSH keys synchronously across `~/.ssh/`, `~/.ssh-at/creds/`, and any `IdentityFile`
/// referenced in `~/.ssh/config`.
pub fn scan_keys_sync() -> Result<Vec<KeyInfo>> {
    scan_keys_sync_impl(None)
}

fn scan_keys_sync_impl(home: Option<&Path>) -> Result<Vec<KeyInfo>> {
    let mut scanned_paths = HashSet::new();
    let mut keys = Vec::new();

    for key in scan_default_keys_sync_impl(home)? {
        if scanned_paths.insert(key.path.clone()) {
            keys.push(key);
        }
    }

    // Best-effort: also pick up IdentityFile paths referenced in ~/.ssh/config
    let cfg = if let Some(h) = home {
        let cfg_path = h.join(".ssh").join("config");
        std::fs::read_to_string(&cfg_path)
            .ok()
            .and_then(|c| crate::config::simple_parser::parse_ssh_config(&c).ok())
    } else {
        load_config_sync().ok()
    };

    if let Some(config) = cfg {
        for host in &config.hosts {
            let iter = host
                .identity_file
                .iter()
                .chain(host.extra_identity_files.iter());
            for id_path in iter {
                let path = expand_tilde_path_impl(id_path, home);
                if scanned_paths.insert(path.clone()) && path.is_file() {
                    if let Ok(key_info) = scan_key_file_sync(&path) {
                        keys.push(key_info);
                    }
                }
            }
        }
    }

    keys.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(keys)
}

/// Scan SSH keys asynchronously (includes fingerprints via `ssh-keygen`).
pub async fn scan_keys() -> Result<Vec<KeyInfo>> {
    scan_keys_impl(None).await
}

async fn scan_keys_impl(home: Option<&Path>) -> Result<Vec<KeyInfo>> {
    let home_owned = home.map(|h| h.to_path_buf());
    let mut keys = tokio::task::spawn_blocking(move || scan_keys_sync_impl(home_owned.as_deref()))
        .await
        .map_err(|e| anyhow::anyhow!("Join error: {}", e))??;

    for key in &mut keys {
        if let Some(path_str) = key.path.to_str() {
            key.fingerprint = get_fingerprint(path_str).await.ok();
        }
    }

    Ok(keys)
}

fn should_skip_candidate(path: &Path) -> bool {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return true;
    };
    if !meta.file_type().is_file() || meta.len() == 0 || meta.len() > MAX_KEY_FILE_BYTES {
        return true;
    }

    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return true;
    };
    let lower = name.to_ascii_lowercase();
    if lower.starts_with("known_hosts")
        || lower.starts_with("authorized_keys")
        || lower == "config"
        || lower.starts_with("config.")
        || lower.ends_with(".pub")
        || lower.ends_with(".bak")
        || lower.ends_with(".tmp")
        || lower.ends_with(".log")
        || lower.ends_with(".json")
    {
        return true;
    }

    false
}

/// Scan a single key file and extract metadata (synchronous version).
fn scan_key_file_sync(path: &Path) -> Result<KeyInfo> {
    let meta = std::fs::metadata(path)?;
    if !meta.is_file() || meta.len() > MAX_KEY_FILE_BYTES {
        anyhow::bail!("Not a valid private key file");
    }

    let content = std::fs::read_to_string(path)?;
    if !is_private_key(&content) {
        anyhow::bail!("Not a valid private key file");
    }

    let (key_type, is_encrypted) = inspect_private_key(&content);
    let created = format_file_time(&meta);

    Ok(KeyInfo {
        path: path.to_path_buf(),
        key_type,
        fingerprint: None,
        comment: read_pub_comment(path),
        size: None,
        created,
        is_encrypted,
    })
}

fn read_pub_comment(private_key_path: &Path) -> Option<String> {
    let pub_path = PathBuf::from(format!("{}.pub", private_key_path.display()));
    let content = std::fs::read_to_string(pub_path).ok()?;
    let line = content.lines().next()?.trim();
    let mut parts = line.splitn(3, char::is_whitespace);
    let _algo = parts.next()?;
    let _blob = parts.next()?;
    let comment = parts.next()?.trim();
    if comment.is_empty() {
        None
    } else {
        Some(comment.to_string())
    }
}

/// Scan default SSH key locations (`~/.ssh/` and `~/.ssh-at/creds/`).
fn scan_default_keys_sync_impl(home: Option<&Path>) -> Result<Vec<KeyInfo>> {
    let mut keys = Vec::new();

    for dir in [get_ssh_dir_impl(home), get_ssh_at_dir_impl(home)]
        .into_iter()
        .flatten()
    {
        if !dir.is_dir() {
            continue;
        }

        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };

        for entry in entries.flatten() {
            let path = entry.path();
            if should_skip_candidate(&path) {
                continue;
            }
            if let Ok(key_info) = scan_key_file_sync(&path) {
                keys.push(key_info);
            }
        }
    }

    Ok(keys)
}

/// Expand `~/` or `~\` to actual home directory path.
fn expand_tilde_path(path: &Path) -> PathBuf {
    expand_tilde_path_impl(path, None)
}

fn expand_tilde_path_impl(path: &Path, home: Option<&Path>) -> PathBuf {
    if let Some(path_str) = path.to_str() {
        if let Some(stripped) = path_str
            .strip_prefix("~/")
            .or_else(|| path_str.strip_prefix("~\\"))
        {
            let home_dir = home.map(|h| h.to_path_buf()).or_else(dirs::home_dir);
            if let Some(h) = home_dir {
                return h.join(stripped);
            }
        }
    }
    path.to_path_buf()
}

fn get_ssh_dir_impl(home: Option<&Path>) -> Option<PathBuf> {
    home.map(|h| h.join(".ssh"))
        .or_else(|| dirs::home_dir().map(|h| h.join(".ssh")))
}

fn get_ssh_at_dir_impl(home: Option<&Path>) -> Option<PathBuf> {
    home.map(|h| h.join(".ssh-at").join("creds"))
        .or_else(|| dirs::home_dir().map(|h| h.join(".ssh-at").join("creds")))
}

fn is_private_key(content: &str) -> bool {
    content.lines().any(|line| {
        let t = line.trim();
        t.starts_with("-----BEGIN ") && t.ends_with("PRIVATE KEY-----")
    })
}

/// Inspect both legacy PEM private keys and modern OpenSSH (`openssh-key-v1`) binary format
/// to extract the true key algorithm and encryption status.
fn inspect_private_key(content: &str) -> (KeyType, bool) {
    if content.contains("-----BEGIN OPENSSH PRIVATE KEY-----") {
        if let Some((ty, enc)) = parse_openssh_private_key(content) {
            return (ty, enc);
        }
        return (KeyType::Unknown, false);
    }

    let is_encrypted = content.contains("-----BEGIN ENCRYPTED PRIVATE KEY-----")
        || content.contains("Proc-Type: 4,ENCRYPTED");

    let key_type = if content.contains("-----BEGIN RSA PRIVATE KEY-----") {
        KeyType::RSA
    } else if content.contains("-----BEGIN EC PRIVATE KEY-----") {
        KeyType::ECDSA
    } else if content.contains("-----BEGIN DSA PRIVATE KEY-----") {
        KeyType::DSA
    } else {
        KeyType::Unknown
    };

    (key_type, is_encrypted)
}

#[cfg(test)]
fn detect_key_type(content: &str) -> KeyType {
    inspect_private_key(content).0
}

/// Minimal standard Base64 decoder (ignores ASCII whitespace) for OpenSSH key headers.
fn decode_base64(input: &str) -> Option<Vec<u8>> {
    fn val(b: u8) -> Option<u8> {
        match b {
            b'A'..=b'Z' => Some(b - b'A'),
            b'a'..=b'z' => Some(b - b'a' + 26),
            b'0'..=b'9' => Some(b - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }

    let bytes: Vec<u8> = input
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    if bytes.is_empty() || !bytes.len().is_multiple_of(4) {
        return None;
    }

    let mut out = Vec::with_capacity(bytes.len() / 4 * 3);
    for chunk in bytes.as_chunks::<4>().0 {
        let a = val(chunk[0])?;
        let b = val(chunk[1])?;
        out.push((a << 2) | (b >> 4));
        if chunk[2] != b'=' {
            let c = val(chunk[2])?;
            out.push((b << 4) | (c >> 2));
            if chunk[3] != b'=' {
                let d = val(chunk[3])?;
                out.push((c << 6) | d);
            }
        }
    }
    Some(out)
}

fn read_ssh_string<'a>(buf: &'a [u8], pos: &mut usize) -> Option<&'a [u8]> {
    let len_bytes: [u8; 4] = buf.get(*pos..*pos + 4)?.try_into().ok()?;
    let len = u32::from_be_bytes(len_bytes) as usize;
    *pos += 4;
    let slice = buf.get(*pos..*pos + len)?;
    *pos += len;
    Some(slice)
}

fn parse_openssh_private_key(content: &str) -> Option<(KeyType, bool)> {
    let mut b64 = String::new();
    let mut inside = false;
    for line in content.lines() {
        let t = line.trim();
        if t == "-----BEGIN OPENSSH PRIVATE KEY-----" {
            inside = true;
            continue;
        }
        if t == "-----END OPENSSH PRIVATE KEY-----" {
            break;
        }
        if inside {
            b64.push_str(t);
        }
    }

    let data = decode_base64(&b64)?;
    const MAGIC: &[u8] = b"openssh-key-v1\0";
    if !data.starts_with(MAGIC) {
        return None;
    }

    let mut pos = MAGIC.len();
    let ciphername = std::str::from_utf8(read_ssh_string(&data, &mut pos)?).ok()?;
    let is_encrypted = ciphername != "none";

    // kdfname, kdfoptions
    let _kdfname = read_ssh_string(&data, &mut pos)?;
    let _kdfoptions = read_ssh_string(&data, &mut pos)?;

    let num_keys_bytes: [u8; 4] = data.get(pos..pos + 4)?.try_into().ok()?;
    let num_keys = u32::from_be_bytes(num_keys_bytes);
    pos += 4;
    if num_keys == 0 {
        return Some((KeyType::Unknown, is_encrypted));
    }

    let pub_blob = read_ssh_string(&data, &mut pos)?;
    let mut pub_pos = 0;
    let algo = std::str::from_utf8(read_ssh_string(pub_blob, &mut pub_pos)?).ok()?;
    let key_type = if algo == "ssh-ed25519" || algo.starts_with("sk-ssh-ed25519") {
        KeyType::Ed25519
    } else if algo == "ssh-rsa" || algo.starts_with("rsa-sha2-") {
        KeyType::RSA
    } else if algo.starts_with("ecdsa-sha2-") || algo.starts_with("sk-ecdsa-sha2-") {
        KeyType::ECDSA
    } else if algo == "ssh-dss" {
        KeyType::DSA
    } else {
        KeyType::Unknown
    };

    Some((key_type, is_encrypted))
}

fn format_file_time(metadata: &std::fs::Metadata) -> Option<String> {
    let time = metadata.created().or_else(|_| metadata.modified()).ok()?;
    let datetime: chrono::DateTime<chrono::Local> = time.into();
    Some(datetime.format("%Y-%m-%d %H:%M:%S").to_string())
}

/// Get all unique key paths referenced in SSH config
pub async fn get_config_key_paths() -> Result<Vec<PathBuf>> {
    let config = crate::config::load_config().await?;
    let mut paths = HashSet::new();

    for host in &config.hosts {
        for identity_file in host
            .identity_file
            .iter()
            .chain(host.extra_identity_files.iter())
        {
            let expanded = expand_tilde_path(identity_file);
            if expanded.exists() {
                paths.insert(expanded);
            }
        }
    }

    Ok(paths.into_iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::generator::generate_key;
    use tempfile::TempDir;

    #[tokio::test]
    async fn test_detect_real_openssh_key_types_and_encryption() {
        let temp_dir = TempDir::new().unwrap();

        // Modern OpenSSH RSA key (plain)
        let rsa_path = temp_dir.path().join("id_rsa_modern");
        generate_key(KeyType::RSA, rsa_path.to_str().unwrap(), None, None, Some(2048))
            .await
            .unwrap();
        let rsa_info = scan_key_file_sync(&rsa_path).unwrap();
        assert_eq!(rsa_info.key_type, KeyType::RSA);
        assert!(!rsa_info.is_encrypted);

        // Modern OpenSSH ECDSA key (encrypted)
        let ecdsa_path = temp_dir.path().join("id_ecdsa_enc");
        generate_key(
            KeyType::ECDSA,
            ecdsa_path.to_str().unwrap(),
            Some("user@host"),
            Some("secret-pass"),
            None,
        )
        .await
        .unwrap();
        let ecdsa_info = scan_key_file_sync(&ecdsa_path).unwrap();
        assert_eq!(ecdsa_info.key_type, KeyType::ECDSA);
        assert!(ecdsa_info.is_encrypted);
        assert_eq!(ecdsa_info.comment.as_deref(), Some("user@host"));

        // Modern OpenSSH Ed25519 key (plain)
        let ed_path = temp_dir.path().join("id_ed");
        generate_key(KeyType::Ed25519, ed_path.to_str().unwrap(), None, None, None)
            .await
            .unwrap();
        let ed_info = scan_key_file_sync(&ed_path).unwrap();
        assert_eq!(ed_info.key_type, KeyType::Ed25519);
        assert!(!ed_info.is_encrypted);
    }

    #[test]
    fn test_scan_combines_config_and_default_dirs() {
        let temp_dir = TempDir::new().unwrap();
        let ssh_dir = temp_dir.path().join(".ssh");
        let creds_dir = temp_dir.path().join(".ssh-at").join("creds");
        std::fs::create_dir_all(&ssh_dir).unwrap();
        std::fs::create_dir_all(&creds_dir).unwrap();

        let rsa_key = "-----BEGIN RSA PRIVATE KEY-----\nMIIEpAIBAAKCAQEA...\n-----END RSA PRIVATE KEY-----";
        let rsa_path = ssh_dir.join("id_rsa");
        std::fs::write(&rsa_path, rsa_key).unwrap();

        let ec_key = "-----BEGIN EC PRIVATE KEY-----\nMHcCAQEEIIGQjmqj...\n-----END EC PRIVATE KEY-----";
        let ec_path = creds_dir.join("work_ec");
        std::fs::write(&ec_path, ec_key).unwrap();

        // Config references only id_rsa; scanner must still find work_ec in ~/.ssh-at/creds/
        let config_content = format!("Host s1\n  IdentityFile {}\n", rsa_path.display());
        std::fs::write(ssh_dir.join("config"), config_content).unwrap();

        let keys = scan_keys_sync_impl(Some(temp_dir.path())).unwrap();
        assert_eq!(keys.len(), 2);
    }

    #[test]
    fn test_expand_tilde_path_both_slashes() {
        let temp_dir = TempDir::new().unwrap();
        assert_eq!(
            expand_tilde_path_impl(Path::new("~/.ssh/id_rsa"), Some(temp_dir.path())),
            temp_dir.path().join(".ssh/id_rsa")
        );
        assert_eq!(
            expand_tilde_path_impl(Path::new("~\\.ssh\\id_rsa"), Some(temp_dir.path())),
            temp_dir.path().join(".ssh\\id_rsa")
        );
    }

    #[test]
    fn test_detect_legacy_pem_keys() {
        assert_eq!(
            detect_key_type("-----BEGIN RSA PRIVATE KEY-----\n...\n-----END RSA PRIVATE KEY-----"),
            KeyType::RSA
        );
        assert_eq!(
            detect_key_type("-----BEGIN EC PRIVATE KEY-----\n...\n-----END EC PRIVATE KEY-----"),
            KeyType::ECDSA
        );
        assert_eq!(
            detect_key_type("-----BEGIN DSA PRIVATE KEY-----\n...\n-----END DSA PRIVATE KEY-----"),
            KeyType::DSA
        );
        assert_eq!(
            detect_key_type("-----BEGIN UNKNOWN KEY-----\n...\n-----END UNKNOWN KEY-----"),
            KeyType::Unknown
        );
        let (_, enc) = inspect_private_key(
            "-----BEGIN RSA PRIVATE KEY-----\nProc-Type: 4,ENCRYPTED\n...\n-----END RSA PRIVATE KEY-----",
        );
        assert!(enc);
    }

    #[test]
    fn test_scan_keys_nonexistent_directory() {
        let temp_dir = TempDir::new().unwrap();
        let non_existent = temp_dir.path().join("nonexistent");
        let keys = scan_keys_sync_impl(Some(&non_existent)).unwrap();
        assert_eq!(keys.len(), 0);
    }
}
