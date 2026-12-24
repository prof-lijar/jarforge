//! Remove only the currently running Jarforge executable and its recognized
//! user-owned installation/profile directories. No provider calls or project edits.
use std::{
    env,
    fs::{self, File},
    io,
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::{Component, Path, PathBuf},
};

fn invalid(msg: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, msg.into())
}
fn absolute(path: PathBuf) -> io::Result<PathBuf> {
    if !path.is_absolute()
        || path == Path::new("/")
        || path
            .components()
            .any(|c| matches!(c, Component::ParentDir | Component::CurDir))
    {
        return Err(invalid(
            "Expected an absolute non-root path without traversal",
        ));
    }
    Ok(path)
}
fn base(var: &str, fallback: &Path) -> io::Result<PathBuf> {
    match env::var_os(var) {
        Some(v) if !v.is_empty() => absolute(PathBuf::from(v)),
        _ => absolute(fallback.to_path_buf()),
    }
}
fn metadata(path: &Path) -> io::Result<Option<fs::Metadata>> {
    match fs::symlink_metadata(path) {
        Ok(m) => Ok(Some(m)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}
fn directory(path: &Path, uid: u32, private: bool) -> io::Result<bool> {
    let Some(m) = metadata(path)? else {
        return Ok(false);
    };
    if !m.is_dir() || m.uid() != uid || (private && m.permissions().mode() & 0o077 != 0) {
        return Err(invalid(format!(
            "Refusing unsafe directory: {}",
            path.display()
        )));
    }
    Ok(true)
}
// Never follow symlinks; reject mounted filesystems in a removal tree.
fn check_tree(path: &Path, dev: u64) -> io::Result<()> {
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        let m = fs::symlink_metadata(entry.path())?;
        if m.dev() != dev {
            return Err(invalid(format!(
                "Mounted directory or foreign filesystem: {}",
                entry.path().display()
            )));
        }
        if m.is_dir() {
            check_tree(&entry.path(), dev)?;
        }
    }
    Ok(())
}
fn check_lock(path: &Path, uid: u32, locks: &mut Vec<File>) -> io::Result<()> {
    let Some(m) = metadata(path)? else {
        return Ok(());
    };
    if !m.is_file() || m.uid() != uid {
        return Err(invalid(format!("Refusing unsafe lock: {}", path.display())));
    }
    let f = File::open(path)?;
    fs2::FileExt::try_lock_exclusive(&f)
        .map_err(|_| invalid("Jarforge install or connection is active; stop it first"))?;
    locks.push(f);
    Ok(())
}
pub fn run(yes: bool) -> io::Result<()> {
    let home = absolute(PathBuf::from(
        env::var_os("HOME").ok_or_else(|| invalid("HOME is required"))?,
    ))?;
    let exe = absolute(env::current_exe()?)?;
    let executable = fs::symlink_metadata(&exe)?;
    let uid = executable.uid();
    if uid == 0
        || !executable.is_file()
        || exe.file_name().and_then(|v| v.to_str()) != Some("jarforge")
    {
        return Err(invalid(
            "Run the installed Jarforge binary as its normal user, not root",
        ));
    }
    let data = base("XDG_DATA_HOME", &home.join(".local/share"))?.join("jarforge");
    let config = base("XDG_CONFIG_HOME", &home.join(".config"))?.join("jarforge");
    let managed = data.join("toolchain");
    let mut dirs = Vec::new();
    let mut locks = Vec::new();
    if directory(&data, uid, false)? && directory(&managed, uid, false)? {
        let marker = managed.join(".jarforge-toolchain");
        let m = fs::symlink_metadata(&marker)?;
        if !m.is_file()
            || m.uid() != uid
            || m.len() > 64
            || fs::read_to_string(&marker)?.trim() != "jarforge-toolchain-v1"
        {
            return Err(invalid(
                "Toolchain ownership marker missing or invalid; nothing removed",
            ));
        }
        check_lock(&managed.join(".install-lock"), uid, &mut locks)?;
        dirs.push(managed);
    }
    if directory(&config, uid, true)? {
        // v0.1.0 has no config marker; only these private, known roots are owned.
        let connections = config.join("connections");
        if directory(&connections, uid, true)? {
            for provider in fs::read_dir(&connections)? {
                let provider = provider?;
                if !matches!(
                    provider.file_name().to_str(),
                    Some("github" | "supabase" | "vercel")
                ) {
                    return Err(invalid("Unknown connection profile; review it manually"));
                }
                if !directory(&provider.path(), uid, true)? {
                    return Err(invalid("Missing connection profile"));
                }
                check_lock(&provider.path().join(".operation-lock"), uid, &mut locks)?;
            }
            dirs.push(connections);
        }
        let workspaces = config.join("workspaces");
        if directory(&workspaces, uid, true)? {
            for entry in fs::read_dir(&workspaces)? {
                let entry = entry?;
                let m = fs::symlink_metadata(entry.path())?;
                if !m.is_file()
                    || m.uid() != uid
                    || m.len() > 5000
                    || !entry
                        .file_name()
                        .to_str()
                        .is_some_and(|s| s.ends_with(".workspace"))
                    || !fs::read_to_string(entry.path())?.starts_with("jarforge-workspace-v1\n")
                {
                    return Err(invalid("Unknown workspace metadata; review it manually"));
                }
            }
            dirs.push(workspaces);
        }
    }
    for dir in &dirs {
        if exe.starts_with(dir) {
            return Err(invalid(
                "The manager is inside a removal directory; relocate it first",
            ));
        }
        check_tree(dir, fs::symlink_metadata(dir)?.dev())?;
    }
    println!("Jarforge uninstall plan (stop all Jarforge sessions first):");
    for dir in &dirs {
        println!("  Remove directory: {}", dir.display());
    }
    println!("  Remove manager: {}", exe.display());
    println!(
        "  Preserve actual projects, host tools, unrelated files and provider cloud accounts."
    );
    println!("  Local Jarforge login profiles will be erased; cloud access is not revoked.");
    if !yes {
        println!("Dry run only. Run jarforge uninstall --yes to confirm.");
        return Ok(());
    }
    for dir in &dirs {
        fs::remove_dir_all(dir)?;
    }
    // Remove parents only if empty, leaving unrelated contents untouched.
    for dir in [&data, &config] {
        if directory(dir, uid, false)? && fs::read_dir(dir)?.next().is_none() {
            fs::remove_dir(dir)?;
        }
    }
    fs::remove_file(&exe)?;
    println!("Jarforge uninstall complete.");
    Ok(())
}
