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
    fn new() -> Self {
        let p =
            std::env::temp_dir().join(format!("jarforge-dashboard-fixture-{}", std::process::id()));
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
    let fixture = Temp::new();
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
    assert!(!fixture.0.join("config").exists());
}
