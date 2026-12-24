use std::{
    fs,
    os::unix::fs::{symlink, PermissionsExt},
    path::{Path, PathBuf},
    process::{Command, Output},
};

struct Fixture(PathBuf);
impl Fixture {
    fn new(name: &str) -> Self {
        let root =
            std::env::temp_dir().join(format!("jarforge-uninstall-{}-{name}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let f = Self(root);
        fs::create_dir_all(f.0.join("custom-bin")).unwrap();
        fs::copy(env!("CARGO_BIN_EXE_jarforge"), f.exe()).unwrap();
        for dir in [
            f.data(),
            f.config(),
            f.config().join("connections"),
            f.config().join("connections/github"),
            f.config().join("workspaces"),
        ] {
            fs::create_dir_all(&dir).unwrap();
            fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
        }
        fs::write(
            f.data().join(".jarforge-toolchain"),
            "jarforge-toolchain-v1\n",
        )
        .unwrap();
        fs::write(f.data().join("tool"), "managed").unwrap();
        fs::write(
            f.config().join("connections/github/credentials"),
            "test-only",
        )
        .unwrap();
        fs::write(
            f.config().join("workspaces/project.workspace"),
            "jarforge-workspace-v1\n/project\n/example/test\n",
        )
        .unwrap();
        fs::create_dir_all(f.0.join("project")).unwrap();
        fs::write(f.0.join("project/source.txt"), "keep").unwrap();
        symlink(f.0.join("project"), f.data().join("project-link")).unwrap();
        fs::write(f.config().join("notes.txt"), "unrelated").unwrap();
        f
    }
    fn exe(&self) -> PathBuf {
        self.0.join("custom-bin/jarforge")
    }
    fn data(&self) -> PathBuf {
        self.0.join("xdg-data/jarforge/toolchain")
    }
    fn config(&self) -> PathBuf {
        self.0.join("xdg-config/jarforge")
    }
    fn run(&self, args: &[&str]) -> Output {
        Command::new(self.exe())
            .env_clear()
            .env("HOME", &self.0)
            .env("XDG_DATA_HOME", self.0.join("xdg-data"))
            .env("XDG_CONFIG_HOME", self.0.join("xdg-config"))
            .args(args)
            .output()
            .unwrap()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn exists(p: impl AsRef<Path>) {
    assert!(p.as_ref().exists(), "missing {}", p.as_ref().display());
}

#[test]
fn full_uninstall_only_removes_owned_files() {
    let f = Fixture::new("full");
    let plan = f.run(&["uninstall"]);
    assert!(plan.status.success(), "{:?}", plan);
    assert!(String::from_utf8_lossy(&plan.stdout).contains("Dry run only"));
    exists(f.exe());
    exists(f.data());
    exists(f.config().join("connections"));
    let run = f.run(&["uninstall", "--yes"]);
    assert!(run.status.success(), "{:?}", run);
    assert!(!f.exe().exists());
    assert!(!f.data().exists());
    assert!(!f.config().join("connections").exists());
    assert!(!f.config().join("workspaces").exists());
    exists(f.config().join("notes.txt"));
    exists(f.0.join("project/source.txt"));
}
#[test]
fn unrecognized_toolchain_refuses_all_deletion() {
    let f = Fixture::new("marker");
    fs::write(f.data().join(".jarforge-toolchain"), "not-owned").unwrap();
    assert!(!f.run(&["uninstall", "--yes"]).status.success());
    exists(f.exe());
    exists(f.data());
    exists(f.config().join("connections"));
}
#[test]
fn symlinked_config_root_refuses_all_deletion() {
    let f = Fixture::new("symlink");
    let other = f.0.join("other");
    fs::rename(f.config(), &other).unwrap();
    symlink(&other, f.config()).unwrap();
    assert!(!f.run(&["uninstall", "--yes"]).status.success());
    exists(f.exe());
    exists(f.data());
    exists(other.join("connections"));
}
#[test]
fn active_install_or_provider_lock_blocks_uninstall() {
    let f = Fixture::new("lock");
    let lock = fs::File::create(f.data().join(".install-lock")).unwrap();
    fs2::FileExt::lock_exclusive(&lock).unwrap();
    assert!(!f.run(&["uninstall", "--yes"]).status.success());
    exists(f.exe());
    exists(f.data());
    exists(f.config().join("connections"));
}
#[test]
fn unknown_workspace_file_refuses_all_deletion() {
    let f = Fixture::new("workspace");
    fs::write(f.config().join("workspaces/keep.txt"), "unrelated").unwrap();
    assert!(!f.run(&["uninstall", "--yes"]).status.success());
    exists(f.exe());
    exists(f.data());
    exists(f.config().join("workspaces/keep.txt"));
}
