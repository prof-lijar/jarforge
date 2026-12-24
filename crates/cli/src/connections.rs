use crate::doctor::json_string;
use std::{
    env, fs,
    io::{self, IsTerminal, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Provider {
    Github,
    Supabase,
    Vercel,
}
impl Provider {
    pub const ALL: [Self; 3] = [Self::Github, Self::Supabase, Self::Vercel];
    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.id() == s)
    }
    pub fn id(self) -> &'static str {
        match self {
            Self::Github => "github",
            Self::Supabase => "supabase",
            Self::Vercel => "vercel",
        }
    }
    fn command(self) -> &'static str {
        match self {
            Self::Github => "gh",
            Self::Supabase => "supabase",
            Self::Vercel => "vercel",
        }
    }
    fn login_args(self) -> &'static [&'static str] {
        match self {
            Self::Github => &[
                "auth",
                "login",
                "--hostname",
                "github.com",
                "--web",
                "--git-protocol",
                "https",
                "--skip-ssh-key",
            ],
            Self::Supabase => &["login", "--no-browser"],
            Self::Vercel => &["login"],
        }
    }
    fn verify_args(self) -> &'static [&'static str] {
        match self {
            Self::Github => &["api", "user", "--jq", ".login"],
            Self::Supabase => &["projects", "list", "--output", "json"],
            Self::Vercel => &["whoami"],
        }
    }
    fn signup(self) -> &'static str {
        match self {
            Self::Github => "https://github.com/signup",
            Self::Supabase => "https://supabase.com/dashboard/sign-up",
            Self::Vercel => "https://vercel.com/signup",
        }
    }
}

fn root() -> io::Result<PathBuf> {
    let base = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| {
            env::var_os("HOME")
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .map(|p| p.join(".config"))
        })
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "No absolute HOME or XDG_CONFIG_HOME",
            )
        })?;
    Ok(base.join("jarforge").join("connections"))
}
fn secure_dir(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(m) if m.is_dir() && !m.file_type().is_symlink() => {
            if m.permissions().mode() & 0o077 != 0 {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "Profile directory must be private (0700)",
                ));
            }
            Ok(())
        }
        Ok(_) => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Unsafe profile directory",
        )),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            fs::DirBuilder::new().mode(0o700).create(path)
        }
        Err(e) => Err(e),
    }
}
pub(crate) fn profile(p: Provider, create: bool) -> io::Result<PathBuf> {
    let root = root()?;
    let parent = root.parent().expect("connections parent");
    if create {
        fs::create_dir_all(parent.parent().expect("config home"))?;
        secure_dir(parent)?;
        secure_dir(&root)?;
    } else {
        // No changes for a status lookup; refuse symlink escape and missing profiles.
        for dir in [parent, &root] {
            let m = fs::symlink_metadata(dir)?;
            if !m.is_dir() || m.permissions().mode() & 0o077 != 0 {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "Unsafe profile directory",
                ));
            }
        }
    }
    let path = root.join(p.id());
    if create {
        secure_dir(&path)?;
    } else {
        let m = fs::symlink_metadata(&path)?;
        if !m.is_dir() || m.permissions().mode() & 0o077 != 0 {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Unsafe profile directory",
            ));
        }
    }
    Ok(path)
}

pub(crate) fn command(p: Provider, path: &Path, args: &[&str]) -> Command {
    let mut cmd = Command::new(p.command());
    cmd.env_clear()
        .env("PATH", crate::paths::tool_path())
        .env("HOME", path)
        .env("XDG_CONFIG_HOME", path.join("config"))
        .env("XDG_DATA_HOME", path.join("data"))
        .env("XDG_CACHE_HOME", path.join("cache"))
        .env("GIT_CONFIG_GLOBAL", path.join("gitconfig"))
        .env("NO_COLOR", "1");
    for key in ["TERM", "LANG", "LC_ALL"] {
        if let Some(value) = env::var_os(key) {
            cmd.env(key, value);
        }
    }
    match p {
        Provider::Github => {
            cmd.env("GH_CONFIG_DIR", path.join("github"));
        }
        Provider::Supabase => {
            cmd.env("SUPABASE_HOME", path.join("supabase"));
        }
        Provider::Vercel => {
            cmd.arg("--global-config").arg(path.join("vercel"));
        }
    }
    cmd.current_dir(path).args(args);
    cmd
}

