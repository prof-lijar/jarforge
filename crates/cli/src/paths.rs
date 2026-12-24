use std::{env, ffi::OsString, fs, path::PathBuf};

// Prefer the explicitly installed Jarforge bundle without editing PATH.
// The provisioner owns only an isolated prefix and publishes an atomic
// relative pointer; don't follow an unexpected external link.
pub fn tool_path() -> OsString {
    let supplied = env::var_os("PATH").unwrap_or_default();
    let mut dirs: Vec<_> = env::split_paths(&supplied)
        .filter(|p| p.is_absolute())
        .collect();
    if let Some(base) = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| {
            env::var_os("HOME")
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .map(|p| p.join(".local/share"))
        })
    {
        let root = base.join("jarforge/toolchain");
        let marker = root.join(".jarforge-toolchain");
        let current = root.join("current");
        let owned = fs::symlink_metadata(&root).is_ok_and(|m| m.is_dir())
            && fs::symlink_metadata(&marker).is_ok_and(|m| m.is_file() && m.len() < 64)
            && fs::read_to_string(&marker).is_ok_and(|s| s.trim() == "jarforge-toolchain-v1");
        if owned {
            if let Ok(link) = fs::read_link(&current) {
                let rel = link.to_string_lossy();
                let expected = rel
                    .strip_prefix("releases/")
                    .and_then(|s| s.split_once('-'));
                if expected.is_some_and(|(arch, digest)| {
                    arch == env::consts::ARCH
                        && digest.len() == 64
                        && digest.bytes().all(|x| x.is_ascii_hexdigit())
                }) && current.join("bin").is_dir()
                {
                    dirs.insert(0, current.join("bin"));
                }
            }
        }
    }
    if dirs.is_empty() {
        dirs.extend([PathBuf::from("/usr/bin"), PathBuf::from("/bin")]);
    }
    env::join_paths(dirs).unwrap_or_else(|_| OsString::from("/usr/bin:/bin"))
}
