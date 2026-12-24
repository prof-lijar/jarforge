use std::{fs, os::unix::fs::PermissionsExt, path::PathBuf, process::Command};
struct Temp(PathBuf);
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
#[test]
fn verification_uses_only_isolated_profile() {
    let p = std::env::temp_dir().join(format!(
        "jarforge-connection-fixture-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&p);
    fs::create_dir_all(p.join("bin")).unwrap();
    let _temp = Temp(p.clone());
    let root = p.join("config/jarforge/connections/github");
    fs::create_dir_all(&root).unwrap();
    for dir in [
        p.join("config/jarforge"),
        p.join("config/jarforge/connections"),
        root.clone(),
    ] {
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700)).unwrap();
    }
    let gh = p.join("bin/gh");
    fs::write(&gh,"#!/bin/sh\n[ -z \"$GH_TOKEN\" ] || exit 91\n[ \"$GH_CONFIG_DIR\" = \"$HOME/github\" ] || exit 92\n[ \"$1 $2 $3 $4\" = 'api user --jq .login' ] || exit 93\nprintf 'fixture-user\\n'\n").unwrap();
    fs::set_permissions(gh, fs::Permissions::from_mode(0o755)).unwrap();
    let launch = || {
        let mut c = Command::new(env!("CARGO_BIN_EXE_jarforge"));
        c.env("HOME", &p)
            .env("PATH", p.join("bin"))
            .env("XDG_CONFIG_HOME", p.join("config"))
            .env("XDG_DATA_HOME", p.join("data"))
            .env("GH_TOKEN", "not-for-child");
        c
    };
    let result = launch().args(["verify", "github"]).output().unwrap();
    assert!(result.status.success(), "{:?}", result);
    let status = launch().arg("connections").output().unwrap();
    assert!(String::from_utf8(status.stdout)
        .unwrap()
        .contains("previously verified as fixture-user"));
    assert!(!p.join(".config").exists());
    let refusal = launch().args(["connect", "github"]).output().unwrap();
    assert!(!refusal.status.success());
}
