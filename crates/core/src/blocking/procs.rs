//! Finding running apps on the blocklist. Matching is pure; `/proc` reading is Linux-only.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proc {
    pub pid: i32,
    pub uid: u32,
    /// `/proc/PID/comm`: the executable name, truncated by the kernel to 15 bytes.
    pub comm: String,
    /// File name of `/proc/PID/exe`, when readable.
    pub exe: Option<String>,
}

/// Linux truncates `comm` to 15 bytes.
const COMM_LEN: usize = 15;

pub fn matches(app: &str, p: &Proc) -> bool {
    let app = app.trim().to_lowercase();
    if app.is_empty() {
        return false;
    }
    let comm = p.comm.to_lowercase();
    let short: String = app.chars().take(COMM_LEN).collect();
    comm == app
        || (app.len() > COMM_LEN && comm == short)
        || p.exe.as_ref().is_some_and(|e| e.to_lowercase() == app)
}

/// Processes to stop: owned by `uid`, never `self_pid` or PID 1, matching an app name.
/// Returns `(pid, app)` pairs.
pub fn select(procs: &[Proc], apps: &[String], uid: u32, self_pid: i32) -> Vec<(i32, String)> {
    procs
        .iter()
        .filter(|p| p.uid == uid && p.pid != self_pid && p.pid > 1)
        .filter_map(|p| {
            apps.iter()
                .find(|a| matches(a, p))
                .map(|a| (p.pid, a.clone()))
        })
        .collect()
}

/// The real user id of this process, from `/proc/self/status`.
#[cfg(target_os = "linux")]
pub fn own_uid() -> Option<u32> {
    std::fs::read_to_string("/proc/self/status")
        .ok()?
        .lines()
        .find_map(|l| l.strip_prefix("Uid:"))?
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

#[cfg(target_os = "linux")]
pub fn list() -> Vec<Proc> {
    let Ok(dir) = std::fs::read_dir("/proc") else {
        return Vec::new();
    };
    dir.filter_map(|e| {
        let e = e.ok()?;
        let pid: i32 = e.file_name().to_str()?.parse().ok()?;
        let base = e.path();
        let status = std::fs::read_to_string(base.join("status")).ok()?;
        let uid = status
            .lines()
            .find_map(|l| l.strip_prefix("Uid:"))?
            .split_whitespace()
            .next()?
            .parse()
            .ok()?;
        let comm = std::fs::read_to_string(base.join("comm"))
            .ok()?
            .trim_end()
            .to_owned();
        let exe = std::fs::read_link(base.join("exe")).ok().and_then(|p| {
            Some(
                p.file_name()?
                    .to_string_lossy()
                    .trim_end_matches(" (deleted)")
                    .to_owned(),
            )
        });
        Some(Proc {
            pid,
            uid,
            comm,
            exe,
        })
    })
    .collect()
}

#[cfg(not(target_os = "linux"))]
pub fn own_uid() -> Option<u32> {
    None
}

#[cfg(not(target_os = "linux"))]
pub fn list() -> Vec<Proc> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(pid: i32, uid: u32, comm: &str, exe: Option<&str>) -> Proc {
        Proc {
            pid,
            uid,
            comm: comm.into(),
            exe: exe.map(Into::into),
        }
    }

    #[test]
    fn matching_rules() {
        assert!(matches("Discord", &p(5, 1000, "Discord", None)));
        assert!(matches("discord", &p(5, 1000, "Discord", None)));
        assert!(
            matches("telegram-desktop", &p(5, 1000, "telegram-deskto", None)),
            "15-byte comm"
        );
        assert!(matches("slack", &p(5, 1000, "electron", Some("slack"))));
        assert!(!matches("slack", &p(5, 1000, "slackware-tool", None)));
        assert!(!matches("", &p(5, 1000, "", None)));
    }

    #[test]
    fn never_other_users_init_or_self() {
        let procs = [
            p(1, 1000, "discord", None),
            p(42, 1000, "discord", None),
            p(43, 0, "discord", None),
            p(44, 1000, "cloister", None),
            p(45, 1000, "firefox", None),
        ];
        let apps = vec!["discord".to_owned(), "cloister".to_owned()];
        assert_eq!(
            select(&procs, &apps, 1000, 44),
            vec![(42, "discord".to_owned())]
        );
    }

    /// Finds (but does not signal) a uniquely named child process of this test.
    #[cfg(target_os = "linux")]
    #[test]
    fn finds_a_real_process_by_name() {
        let dir = tempfile::tempdir().unwrap();
        let name = format!("dwt{}", std::process::id() % 100_000);
        let link = dir.path().join(&name);
        std::os::unix::fs::symlink("/usr/bin/sleep", &link).unwrap();
        let mut child = std::process::Command::new(&link).arg("30").spawn().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(100));
        let found = select(
            &list(),
            &[name],
            own_uid().unwrap(),
            std::process::id() as i32,
        );
        child.kill().unwrap();
        child.wait().unwrap();
        assert_eq!(
            found.iter().map(|f| f.0).collect::<Vec<_>>(),
            vec![child.id() as i32]
        );
    }
}
