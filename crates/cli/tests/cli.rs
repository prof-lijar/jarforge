use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
};

struct Fixture(PathBuf);
impl Fixture {
    fn new(name: &str) -> Self {
        let p = std::env::temp_dir().join(format!("jarforge-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir(&p).unwrap();
        Self(p)
    }
    fn script(&self, name: &str, body: &str) {
        let p = self.0.join(name);
        fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(p, fs::Permissions::from_mode(0o755)).unwrap();
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn run(args: &[&str], path: &Path) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_jarforge"))
        .args(args)
        .env("PATH", path)
        .env("XDG_DATA_HOME", path.join("isolated-data"))
        .env("XDG_CONFIG_HOME", path.join("isolated-config"))
        .env("GITHUB_TOKEN", "never-show-test-secret")
        .output()
        .unwrap()
}
#[test]
fn doctor_reports_missing_without_auth_or_token() {
    let f = Fixture::new("missing");
    f.script(
        "git",
        "printf 'git version 2.42.0\\n'; test -z \"$GITHUB_TOKEN\"",
    );
    let out = run(&["doctor", "--json", "--strict"], &f.0);
    assert_eq!(out.status.code(), Some(2));
    let s = String::from_utf8(out.stdout).unwrap();
    assert!(s.contains("\"command\":\"git\",\"profile\":\"core\",\"status\":\"found\""));
    assert!(s.contains("\"command\":\"gh\",\"profile\":\"core\",\"status\":\"missing\""));
    assert!(s.contains("\"auth_checked\":false"));
    assert!(!s.contains("never-show-test-secret"));
}
#[test]
fn all_core_tools_satisfy_strict() {
    let f = Fixture::new("complete");
    for p in [
        "git", "gh", "supabase", "vercel", "node", "npm", "python3", "curl", "jq", "tar", "unzip",
    ] {
        f.script(p, "printf 'version 1.2.3\\n'");
    }
    assert!(run(&["doctor", "--strict"], &f.0).status.success());
}
#[test]
fn plan_is_read_only_and_invalid_command_fails() {
    let f = Fixture::new("plan");
    let out = run(&["plan", "--json"], &f.0);
    assert!(out.status.success());
    assert!(String::from_utf8(out.stdout)
        .unwrap()
        .contains("\"installs_tools\":false"));
    assert_eq!(fs::read_dir(&f.0).unwrap().count(), 0);
    assert_eq!(run(&["doctor", "--wrong"], &f.0).status.code(), Some(64));
}
#[test]
fn timeout_does_not_block_other_probes() {
    let f = Fixture::new("timeout");
    f.script("git", "while :; do :; done");
    let start = std::time::Instant::now();
    let out = run(&["doctor", "--json"], &f.0);
    assert!(start.elapsed() < std::time::Duration::from_secs(8));
    assert!(String::from_utf8(out.stdout)
        .unwrap()
        .contains("\"status\":\"timeout\""));
}

#[test]
fn verbose_version_probes_do_not_close_pipes_early() {
    let f = Fixture::new("verbose-version");
    f.script("unzip", "printf 'UnZip 6.00\\n'; i=0; while [ \"$i\" -lt 1000 ]; do printf 'additional build feature details\\n'; i=$((i+1)); done");
    f.script("jq", "printf 'jq-1.8.2\\n'");
    let output = run(&["doctor", "--json"], &f.0);
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(
        text.contains(r#""command":"unzip","profile":"core","status":"found","version":"6.00""#)
    );
    assert!(text.contains(r#""command":"jq","profile":"core","status":"found","version":"1.8.2""#));
    assert!(!text.contains("additional build feature details"));
}
