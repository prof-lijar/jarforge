// Registry only: never clones, executes repository code, or changes working trees.
use crate::doctor::json_string;
use std::{
    env, fs, io,
    io::Write,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}
fn name_ok(name: &str) -> bool {
    (1..=48).contains(&name.len())
        && name.as_bytes()[0].is_ascii_alphanumeric()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}
fn private(path: &Path, create: bool) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(m) if m.is_dir() && m.permissions().mode() & 0o077 == 0 => Ok(()),
        Ok(_) => Err(invalid(
            "Registry directory must be a real private directory (0700)",
        )),
        Err(e) if e.kind() == io::ErrorKind::NotFound && create => {
            fs::DirBuilder::new().mode(0o700).create(path)
        }
        Err(e) => Err(e),
    }
}
fn root(create: bool) -> io::Result<PathBuf> {
    let base = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| {
            env::var_os("HOME")
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .map(|p| p.join(".config"))
        })
        .ok_or_else(|| invalid("No absolute HOME or XDG_CONFIG_HOME"))?;
    if create {
        fs::create_dir_all(&base)?;
    }
    let jarforge = base.join("jarforge");
    private(&jarforge, create)?;
    let path = jarforge.join("workspaces");
    private(&path, create)?;
    Ok(path)
}
// Deliberately allow only conventional GitHub origins, without userinfo,
// passwords, query strings, URL rewrites, arbitrary protocols, or local paths.
fn github_slug(remote: &str) -> Option<String> {
    let remote = remote.trim();
    let value = remote
        .strip_prefix("https://github.com/")
        .or_else(|| remote.strip_prefix("git@github.com:"))?;
    let value = value.strip_suffix(".git").unwrap_or(value);
    let (owner, repo) = value.split_once('/')?;
    let part = |s: &str| {
        (1..=100).contains(&s.len())
            && !matches!(s, "." | "..")
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    };
    (part(owner) && part(repo)).then(|| value.to_string())
}
fn path_text(path: &Path) -> io::Result<&str> {
    let value = path
        .to_str()
        .ok_or_else(|| invalid("Workspace path must be UTF-8"))?;
    if value.len() > 4096 || value.chars().any(char::is_control) {
        return Err(invalid("Workspace path contains invalid characters"));
    }
    Ok(value)
}
fn git(path: &Path, args: &[&str]) -> io::Result<String> {
    // Local metadata commands only. Do not inherit GIT_DIR, credentials,
    // global git config, URL rewrites or arbitrary configuration options.
    let output = Command::new("git")
        .env_clear()
        .env("PATH", crate::paths::tool_path())
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_TERMINAL_PROMPT", "0")
        .arg("-C")
        .arg(path)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()?;
    if !output.status.success() || output.stdout.len() > 8192 {
        return Err(invalid("Could not read Git repository metadata"));
    }
    String::from_utf8(output.stdout).map_err(|_| invalid("Invalid Git repository metadata"))
}
pub fn add(name: &str, path: &Path) -> io::Result<()> {
    if !name_ok(name) {
        return Err(invalid(
            "Name must be 1–48 ASCII letters, digits, '-' or '_'",
        ));
    }
    if !path.is_absolute() {
        return Err(invalid(
            "Supply an absolute path to an existing repository root",
        ));
    }
    let canonical = fs::canonicalize(path)?;
    // A configured path must be the actual chosen root, not an alias,
    // symlink traversal, '..', or an arbitrary subdirectory.
    if canonical != path || !canonical.is_dir() {
        return Err(invalid(
            "Use the canonical repository path, without symlinks or traversal",
        ));
    }
    let path = path_text(&canonical)?;
    let top = git(&canonical, &["rev-parse", "--show-toplevel"])?;
    if Path::new(top.trim_end_matches('\n')) != canonical {
        return Err(invalid("Select the actual Git repository root"));
    }
    let remote = git(
        &canonical,
        &["config", "--local", "--get-all", "remote.origin.url"],
    )?;
    let slug = github_slug(&remote).ok_or_else(|| {
        invalid("Origin must be one uncredentialed github.com HTTPS or SSH repository URL")
    })?;
    let root = root(true)?;
    let file = root.join(format!("{name}.workspace"));
    // create_new prevents overwrites and symlink following.
    let mut f = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(&file)?;
    let result = (|| {
        writeln!(f, "jarforge-workspace-v1\n{path}\n{slug}")?;
        f.sync_all()
    })();
    if result.is_err() {
        let _ = fs::remove_file(&file);
    }
    result?;
    println!("Registered {name}: {slug} (read-only metadata; no permissions granted).");
    Ok(())
}
struct Workspace {
    name: String,
    path: String,
    repository: String,
    available: bool,
}
fn rows() -> io::Result<Vec<Workspace>> {
    let root = match root(false) {
        Ok(r) => r,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let mut rows = Vec::new();
    for entry in fs::read_dir(root)?.take(1000) {
        let entry = entry?;
        let file = entry.file_name();
        let Some(name) = file
            .to_str()
            .and_then(|s| s.strip_suffix(".workspace"))
            .filter(|n| name_ok(n))
        else {
            continue;
        };
        let meta = fs::symlink_metadata(entry.path())?;
        if !meta.is_file() || meta.permissions().mode() & 0o077 != 0 || meta.len() > 5000 {
            continue;
        }
        let value = fs::read_to_string(entry.path())?;
        let mut lines = value.lines();
        if lines.next() != Some("jarforge-workspace-v1") {
            continue;
        }
        let (Some(path), Some(repository)) = (lines.next(), lines.next()) else {
            continue;
        };
        if lines.next().is_some()
            || !Path::new(path).is_absolute()
            || path_text(Path::new(path)).is_err()
            || github_slug(&format!("https://github.com/{repository}")).as_deref()
                != Some(repository)
        {
            continue;
        }
        let available = fs::canonicalize(path).is_ok_and(|p| p == Path::new(path) && p.is_dir());
        rows.push(Workspace {
            name: name.into(),
            path: path.into(),
            repository: repository.into(),
            available,
        });
    }
    rows.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(rows)
}
pub fn list() -> io::Result<()> {
    let rows = rows()?;
    if rows.is_empty() {
        println!(
            "No registered workspaces. Use jarforge workspace add <name> <absolute-repo-path>."
        );
    }
    for w in rows {
        println!(
            "{}\t{}\t{}\t{}",
            w.name,
            w.repository,
            w.path,
            if w.available {
                "path available"
            } else {
                "path unavailable"
            }
        );
    }
    Ok(())
}
pub fn snapshot_json() -> String {
    match rows() {
        Ok(rows) => format!(
            "{{\"state\":\"ok\",\"items\":[{}]}}",
            rows.iter()
                .map(|w| format!(
                    "{{\"name\":{},\"path\":{},\"repository\":{},\"path_available\":{}}}",
                    json_string(&w.name),
                    json_string(&w.path),
                    json_string(&w.repository),
                    w.available
                ))
                .collect::<Vec<_>>()
                .join(",")
        ),
        Err(_) => "{\"state\":\"unavailable\",\"items\":[]}".into(),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_uncredentialed_github_origins_are_accepted() {
        assert_eq!(
            github_slug("https://github.com/owner/repo.git").as_deref(),
            Some("owner/repo")
        );
        assert_eq!(
            github_slug("git@github.com:owner/repo").as_deref(),
            Some("owner/repo")
        );
        for bad in [
            "https://token@github.com/owner/repo",
            "https://github.com.attacker.test/o/r",
            "file:///tmp/repo",
            "https://github.com/o/r?token=abc",
            "https://github.com/o/r\nhttps://github.com/o/x",
            "https://github.com/o/..",
        ] {
            assert!(github_slug(bad).is_none(), "{bad}");
        }
        assert!(!name_ok("../outside"));
    }
}
