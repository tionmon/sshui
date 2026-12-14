//! Helpers for running the user's own CLI tools (git, gh, ssh, npm, docker, python).

use std::ffi::OsStr;
use std::io::{Read, Write};
use std::process::{Command, Output, Stdio};
use std::thread;
use std::time::{Duration, Instant};

/// Cap captured stdout/stderr per child process (16 MiB) to prevent OOM on runaway output.
const MAX_CAPTURE_BYTES: u64 = 16 * 1024 * 1024;
const DEFAULT_RUN_TIMEOUT: Duration = Duration::from_secs(15);

/// A command with no console window and no interactive prompts.
pub fn command(program: impl AsRef<OsStr>) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    // Never let a tool wait on a prompt nobody can see
    cmd.env("GIT_TERMINAL_PROMPT", "0")
        .env("GH_PROMPT_DISABLED", "1")
        .env("PIP_NO_INPUT", "1")
        .env("NO_COLOR", "1")
        .stdin(Stdio::null());
    cmd
}

pub fn run(program: impl AsRef<OsStr>, args: &[&str]) -> Option<Output> {
    let mut cmd = command(program);
    cmd.args(args);
    run_with_timeout(cmd, DEFAULT_RUN_TIMEOUT).ok()
}

/// Trimmed stdout, or None when empty.
pub fn stdout_text(output: &Output) -> Option<String> {
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    (!text.is_empty()).then_some(text)
}

/// Last non-empty line of stderr (falling back to stdout), for error messages.
pub fn error_line(output: &Output) -> String {
    let last_line = |bytes: &[u8]| {
        String::from_utf8_lossy(bytes)
            .lines()
            .map(str::trim)
            .rfind(|l| !l.is_empty())
            .map(str::to_string)
    };
    last_line(&output.stderr)
        .or_else(|| last_line(&output.stdout))
        .unwrap_or_else(|| "Command failed".to_string())
}

/// Run with a deadline, killing the process if it overruns. Output pipes are drained on
/// background threads so a chatty process can't block on a full pipe.
pub fn run_with_timeout(cmd: Command, timeout: Duration) -> Result<Output, String> {
    run_with_input(cmd, None, timeout)
}

/// Like `run_with_timeout`, writing `input` to the process's stdin concurrently while
/// draining stdout/stderr so neither direction can deadlock or bypass the timeout.
pub fn run_with_input(
    mut cmd: Command,
    input: Option<&[u8]>,
    timeout: Duration,
) -> Result<Output, String> {
    if input.is_some() {
        cmd.stdin(Stdio::piped());
    }
    let mut child = cmd
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;

    let drain = |pipe: Option<Box<dyn Read + Send>>| {
        thread::spawn(move || {
            let mut buf = Vec::new();
            if let Some(pipe) = pipe {
                let _ = pipe.take(MAX_CAPTURE_BYTES).read_to_end(&mut buf);
            }
            buf
        })
    };
    let stdout = drain(child.stdout.take().map(|p| Box::new(p) as Box<dyn Read + Send>));
    let stderr = drain(child.stderr.take().map(|p| Box::new(p) as Box<dyn Read + Send>));

    // Write stdin on a background thread so a blocked child never freezes the timeout loop
    // and an early exit (BrokenPipe) still lets us reap the child and surface stderr.
    let writer = if let (Some(bytes), Some(mut stdin)) = (input, child.stdin.take()) {
        let data = bytes.to_vec();
        Some(thread::spawn(move || {
            let _ = stdin.write_all(&data);
            // stdin is dropped here so the child receives EOF
        }))
    } else {
        None
    };

    let start = Instant::now();
    let mut poll_ms = 5u64;
    let status = loop {
        match child.try_wait().map_err(|e| e.to_string())? {
            Some(status) => break status,
            None if start.elapsed() > timeout => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("timeout".to_string());
            }
            None => {
                thread::sleep(Duration::from_millis(poll_ms));
                poll_ms = (poll_ms + 5).min(25);
            }
        }
    };

    if let Some(w) = writer {
        let _ = w.join();
    }

    Ok(Output {
        status,
        stdout: stdout.join().unwrap_or_default(),
        stderr: stderr.join().unwrap_or_default(),
    })
}

/// Run blocking work (process spawns, file IO) off the async runtime.
pub async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> T + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| e.to_string())
}

/// Open an `http://` or `https://` URL in the user's default browser.
pub fn open_url(url: &str) -> Result<(), String> {
    let parsed = url::Url::parse(url.trim()).map_err(|_| "Invalid URL".to_string())?;
    if !matches!(parsed.scheme(), "https" | "http") {
        return Err("Only http and https URLs can be opened".to_string());
    }
    let clean = parsed.as_str();

    #[cfg(windows)]
    {
        use std::ptr::null;
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

        let op: Vec<u16> = "open".encode_utf16().chain(Some(0)).collect();
        let target: Vec<u16> = clean.encode_utf16().chain(Some(0)).collect();
        let res = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                op.as_ptr(),
                target.as_ptr(),
                null(),
                null(),
                SW_SHOWNORMAL,
            )
        };
        if (res as isize) <= 32 {
            return Err("Failed to open URL in browser".to_string());
        }
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(clean)
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        Command::new("xdg-open")
            .arg(clean)
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drains_large_output_and_passes_stdin() {
        #[cfg(windows)]
        let cmd = {
            let mut c = command("powershell.exe");
            c.args([
                "-NoProfile",
                "-Command",
                "$input | ForEach-Object { $_ }; 'x' * 200000",
            ]);
            c
        };
        #[cfg(not(windows))]
        let cmd = {
            let mut c = command("sh");
            c.args(["-c", "cat; head -c 200000 /dev/zero | tr '\\0' x"]);
            c
        };
        let out = run_with_input(cmd, Some(b"hello\n"), Duration::from_secs(30)).unwrap();
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(text.contains("hello"));
        assert!(text.len() >= 200_000);
    }

    #[test]
    fn rejects_non_http_urls() {
        assert!(open_url("file:///etc/passwd").is_err());
        assert!(open_url("javascript:alert(1)").is_err());
        assert!(open_url("not a url").is_err());
    }
}
