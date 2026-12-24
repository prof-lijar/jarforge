use std::{
    env,
    io::{self, Read},
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

const MANIFEST: &str = include_str!("../../../manifests/tools.tsv");
const MAX_OUTPUT: usize = 1024;
const PROBE_TIMEOUT: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, Copy)]
struct Tool {
    id: &'static str,
    command: &'static str,
    arg: &'static str,
    profile: &'static str,
    purpose: &'static str,
}

fn tools() -> Vec<Tool> {
    MANIFEST
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| {
            let fields: Vec<_> = l.split('\t').collect();
            assert_eq!(fields.len(), 5, "invalid built-in manifest");
            Tool {
                id: fields[0],
                command: fields[1],
                arg: fields[2],
                profile: fields[3],
                purpose: fields[4],
            }
        })
        .collect()
}

#[derive(Debug)]
struct Check {
    tool: Tool,
    status: &'static str,
    version: Option<String>,
}

fn supported() -> bool {
    env::consts::OS == "linux" && matches!(env::consts::ARCH, "aarch64" | "x86_64")
}

// Limit captured output and never print environment variables, paths or stderr.
fn capture(mut input: impl Read + Send + 'static) -> mpsc::Receiver<Vec<u8>> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut result = Vec::with_capacity(MAX_OUTPUT);
        let mut buffer = [0u8; 4096];
        // Keep draining until EOF while retaining only a bounded prefix.
        // Closing the pipe after the prefix can SIGPIPE a verbose but healthy
        // version command (e.g. unzip -v on some Linux distributions).
        loop {
            match input.read(&mut buffer) {
                Ok(0) => break,
                Ok(n) => {
                    let keep = n.min(MAX_OUTPUT.saturating_sub(result.len()));
                    result.extend_from_slice(&buffer[..keep]);
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(_) => break,
            }
        }
        let _ = tx.send(result);
    });
    rx
}

fn describe_version(bytes: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(bytes);
    let line: String = text
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())?
        .chars()
        .filter(|c| !c.is_control())
        .take(160)
        .collect();
    // Refuse accidental credential-like output instead of echoing it.
    let lower = line.to_ascii_lowercase();
    if line.is_empty()
        || !line.chars().any(|c| c.is_ascii_digit())
        || [
            "token",
            "secret",
            "password",
            "apikey",
            "api_key",
            "bearer",
            "ghp_",
            "github_pat_",
        ]
        .iter()
        .any(|s| lower.contains(s))
    {
        return None;
    }
    // Only emit the numeric version, never the raw command output.
    line.split_whitespace().find_map(|word| {
        let token = word
            .trim_start_matches('v')
            .trim_start_matches("jq-")
            .trim_matches(|c: char| c == ',' || c == '(' || c == ')');
        let numeric: String = token
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '.')
            .collect();
        let parts: Vec<_> = numeric.split('.').collect();
        if (2..=4).contains(&parts.len())
            && parts
                .iter()
                .all(|p| !p.is_empty() && p.len() <= 6 && p.chars().all(|c| c.is_ascii_digit()))
        {
            Some(numeric)
        } else {
            None
        }
    })
}

fn probe(tool: Tool) -> Check {
    let mut cmd = Command::new(tool.command);
    cmd.arg(tool.arg)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        // Version probes do not need service credentials. Preserve only basic
        // environment needed by ordinary user-local CLI launchers.
        .env_clear()
        .env("LC_ALL", "C")
        .env("NO_COLOR", "1");
    cmd.env("PATH", crate::paths::tool_path());
    for key in [
        "HOME",
        "USER",
        "LOGNAME",
        "SHELL",
        "RUSTUP_HOME",
        "CARGO_HOME",
    ] {
        if let Some(value) = env::var_os(key) {
            cmd.env(key, value);
        }
    }
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            return Check {
                tool,
                status: if e.kind() == io::ErrorKind::NotFound {
                    "missing"
                } else {
                    "error"
                },
                version: None,
            }
        }
    };
    let stdout = capture(child.stdout.take().expect("stdout pipe"));
    let stderr = capture(child.stderr.take().expect("stderr pipe"));
    let deadline = Instant::now() + PROBE_TIMEOUT;
    loop {
        match child.try_wait() {
            Ok(Some(result)) => {
                if !result.success() {
                    return Check {
                        tool,
                        status: "error",
                        version: None,
                    };
                }
                let remaining = || deadline.saturating_duration_since(Instant::now());
                let data = stdout.recv_timeout(remaining()).unwrap_or_default();
                let version = describe_version(&data).or_else(|| {
                    let data = stderr.recv_timeout(remaining()).unwrap_or_default();
                    describe_version(&data)
                });
                return Check {
                    tool,
                    status: "found",
                    version,
                };
            }
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Check {
                    tool,
                    status: "timeout",
                    version: None,
                };
            }
        }
    }
}

