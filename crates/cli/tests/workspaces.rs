use std::{
    fs,
    os::unix::fs::{symlink, PermissionsExt},
    path::{Path, PathBuf},
    process::{Command, Output},
};
struct Temp(PathBuf);
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn git(dir: &Path, args: &[&str]) -> Output {
    let result = Command::new("git")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .unwrap();
    assert!(result.status.success(), "git fixture failed");
    result
}
#[test]
fn workspaces_register_existing_repo_without_mutating_it() {
    let p = std::env::temp_dir().join(format!("jarforge-workspace-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&p);
    fs::create_dir_all(p.join("repo")).unwrap();
    let _guard = Temp(p.clone());
    let repo = p.join("repo");
    git(&repo, &["init", "--quiet"]);
    git(
        &repo,
        &[
            "remote",
            "add",
            "origin",
            "https://github.com/example/project.git",
        ],
    );
    fs::write(repo.join("dirty.txt"), "preserve me").unwrap();
    let baseline = fs::read(repo.join(".git/config")).unwrap();
    let launch = || {
        let mut c = Command::new(env!("CARGO_BIN_EXE_jarforge"));
        c.env("HOME", &p)
            .env("XDG_CONFIG_HOME", p.join("config"))
            .env("XDG_DATA_HOME", p.join("data"));
        c
    };
    let run = |args: &[&str]| launch().args(args).output().unwrap();
    let path = repo.to_str().unwrap();
    assert!(run(&["workspace", "list"]).status.success());
    assert!(!p.join("config").exists());
    assert!(run(&["workspace", "add", "sandbox", path]).status.success());
    let stored = p.join("config/jarforge/workspaces/sandbox.workspace");
    assert_eq!(
        fs::metadata(&stored).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert!(String::from_utf8(run(&["workspace", "list"]).stdout)
        .unwrap()
        .contains("example/project"));
    assert!(!run(&["workspace", "add", "sandbox", path]).status.success());
    assert!(!run(&["workspace", "add", "../outside", path])
        .status
        .success());
    fs::create_dir(repo.join("child")).unwrap();
    assert!(!run(&[
        "workspace",
        "add",
        "child",
        repo.join("child").to_str().unwrap()
    ])
    .status
    .success());
    symlink(&repo, p.join("alias")).unwrap();
    assert!(!run(&[
        "workspace",
        "add",
        "alias",
        p.join("alias").to_str().unwrap()
    ])
    .status
    .success());
    assert_eq!(fs::read(repo.join(".git/config")).unwrap(), baseline);
    assert_eq!(
        fs::read_to_string(repo.join("dirty.txt")).unwrap(),
        "preserve me"
    );
    git(
        &repo,
        &[
            "remote",
            "set-url",
            "origin",
            "https://secret-value@github.com/example/project",
        ],
    );
    let bad = run(&["workspace", "add", "credentialed", path]);
    assert!(!bad.status.success());
    assert!(!String::from_utf8_lossy(&bad.stderr).contains("secret-value"));
    assert!(!p
        .join("config/jarforge/workspaces/credentialed.workspace")
        .exists());
    fs::rename(&repo, p.join("moved")).unwrap();
    assert!(String::from_utf8(run(&["workspace", "list"]).stdout)
        .unwrap()
        .contains("path unavailable"));
}