// Linux releases are single-user. A kernel-held exclusive file lock prevents
// parallel native auth and verification in the same private provider profile;
// unlike a sentinel file, it releases automatically on process exit.
pub(crate) fn profile_lock(path: &Path) -> io::Result<fs::File> {
    let lock = path.join(".operation-lock");
    match fs::symlink_metadata(&lock) {
        Ok(m) if m.is_file() && m.permissions().mode() & 0o077 == 0 => (),
        Ok(_) => {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Unsafe profile lock",
            ))
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => (),
        Err(e) => return Err(e),
    }
    let file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(&lock)?;
    fs2::FileExt::try_lock_exclusive(&file)?;
    Ok(file)
}
fn safe_identity(s: &str) -> Option<String> {
    let s = s.trim();
    if (1..=80).contains(&s.len())
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    {
        Some(s.into())
    } else {
        None
    }
}
fn write_verified(path: &Path, identity: Option<&str>) -> io::Result<()> {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let marker = path.join("last_verified");
    let temp = path.join(format!(".last_verified-{}", std::process::id()));
    let mut f = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(&temp)?;
    let result = (|| {
        writeln!(f, "{}", stamp)?;
        writeln!(f, "{}", identity.unwrap_or(""))?;
        f.sync_all()?;
        fs::rename(&temp, &marker)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}
fn last_verified(p: Provider) -> Option<(String, Option<String>)> {
    let path = profile(p, false).ok()?.join("last_verified");
    let meta = fs::symlink_metadata(&path).ok()?;
    if !meta.is_file() || meta.len() > 256 {
        return None;
    }
    let value = fs::read_to_string(path).ok()?;
    let mut lines = value.lines();
    let stamp = lines.next()?;
    if stamp.parse::<u64>().ok().is_none() {
        return None;
    }
    Some((stamp.into(), lines.next().and_then(safe_identity)))
}
pub fn status_json() -> String {
    let rows:Vec<_>=Provider::ALL.iter().map(|p| {
        let v=last_verified(*p);
        format!("{{\"id\":{},\"state\":{},\"last_verified_unix\":{},\"identity\":{},\"signup\":{},\"profile_present\":{}}}",
            json_string(p.id()), json_string(if v.is_some(){"previously-verified"}else{"not-verified"}),
            v.as_ref().map(|v|v.0.as_str()).unwrap_or("null"),
            v.as_ref().and_then(|v|v.1.as_deref()).map(json_string).unwrap_or_else(||"null".into()),json_string(p.signup()), profile(*p,false).is_ok())
    }).collect();
    format!("[{}]", rows.join(","))
}
pub fn print_status() {
    for p in Provider::ALL {
        match last_verified(p) {
            Some((_, Some(identity))) => println!(
                "{}: previously verified as {} (run jarforge verify {} to recheck)",
                p.id(),
                identity,
                p.id()
            ),
            Some(_) => println!(
                "{}: previously verified (run jarforge verify {} to recheck)",
                p.id(),
                p.id()
            ),
            None => println!("{}: not verified (run jarforge connect {})", p.id(), p.id()),
        }
    }
}

pub fn connect(p: Provider) -> io::Result<bool> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "Use an interactive terminal for official sign-in; no hidden or unattended connection",
        ));
    }
    println!(
        "Connect {} using its official login in a separate Jarforge profile.",
        p.id()
    );
    println!("Provider CLI may request broad account access and store credentials in its native store or a plaintext fallback within a private profile.");
    println!("Review the provider's consent page yourself; Jarforge won't ask for your password.");
    print!("Continue? [y/N] ");
    io::stdout().flush()?;
    let mut answer = String::new();
    io::stdin().read_line(&mut answer)?;
    if !matches!(answer.trim(), "y" | "Y" | "yes" | "YES") {
        println!("Cancelled.");
        return Ok(false);
    }
    let path = profile(p, true)?;
    let _lock = profile_lock(&path)?;
    // No automatic killing of provider login/refresh processes.
    let result = command(p, &path, p.login_args()).status()?;
    if !result.success() {
        eprintln!("Provider login did not complete; no connection verified.");
        return Ok(false);
    }
    verify_locked(p, &path)
}

pub fn verify(p: Provider) -> io::Result<bool> {
    let path = profile(p, false)?;
    let _lock = profile_lock(&path)?;
    verify_locked(p, &path)
}

pub(crate) fn verify_locked(p: Provider, path: &Path) -> io::Result<bool> {
    let mut cmd = command(p, path, p.verify_args());
    cmd.stdin(Stdio::null()).stderr(Stdio::null());
    // Never return a provider token or project-list payload to the UI.
    let (ok, identity) = if p == Provider::Supabase {
        (cmd.stdout(Stdio::null()).status()?.success(), None)
    } else {
        let output = cmd.output()?;
        (
            output.status.success(),
            String::from_utf8(output.stdout)
                .ok()
                .and_then(|s| safe_identity(&s)),
        )
    };
    if !ok || (p == Provider::Github && identity.is_none()) {
        // Preserve native credentials; invalidate only our stale verification record.
        match fs::remove_file(path.join("last_verified")) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
        eprintln!("{} read-only verification failed; retry manually.", p.id());
        return Ok(false);
    }
    write_verified(path, identity.as_deref())?;
    println!(
        "{} read-only access verified{}.",
        p.id(),
        identity.map(|i| format!(" as {i}")).unwrap_or_default()
    );
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn allowlisted_native_commands() {
        assert_eq!(Provider::Github.login_args()[0..2], ["auth", "login"]);
        assert_eq!(Provider::Supabase.login_args(), ["login", "--no-browser"]);
        assert_eq!(Provider::Vercel.login_args(), ["login"]);
        assert!(Provider::parse("github;curl").is_none());
        assert!(safe_identity("gh-user_1").is_some());
        assert!(safe_identity("secret=abc123").is_none());
    }
}