pub(crate) fn json_string(value: &str) -> String {
    let mut s = String::from("\"");
    for c in value.chars() {
        match c {
            '"' => s.push_str("\\\""),
            '\\' => s.push_str("\\\\"),
            '\n' => s.push_str("\\n"),
            '\r' => s.push_str("\\r"),
            '\t' => s.push_str("\\t"),
            c if c.is_control() => {
                s.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => s.push(c),
        }
    }
    s.push('"');
    s
}

fn collect_checks() -> Vec<Check> {
    // Parallel checks cap total time near the per-probe timeout.
    thread::scope(|scope| {
        let work: Vec<_> = tools()
            .into_iter()
            .map(|tool| scope.spawn(move || probe(tool)))
            .collect();
        work.into_iter()
            .map(|h| h.join().expect("version worker"))
            .collect::<Vec<_>>()
    })
}

fn ready(checks: &[Check]) -> bool {
    supported()
        && checks
            .iter()
            .all(|c| c.tool.profile != "core" || c.status == "found")
}

fn checks_json(checks: &[Check]) -> String {
    let rows: Vec<_> = checks
        .iter()
        .map(|c| {
            format!(
                "{{\"id\":{},\"command\":{},\"profile\":{},\"status\":{},\"version\":{}}}",
                json_string(c.tool.id),
                json_string(c.tool.command),
                json_string(c.tool.profile),
                json_string(c.status),
                c.version
                    .as_deref()
                    .map(json_string)
                    .unwrap_or_else(|| "null".into())
            )
        })
        .collect();
    format!("{{\"os\":{},\"arch\":{},\"platform_supported\":{},\"core_tools_found\":{},\"auth_checked\":false,\"tools\":[{}]}}",
            json_string(env::consts::OS), json_string(env::consts::ARCH), supported(), ready(checks), rows.join(","))
}

pub fn snapshot_json() -> String {
    checks_json(&collect_checks())
}

pub fn run_doctor(json: bool) -> bool {
    let checks = collect_checks();
    let ready = ready(&checks);
    if json {
        println!("{}", checks_json(&checks));
    } else {
        println!(
            "Jarforge doctor — {} / {}",
            env::consts::OS,
            env::consts::ARCH
        );
        for c in &checks {
            println!(
                "{:<12} {:<8} {:<8} {}",
                c.tool.command,
                c.tool.profile,
                c.status,
                c.version.as_deref().unwrap_or("")
            );
        }
        println!(
            "Core tool inventory: {}. Account authentication not checked.",
            if ready {
                "found"
            } else {
                "incomplete or unsupported platform"
            }
        );
        if !ready {
            println!("Run jarforge plan for the required tools; no changes were made.");
        }
    }
    ready
}

pub fn tool_plan(json: bool) {
    let tools = tools();
    if json {
        let rows: Vec<_> = tools
            .iter()
            .map(|t| {
                format!(
                    "{{\"id\":{},\"command\":{},\"profile\":{},\"purpose\":{}}}",
                    json_string(t.id),
                    json_string(t.command),
                    json_string(t.profile),
                    json_string(t.purpose)
                )
            })
            .collect();
        println!("{{\"os\":{},\"arch\":{},\"platform_supported\":{},\"tools\":[{}],\"installs_tools\":false,\"managed_bundle_available\":true}}",
            json_string(env::consts::OS), json_string(env::consts::ARCH), supported(), rows.join(","));
    } else {
        println!("Jarforge tool plan (read-only; does not install tools)");
        for t in &tools {
            println!("{:<12} {:<8} {}", t.command, t.profile, t.purpose);
        }
        println!("Run scripts/provision-tools.sh --plan for the optional pinned managed bundle. Provider authentication is not checked.");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn manifest_is_unique_and_safe() {
        let all = tools();
        let ids: std::collections::HashSet<_> = all.iter().map(|t| t.id).collect();
        assert_eq!(ids.len(), all.len());
        assert!(all.iter().all(|t| matches!(t.profile, "core" | "optional")));
        assert!(all.iter().all(|t| matches!(t.arg, "--version" | "-v")));
    }
    #[test]
    fn output_is_sanitized() {
        assert_eq!(
            describe_version(b"git version 2.43\n").as_deref(),
            Some("2.43")
        );
        assert_eq!(describe_version(b"jq-1.8.2\n").as_deref(), Some("1.8.2"));
        assert!(describe_version(b"access_token ghp_example123").is_none());
        assert!(describe_version(b"error").is_none());
        assert_eq!(json_string("a\n\"b\\c"), "\"a\\n\\\"b\\\\c\"");
    }
}
