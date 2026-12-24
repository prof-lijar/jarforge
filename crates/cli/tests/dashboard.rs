use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::TcpStream,
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    process::{Child, Command, Stdio},
    time::Duration,
};
struct Process(Child);
impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
struct Temp(PathBuf);
impl Temp {
    fn new(name: &str) -> Self {
        let p = std::env::temp_dir().join(format!(
            "jarforge-dashboard-fixture-{}-{name}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        Self(p)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn request(addr: &str, method: &str, path: &str, host: &str, extra: &str) -> String {
    let mut socket = TcpStream::connect(addr).unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(8)))
        .unwrap();
    write!(
        socket,
        "{method} {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n{extra}\r\n"
    )
    .unwrap();
    let mut result = String::new();
    socket.read_to_string(&mut result).unwrap();
    result
}
#[test]
fn local_dashboard_token_host_origin_and_refresh() {
    let fixture = Temp::new("security");
    let bin = fixture.0.join("bin");
    fs::create_dir(&bin).unwrap();
    fs::write(
        bin.join("gh"),
        "#!/bin/sh\nprintf 'gh version 2.108.0\\n'\n",
    )
    .unwrap();
    fs::set_permissions(bin.join("gh"), fs::Permissions::from_mode(0o755)).unwrap();
    let mut child = Process(
        Command::new(env!("CARGO_BIN_EXE_jarforge"))
            .arg("setup")
            .env("PATH", &bin)
            .env("HOME", &fixture.0)
            .env("XDG_CONFIG_HOME", fixture.0.join("config"))
            .env("XDG_DATA_HOME", fixture.0.join("data"))
            .env("GH_TOKEN", "test-secret-not-for-browser")
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let mut reader = BufReader::new(child.0.stdout.take().unwrap());
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    let url = line.trim().strip_prefix("Jarforge setup: http://").unwrap();
    let (addr, secret) = url.split_once("/#").unwrap();
    assert!(addr.starts_with("127.0.0.1:"));
    assert_eq!(secret.len(), 64);
    let token = format!("X-Jarforge-Session: {secret}\r\n");
    let page = request(addr, "GET", "/", addr, "");
    assert!(page.starts_with("HTTP/1.1 200"));
    assert!(page.contains("Get ready to build"));
    assert!(!page.contains(secret));
    assert!(page.contains("frame-ancestors 'none'"));
    assert!(request(addr, "GET", "/api/status", addr, "").starts_with("HTTP/1.1 401"));
    assert!(
        request(addr, "GET", "/api/status", "attacker.invalid", &token).starts_with("HTTP/1.1 403")
    );
    assert!(request(
        addr,
        "GET",
        "/api/status",
        addr,
        &format!("{token}Origin: https://attacker.invalid\r\n")
    )
    .starts_with("HTTP/1.1 403"));
    let status = request(addr, "GET", "/api/status", addr, &token);
    assert!(status.starts_with("HTTP/1.1 200"));
    assert!(status.contains("\"command\":\"gh\""));
    assert!(status.contains("not-verified"));
    assert!(status.contains(r#""workspaces":{"state":"ok","items":[]}"#));
    assert!(!status.contains("test-secret-not-for-browser"));
    assert!(!status.contains(secret));
    assert!(request(
        addr,
        "POST",
        "/api/refresh",
        addr,
        &format!("{token}Content-Length: 0\r\n")
    )
    .starts_with("HTTP/1.1 403"));
    let refresh = request(
        addr,
        "POST",
        "/api/refresh",
        addr,
        &format!("{token}Origin: http://{addr}\r\nContent-Length: 0\r\n"),
    );
    assert!(refresh.starts_with("HTTP/1.1 200"), "{refresh}");
    assert!(request(
        addr,
        "POST",
        "/api/connect/github",
        addr,
        &format!("{token}Origin: http://{addr}\r\nContent-Length: 0\r\n")
    )
    .starts_with("HTTP/1.1 404"));
    for path in ["/api/login/github/start", "/api/login/github/cancel"] {
        assert!(
            request(addr, "POST", path, addr, "Content-Length: 0\r\n").starts_with("HTTP/1.1 401")
        );
        assert!(request(
            addr,
            "POST",
            path,
            addr,
            &format!("{token}Content-Length: 0\r\n")
        )
        .starts_with("HTTP/1.1 403"));
        assert!(request(
            addr,
            "POST",
            path,
            addr,
            &format!("{token}Origin: https://attacker.invalid\r\nContent-Length: 0\r\n")
        )
        .starts_with("HTTP/1.1 403"));
    }
    assert!(!fixture.0.join("config").exists());
}

#[test]
fn browser_github_device_flow_and_private_profile_lock() {
    let fixture = Temp::new("login");
    let bin = fixture.0.join("bin");
    fs::create_dir(&bin).unwrap();
    fs::write(bin.join("gh"), r#"#!/bin/sh
[ -z "$GH_TOKEN" ] || exit 90
case "$1" in
  --version) printf 'gh version 2.108.0\n';;
  auth)
    [ "$GH_PROMPT_DISABLED" = "1" ] || exit 91
    [ "$*" = 'auth login --hostname github.com --web --git-protocol https --skip-ssh-key --clipboard=false' ] || exit 92
    printf '%s\n' 'some private diagnostic secret=not-for-browser' >&2
    printf '%s\n' '! First copy your one-time code: ABCD-1234' >&2
    printf '%s\n' 'Open this URL to continue in your web browser: https://github.com/login/device' >&2
    /bin/sleep 2
    ;;
  api)
    [ "$*" = 'api user --jq .login' ] || exit 93
    printf 'fixture-user\n'
    ;;
  *) exit 94;;
esac
"#).unwrap();
    fs::set_permissions(bin.join("gh"), fs::Permissions::from_mode(0o755)).unwrap();
    let launch = || {
        let mut c = Command::new(env!("CARGO_BIN_EXE_jarforge"));
        c.env("PATH", &bin)
            .env("HOME", &fixture.0)
            .env("XDG_CONFIG_HOME", fixture.0.join("config"))
            .env("XDG_DATA_HOME", fixture.0.join("data"))
            .env("GH_TOKEN", "not-for-browser");
        c
    };
    let mut child = Process(
        launch()
            .arg("setup")
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let mut reader = BufReader::new(child.0.stdout.take().unwrap());
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    let (addr, secret) = line
        .trim()
        .strip_prefix("Jarforge setup: http://")
        .unwrap()
        .split_once("/#")
        .unwrap();
    let token = format!("X-Jarforge-Session: {secret}\r\n");
    let post = format!("{token}Origin: http://{addr}\r\nContent-Length: 0\r\n");
    let start = request(addr, "POST", "/api/login/github/start", addr, &post);
    assert!(start.starts_with("HTTP/1.1 200"));
    let mut awaiting = false;
    for _ in 0..20 {
        let data = request(addr, "GET", "/api/login/github", addr, &token);
        assert!(!data.contains("not-for-browser"));
        if data.contains("awaiting-user") {
            assert!(data.contains("ABCD-1234") && data.contains("https://github.com/login/device"));
            awaiting = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(awaiting);
    assert!(
        request(addr, "POST", "/api/login/github/start", addr, &post).starts_with("HTTP/1.1 409")
    );
    let concurrent = launch().args(["verify", "github"]).output().unwrap();
    assert!(
        !concurrent.status.success(),
        "profile lock must reject concurrent auth"
    );
    let mut verified = false;
    for _ in 0..45 {
        let data = request(addr, "GET", "/api/login/github", addr, &token);
        assert!(!data.contains("not-for-browser"));
        if data.contains("\"state\":\"verified\"") {
            assert!(!data.contains("ABCD-1234"));
            verified = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(verified);
    let status = request(addr, "GET", "/api/status", addr, &token);
    assert!(status.contains("fixture-user"));
    assert!(!status.contains("ABCD-1234"));
    assert!(fixture
        .0
        .join("config/jarforge/connections/github/last_verified")
        .is_file());
    assert!(!fixture.0.join(".config").exists());
}

#[test]
fn browser_github_cancel_hides_code_and_does_not_verify() {
    let fixture = Temp::new("cancel");
    let bin = fixture.0.join("bin");
    fs::create_dir(&bin).unwrap();
    fs::write(
        bin.join("gh"),
        r#"#!/bin/sh
case "$1" in
--version) printf 'gh version 2.108.0\n';;
auth) printf '%s\n' '! First copy your one-time code: ABCD-1234' >&2
printf '%s\n' 'Open this URL to continue in your web browser: https://github.com/login/device' >&2
# Busy loop for a controllable single fixture process; cancel terminates it.
while :; do :; done;;
api) exit 95;;
esac
"#,
    )
    .unwrap();
    fs::set_permissions(bin.join("gh"), fs::Permissions::from_mode(0o755)).unwrap();
    let mut child = Process(
        Command::new(env!("CARGO_BIN_EXE_jarforge"))
            .arg("setup")
            .env("PATH", &bin)
            .env("HOME", &fixture.0)
            .env("XDG_CONFIG_HOME", fixture.0.join("config"))
            .env("XDG_DATA_HOME", fixture.0.join("data"))
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let mut reader = BufReader::new(child.0.stdout.take().unwrap());
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    let (addr, secret) = line
        .trim()
        .strip_prefix("Jarforge setup: http://")
        .unwrap()
        .split_once("/#")
        .unwrap();
    let token = format!("X-Jarforge-Session: {secret}\r\n");
    let post = format!("{token}Origin: http://{addr}\r\nContent-Length: 0\r\n");
    assert!(
        request(addr, "POST", "/api/login/github/start", addr, &post).starts_with("HTTP/1.1 200")
    );
    let stopped = request(addr, "POST", "/api/login/github/cancel", addr, &post);
    assert!(stopped.contains("\"state\":\"cancelled\""));
    assert!(!stopped.contains("ABCD-1234"));
    assert!(!fixture
        .0
        .join("config/jarforge/connections/github/last_verified")
        .exists());
}

#[test]
fn dashboard_verifies_existing_profiles_only_and_never_shows_provider_payload() {
    let fixture = Temp::new("verify");
    let bin = fixture.0.join("bin");
    fs::create_dir(&bin).unwrap();
    let root = fixture.0.join("config/jarforge/connections");
    for dir in [root.join("supabase"), root.join("vercel")] {
        fs::create_dir_all(dir).unwrap();
    }
    for dir in [
        fixture.0.join("config/jarforge"),
        root.clone(),
        root.join("supabase"),
        root.join("vercel"),
    ] {
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700)).unwrap();
    }
    for (exe, body) in [
        (
            "supabase",
            r#"#!/bin/sh
[ -z "$SUPABASE_ACCESS_TOKEN" ] || exit 90
if [ "$1" = "--version" ]; then printf '3.8.0\n'; exit; fi
[ "$*" = 'projects list --output json' ] || exit 91
[ "$SUPABASE_HOME" = "$HOME/supabase" ] || exit 92
printf '%s\n' '[{"id":"private-project-test-never-expose"}]'
"#,
        ),
        (
            "vercel",
            r#"#!/bin/sh
[ -z "$VERCEL_TOKEN" ] || exit 90
if [ "$1" = "--version" ]; then printf '69.10.0\n'; exit; fi
[ "$1" = "--global-config" ] && [ "$2" = "$HOME/vercel" ] && [ "$3" = "whoami" ] || exit 91
printf 'fixture-vercel\n'
"#,
        ),
    ] {
        fs::write(bin.join(exe), body).unwrap();
        fs::set_permissions(bin.join(exe), fs::Permissions::from_mode(0o755)).unwrap();
    }
    let mut child = Process(
        Command::new(env!("CARGO_BIN_EXE_jarforge"))
            .arg("setup")
            .env("PATH", &bin)
            .env("HOME", &fixture.0)
            .env("XDG_CONFIG_HOME", fixture.0.join("config"))
            .env("XDG_DATA_HOME", fixture.0.join("data"))
            .env("SUPABASE_ACCESS_TOKEN", "fixture-secret")
            .env("VERCEL_TOKEN", "fixture-secret")
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let mut reader = BufReader::new(child.0.stdout.take().unwrap());
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    let (addr, secret) = line
        .trim()
        .strip_prefix("Jarforge setup: http://")
        .unwrap()
        .split_once("/#")
        .unwrap();
    let token = format!("X-Jarforge-Session: {secret}\r\n");
    let post = format!("{token}Origin: http://{addr}\r\nContent-Length: 0\r\n");
    assert!(request(
        addr,
        "POST",
        "/api/verify/vercel",
        addr,
        "Content-Length: 0\r\n"
    )
    .starts_with("HTTP/1.1 401"));
    assert!(request(
        addr,
        "POST",
        "/api/verify/vercel",
        addr,
        &format!("{token}Content-Length: 0\r\n")
    )
    .starts_with("HTTP/1.1 403"));
    assert!(request(addr, "POST", "/api/verify/github", addr, &post).contains("no-profile"));
    assert!(!root.join("github").exists());
    for provider in ["supabase", "vercel"] {
        let response = request(
            addr,
            "POST",
            &format!("/api/verify/{provider}"),
            addr,
            &post,
        );
        assert!(response.starts_with("HTTP/1.1 200"));
    }
    for provider in ["supabase", "vercel"] {
        let mut verified = false;
        for _ in 0..30 {
            let response = request(
                addr,
                "GET",
                &format!("/api/verify/{provider}"),
                addr,
                &token,
            );
            assert!(!response.contains("fixture-secret"));
            if response.contains("\"state\":\"verified\"") {
                verified = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(verified);
        assert!(root.join(provider).join("last_verified").is_file());
    }
    let data = request(addr, "GET", "/api/status", addr, &token);
    assert!(data.contains("fixture-vercel"));
    assert!(!data.contains("private-project-test-never-expose"));
    assert!(!data.contains("fixture-secret"));
    assert!(request(addr, "GET", "/api/verify/unknown", addr, &token).starts_with("HTTP/1.1 404"));
}
