// Browser-started GitHub device authorization for the pinned official gh CLI.
// Raw subprocess output is never returned or persisted. Only an exact,
// short-lived user code paired with GitHub's fixed verification URL is shown.
use crate::{connections, doctor::json_string};
use std::{
    fs::{self, File},
    io::{self, Read},
    path::PathBuf,
    process::{Child, Stdio},
    sync::mpsc::{self, Receiver},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
const URL: &str = "https://github.com/login/device";
const LOGIN: &[&str] = &[
    "auth",
    "login",
    "--hostname",
    "github.com",
    "--web",
    "--git-protocol",
    "https",
    "--skip-ssh-key",
    "--clipboard=false",
];
enum Event {
    Code(String),
    Url,
}
fn parse_line(bytes: &[u8]) -> Option<Event> {
    let line = std::str::from_utf8(bytes).ok()?.trim();
    if line == "Open this URL to continue in your web browser: https://github.com/login/device" {
        return Some(Event::Url);
    }
    let code = line.strip_prefix("! First copy your one-time code: ")?;
    if code.len() == 9
        && code.as_bytes()[4] == b'-'
        && code
            .bytes()
            .enumerate()
            .all(|(i, b)| i == 4 || b.is_ascii_uppercase() || b.is_ascii_digit())
    {
        return Some(Event::Code(code.into()));
    }
    None
}
fn read_events(mut reader: impl Read, sender: mpsc::SyncSender<Event>) {
    let mut line = Vec::with_capacity(256);
    let mut oversized = false;
    let mut buf = [0u8; 512];
    loop {
        match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                for b in &buf[..n] {
                    if *b == b'\n' {
                        if !oversized {
                            if let Some(event) = parse_line(&line) {
                                if matches!(
                                    sender.try_send(event),
                                    Err(mpsc::TrySendError::Disconnected(_))
                                ) {
                                    return;
                                }
                            }
                        }
                        line.clear();
                        oversized = false;
                    } else if line.len() < 1024 && !oversized {
                        line.push(*b);
                    } else {
                        oversized = true;
                    }
                }
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => break,
        }
    }
}
struct Pending {
    child: Child,
    // Retain the kernel-held profile lock until login and verification end.
    lock: File,
    path: PathBuf,
    events: Receiver<Event>,
    code: Option<String>,
    url: bool,
    started: Instant,
}
impl Pending {
    fn stop(mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
enum State {
    Idle,
    Pending(Pending),
    Verifying(JoinHandle<bool>),
    Verified,
    Failed,
    Expired,
    Cancelled,
}
pub struct BrowserLogin {
    state: State,
    last_started: Option<Instant>,
}
impl Default for BrowserLogin {
    fn default() -> Self {
        Self {
            state: State::Idle,
            last_started: None,
        }
    }
}
impl BrowserLogin {
    pub fn start(&mut self) -> Result<(), &'static str> {
        if matches!(self.state, State::Pending(_) | State::Verifying(_)) {
            return Err("busy");
        }
        if self
            .last_started
            .is_some_and(|t| t.elapsed() < Duration::from_secs(5))
        {
            return Err("rate-limited");
        }
        self.last_started = Some(Instant::now());
        let provider = connections::Provider::Github;
        let path = connections::profile(provider, true).map_err(|_| "profile-unavailable")?;
        let lock = connections::profile_lock(&path).map_err(|_| "busy")?;
        // Browser mode is for a genuinely fresh profile. Reconnect or repair
        // an existing profile using the explicit terminal command. No credentials
        // are read, revoked, or replaced by this browser-started path.
        if fs::read_dir(&path)
            .map_err(|_| "profile-unavailable")?
            .any(|entry| entry.map_or(true, |e| e.file_name() != ".operation-lock"))
        {
            return Err("existing-profile");
        }
        let mut cmd = connections::command(provider, &path, LOGIN);
        cmd.env("GH_PROMPT_DISABLED", "1")
            .env("GH_NO_UPDATE_NOTIFIER", "1")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        let mut child = cmd.spawn().map_err(|_| "cli-unavailable")?;
        let Some(stderr) = child.stderr.take() else {
            let _ = child.kill();
            let _ = child.wait();
            return Err("cli-unavailable");
        };
        let (tx, rx) = mpsc::sync_channel(32);
        thread::spawn(move || read_events(stderr, tx));
        self.state = State::Pending(Pending {
            child,
            lock,
            path,
            events: rx,
            code: None,
            url: false,
            started: Instant::now(),
        });
        Ok(())
    }
    pub fn tick(&mut self) {
        let state = std::mem::replace(&mut self.state, State::Idle);
        self.state = match state {
            State::Pending(mut p) => {
                for event in p.events.try_iter().take(32) {
                    match event {
                        Event::Code(code) => p.code = Some(code),
                        Event::Url => p.url = true,
                    }
                }
                match p.child.try_wait() {
                    Ok(Some(status)) if status.success() && p.url && p.code.is_some() => {
                        // No credential is displayed; success still requires the
                        // native read-only identity check. Keep the lock during verification.
                        let path = p.path;
                        let lock = p.lock;
                        State::Verifying(thread::spawn(move || {
                            let _lock = lock;
                            connections::verify_locked(connections::Provider::Github, &path)
                                .unwrap_or(false)
                        }))
                    }
                    Ok(Some(_)) => State::Failed,
                    Ok(None) if p.started.elapsed() >= Duration::from_secs(900) => {
                        p.stop();
                        State::Expired
                    }
                    Ok(None) => State::Pending(p),
                    Err(_) => {
                        p.stop();
                        State::Failed
                    }
                }
            }
            State::Verifying(handle) if handle.is_finished() => {
                if handle.join().unwrap_or(false) {
                    State::Verified
                } else {
                    State::Failed
                }
            }
            other => other,
        };
    }
    pub fn cancel(&mut self) -> bool {
        self.tick();
        if matches!(self.state, State::Pending(_)) {
            if let State::Pending(p) = std::mem::replace(&mut self.state, State::Cancelled) {
                p.stop();
            }
            true
        } else {
            false
        }
    }
    pub fn snapshot(&self) -> String {
        let (state, code, url) = match &self.state {
            State::Idle => ("idle", None, None),
            State::Pending(p) if p.url && p.code.is_some() => {
                ("awaiting-user", p.code.as_deref(), Some(URL))
            }
            State::Pending(_) => ("starting", None, None),
            State::Verifying(_) => ("verifying", None, None),
            State::Verified => ("verified", None, None),
            State::Failed => ("failed", None, None),
            State::Expired => ("expired", None, None),
            State::Cancelled => ("cancelled", None, None),
        };
        format!(
            "{{\"state\":{},\"code\":{},\"url\":{}}}",
            json_string(state),
            code.map(json_string).unwrap_or_else(|| "null".into()),
            url.map(json_string).unwrap_or_else(|| "null".into())
        )
    }
}
impl Drop for BrowserLogin {
    fn drop(&mut self) {
        // Do not terminate a credential-refreshing verification. On graceful
        // shutdown, let the native check finish; on pending initial login, stop.
        match std::mem::replace(&mut self.state, State::Idle) {
            State::Pending(p) => p.stop(),
            State::Verifying(handle) => {
                let _ = handle.join();
            }
            _ => (),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recognizes_only_official_short_device_code_and_url() {
        assert!(matches!(
            parse_line(b"! First copy your one-time code: ABCD-EF12"),
            Some(Event::Code(_))
        ));
        assert!(matches!(
            parse_line(
                b"Open this URL to continue in your web browser: https://github.com/login/device"
            ),
            Some(Event::Url)
        ));
        for bad in [b"Token: ghp_secret".as_slice(), b"! First copy your one-time code: ABCD-EF12 extra", b"Open this URL to continue in your web browser: https://github.com.evil.test/login/device", b"! First copy your one-time code: ABCD-ef12"] {
            assert!(parse_line(bad).is_none());
        }
    }
}
