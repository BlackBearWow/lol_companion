use std::fs::OpenOptions;
use std::io::Read;
use std::path::{Path, PathBuf};

/// League client lockfile. The password is the local API credential, so Debug
/// omits it.
#[derive(Clone, PartialEq, Eq)]
pub struct Lockfile {
    port: u16,
    password: String,
}

impl std::fmt::Debug for Lockfile {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Lockfile")
            .field("port", &self.port)
            .finish_non_exhaustive()
    }
}

impl Lockfile {
    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn password(&self) -> &str {
        &self.password
    }

    pub fn read_default() -> Option<Self> {
        candidate_paths().into_iter().find_map(|path| read_from(&path))
    }
}

pub fn parse(text: &str) -> Option<Lockfile> {
    let text = text.trim().trim_start_matches('\u{feff}');
    let mut parts = text.split(':');
    let _name = parts.next()?;
    let _pid = parts.next()?;
    let port = parts.next()?.parse().ok()?;
    let password = parts.next()?.to_string();
    let protocol = parts.next()?;
    if parts.next().is_some() || password.is_empty() || protocol != "https" {
        return None;
    }
    Some(Lockfile { port, password })
}

fn candidate_paths() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    for dir in running_client_dirs() {
        paths.push(dir.join("lockfile"));
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        paths.push(
            PathBuf::from(local)
                .join("Riot Games")
                .join("League of Legends")
                .join("lockfile"),
        );
    }
    paths.push(PathBuf::from(r"C:\Riot Games\League of Legends\lockfile"));
    paths
}

fn running_client_dirs() -> Vec<PathBuf> {
    let Ok(mut system) = sysinfo::System::new() else {
        return Vec::new();
    };
    system.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    let mut dirs = Vec::new();
    for name in ["LeagueClientUx.exe", "LeagueClient.exe"] {
        for process in system.processes_by_exact_name(name.as_ref()) {
            let Some(dir) = process.exe().and_then(|exe| exe.parent()) else {
                continue;
            };
            let dir = dir.to_path_buf();
            if !dirs.contains(&dir) {
                dirs.push(dir);
            }
        }
    }
    dirs
}

fn read_from(path: &Path) -> Option<Lockfile> {
    // The client keeps this file open, so the read has to share the handle.
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.share_mode(1 | 2 | 4);
    }
    let mut file = options.open(path).ok()?;
    let mut text = String::new();
    file.read_to_string(&mut text).ok()?;
    parse(&text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_lockfile() {
        let lock = parse("LeagueClient:4321:5678:secret:https\n").unwrap();
        assert_eq!(lock.port(), 5678);
        assert_eq!(lock.password(), "secret");
    }

    #[test]
    fn rejects_a_malformed_lockfile() {
        assert!(parse("LeagueClient:1:2:secret:http").is_none());
        assert!(parse("LeagueClient:1:nope:secret:https").is_none());
        assert!(parse("too:few").is_none());
    }

    #[test]
    fn debug_hides_the_password() {
        let lock = parse("LeagueClient:1:2:super-secret:https").unwrap();
        assert!(!format!("{lock:?}").contains("super-secret"));
    }

    #[test]
    fn reads_a_lockfile_from_disk() {
        let dir = std::env::temp_dir().join(format!("lol-companion-lock-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("lockfile");
        std::fs::write(&path, "LeagueClient:1:2999:pw:https").unwrap();
        let lock = read_from(&path).unwrap();
        assert_eq!(lock.port(), 2999);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
