//! Phone alerts through an ntfy server: the only network use in Lemnos, off unless set up.
//!
//! Sent with the curl that ships with Windows 10 and later and with macOS, so the app needs no
//! TLS library of its own and the web view keeps a CSP with no outside hosts.

use crate::prefs::Ntfy;
use std::io::Write;
use std::process::{Command, Stdio};

/// The JSON ntfy accepts at the server root: topic, title and message.
pub fn payload(n: &Ntfy, title: &str, message: &str) -> String {
    serde_json::json!({ "topic": n.topic, "title": title, "message": message }).to_string()
}

fn curl() -> Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // The system copy, never one found in the working folder.
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
        let mut c = Command::new(
            std::path::Path::new(&root)
                .join("System32")
                .join("curl.exe"),
        );
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW: no console flashes up.
        c
    }
    #[cfg(not(windows))]
    {
        Command::new("/usr/bin/curl")
    }
}

/// Posts one alert and waits up to 10 s. The error is curl's own short message.
pub fn send(n: &Ntfy, title: &str, message: &str) -> Result<(), String> {
    // The server was checked to start with https:// when the settings were saved.
    let mut child = curl()
        .args(["-fsS", "--max-time", "10", "--proto", "=https"])
        .args([
            "-H",
            "Content-Type: application/json",
            "--data-binary",
            "@-",
        ])
        .arg(&n.server)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("couldn't start curl: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(payload(n, title, message).as_bytes())
            .map_err(|e| e.to_string())?;
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        let err = String::from_utf8_lossy(&out.stderr);
        Err(err
            .trim()
            .lines()
            .last()
            .unwrap_or("ntfy didn't accept the alert")
            .to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn payload_carries_only_topic_title_and_message() {
        let n = Ntfy {
            enabled: true,
            server: "https://ntfy.sh".into(),
            topic: "lemnos-abc".into(),
        };
        let v: serde_json::Value =
            serde_json::from_str(&payload(&n, "Approval", "git push \"x\"")).unwrap();
        assert_eq!(
            v,
            serde_json::json!({"topic": "lemnos-abc", "title": "Approval", "message": "git push \"x\""})
        );
    }
}
