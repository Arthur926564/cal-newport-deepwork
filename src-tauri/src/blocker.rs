//! Enforcing the blocklist. Two interfaces, each with a real and a dry-run implementation:
//! - `SiteBlocker`: the `cloister-blockd` helper (hosts file under a lease), or a log.
//! - `AppStopper`: SIGTERM to matching processes of this user, or a log.
//!
//! Crash safety: the helper drops the block when the lease is not renewed; this engine also
//! clears at startup and on exit. See docs/blocking-research.md.

use std::collections::VecDeque;
use std::fs::OpenOptions;
use std::io::{BufRead, BufReader, ErrorKind, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use cloister_blockproto::{Request, Response, DEFAULT_SOCKET};
use cloister_core::blocking::{procs, Enforcement, Helper, Plan, StoppedApp};

pub trait SiteBlocker: Send {
    fn apply(&mut self, domains: &[String], lease_secs: u64) -> Result<(), String>;
    fn clear(&mut self) -> Result<(), String>;
    fn helper(&mut self) -> Helper;
}

pub trait AppStopper: Send {
    fn stop(&mut self, pid: i32, app: &str) -> Result<(), String>;
}

/// The helper's systemd unit, as the packages and packaging/README-blockd.md install it.
const UNIT_FILE: &str = "cloister-blockd@.service";
/// Where systemd looks for system units, local overrides first.
const UNIT_DIRS: [&str; 5] = [
    "/etc/systemd/system",
    "/run/systemd/system",
    "/usr/local/lib/systemd/system",
    "/usr/lib/systemd/system",
    "/lib/systemd/system",
];

/// Talks to `cloister-blockd` over its Unix socket.
pub struct DaemonSites {
    socket: PathBuf,
    /// Where to look for the helper's unit when it doesn't answer. Empty unless this is the
    /// installed app talking to the real helper, so tests and dev builds never report `Off`.
    unit_dirs: Vec<PathBuf>,
}

impl DaemonSites {
    fn ask(&self, request: &Request) -> Result<Response, std::io::Error> {
        let stream = UnixStream::connect(&self.socket)?;
        stream.set_read_timeout(Some(Duration::from_secs(3)))?;
        stream.set_write_timeout(Some(Duration::from_secs(3)))?;
        let mut line = serde_json::to_string(request)?;
        line.push('\n');
        (&stream).write_all(line.as_bytes())?;
        let mut out = String::new();
        BufReader::new(&stream).read_line(&mut out)?;
        Ok(serde_json::from_str(&out)?)
    }

    fn call(&self, request: &Request) -> Result<(), String> {
        match self.ask(request) {
            Ok(r) if r.ok => Ok(()),
            Ok(r) => Err(r.error.unwrap_or_else(|| "refused".into())),
            Err(e) => Err(e.to_string()),
        }
    }
}

impl SiteBlocker for DaemonSites {
    fn apply(&mut self, domains: &[String], lease_secs: u64) -> Result<(), String> {
        self.call(&Request::Apply {
            domains: domains.to_vec(),
            lease_secs,
        })
    }

    fn clear(&mut self) -> Result<(), String> {
        self.call(&Request::Clear)
    }

    fn helper(&mut self) -> Helper {
        match self.ask(&Request::Status) {
            Ok(r) if r.ok => Helper::Connected,
            Ok(_) => Helper::Error,
            Err(e) => helper_state(e.kind(), unit_installed(&self.unit_dirs)),
        }
    }
}

/// What a failed connection to the helper's socket means.
fn helper_state(error: ErrorKind, unit_installed: bool) -> Helper {
    match error {
        // No socket, or nobody listening: the helper isn't running.
        ErrorKind::NotFound | ErrorKind::ConnectionRefused if unit_installed => Helper::Off,
        ErrorKind::NotFound | ErrorKind::ConnectionRefused => Helper::NotInstalled,
        // The socket belongs to the account the helper was turned on for.
        ErrorKind::PermissionDenied => Helper::OtherUser,
        _ => Helper::Error,
    }
}

/// `CLOISTER_BLOCKD_UNIT_DIR`: where a test pretends the helper's unit is installed, to show
/// the "installed but off" screen. Turning it on stays refused: `real_helper` is false.
fn test_unit_dirs() -> Vec<PathBuf> {
    std::env::var_os("CLOISTER_BLOCKD_UNIT_DIR")
        .map(PathBuf::from)
        .into_iter()
        .collect()
}

fn unit_installed(dirs: &[PathBuf]) -> bool {
    dirs.iter().any(|d| d.join(UNIT_FILE).is_file())
}

/// `systemctl` arguments that turn the helper on for `uid`. `--no-reload`: the packages have
/// already reloaded systemd, and skipping it spares one more password prompt.
fn enable_args(uid: u32) -> Vec<String> {
    vec![
        "--no-reload".into(),
        "enable".into(),
        "--now".into(),
        format!("cloister-blockd@{uid}.service"),
    ]
}

fn systemctl() -> &'static Path {
    let usr = Path::new("/usr/bin/systemctl");
    if usr.exists() {
        usr
    } else {
        Path::new("/bin/systemctl")
    }
}

/// Turn the helper on for `uid`. systemd asks for the password through the desktop's own
/// dialog (polkit), so this blocks until the user answers: call it off the main thread.
/// stdin is closed so a terminal never becomes the password prompt.
pub fn enable_helper(uid: u32) -> Result<(), String> {
    let out = Command::new(systemctl())
        .args(enable_args(uid))
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("Could not run systemctl: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(enable_failure(&String::from_utf8_lossy(&out.stderr)))
    }
}

/// A short reason from systemctl's error output.
fn enable_failure(stderr: &str) -> String {
    let lower = stderr.to_lowercase();
    if lower.contains("interactive authentication required") {
        "This desktop has no password dialog (polkit agent), so Cloister can't ask for you.".into()
    } else if lower.contains("access denied")
        || lower.contains("not authorized")
        || lower.contains("cancel")
    {
        "The password request was cancelled or refused.".into()
    } else {
        stderr
            .lines()
            .map(str::trim)
            .find(|l| !l.is_empty())
            .map_or_else(|| "systemctl failed.".into(), str::to_string)
    }
}

/// Sends SIGTERM so apps can save their state.
pub struct SignalStopper;

impl AppStopper for SignalStopper {
    fn stop(&mut self, pid: i32, _app: &str) -> Result<(), String> {
        // SAFETY: kill(2) with a positive pid only signals that process; we never pass 0 or -1.
        let rc = unsafe { libc::kill(pid, libc::SIGTERM) };
        if rc == 0 {
            Ok(())
        } else {
            Err(std::io::Error::last_os_error().to_string())
        }
    }
}

/// Logs what would happen, one JSON object per line. Used by every test.
#[derive(Clone)]
pub struct DryRun {
    log: PathBuf,
}

impl DryRun {
    fn write(&self, value: serde_json::Value) -> Result<(), String> {
        let mut f = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.log)
            .map_err(|e| e.to_string())?;
        writeln!(f, "{value}").map_err(|e| e.to_string())
    }
}

impl SiteBlocker for DryRun {
    fn apply(&mut self, domains: &[String], lease_secs: u64) -> Result<(), String> {
        self.write(
            serde_json::json!({ "op": "apply", "domains": domains, "leaseSecs": lease_secs }),
        )
    }

    fn clear(&mut self) -> Result<(), String> {
        self.write(serde_json::json!({ "op": "clear" }))
    }

    fn helper(&mut self) -> Helper {
        Helper::DryRun
    }
}

impl AppStopper for DryRun {
    fn stop(&mut self, pid: i32, app: &str) -> Result<(), String> {
        self.write(serde_json::json!({ "op": "stop", "pid": pid, "app": app }))
    }
}

pub struct Engine {
    sites: Box<dyn SiteBlocker>,
    apps: Box<dyn AppStopper>,
    /// The installed app talking to the system's helper: only then may it turn the helper on.
    real_helper: bool,
    lease_secs: u64,
    applied: Option<Vec<String>>,
    next_site_sync: Option<Instant>,
    next_scan: Option<Instant>,
    stopped: VecDeque<StoppedApp>,
    error: Option<String>,
    plan: Option<Plan>,
}

impl Engine {
    /// `CLOISTER_BLOCKER=dry-run:<file>` logs instead of acting (tests).
    /// `CLOISTER_BLOCKD_SOCKET` and `CLOISTER_BLOCK_LEASE_SECS` point at a test daemon;
    /// `CLOISTER_BLOCKD_UNIT_DIR` makes it look installed but off.
    /// `dev_log`: a dev build defaults to a dry run so it never touches the real helper (whose
    /// block belongs to the installed app) or closes your apps.
    pub fn from_env(dev_log: Option<PathBuf>) -> Self {
        let lease_secs = std::env::var("CLOISTER_BLOCK_LEASE_SECS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(90);
        let (sites, apps, real_helper): (Box<dyn SiteBlocker>, Box<dyn AppStopper>, bool) =
            match std::env::var("CLOISTER_BLOCKER")
                .ok()
                .and_then(|v| v.strip_prefix("dry-run:").map(PathBuf::from))
                .or(dev_log)
            {
                Some(log) => {
                    let d = DryRun { log };
                    let sites: Box<dyn SiteBlocker> =
                        match std::env::var_os("CLOISTER_BLOCKD_SOCKET") {
                            Some(socket) => Box::new(DaemonSites {
                                socket: socket.into(),
                                unit_dirs: test_unit_dirs(),
                            }),
                            None => Box::new(d.clone()),
                        };
                    (sites, Box::new(d), false)
                }
                None => {
                    let test_socket = std::env::var_os("CLOISTER_BLOCKD_SOCKET");
                    let real = test_socket.is_none();
                    let sites = DaemonSites {
                        socket: test_socket
                            .map_or_else(|| PathBuf::from(DEFAULT_SOCKET), PathBuf::from),
                        unit_dirs: if real {
                            UNIT_DIRS.iter().map(PathBuf::from).collect()
                        } else {
                            test_unit_dirs()
                        },
                    };
                    (Box::new(sites), Box::new(SignalStopper), real)
                }
            };
        Self {
            sites,
            apps,
            real_helper,
            lease_secs,
            applied: None,
            next_site_sync: None,
            next_scan: None,
            stopped: VecDeque::new(),
            error: None,
            plan: None,
        }
    }

    /// Remove anything a previous run may have left behind.
    pub fn startup(&mut self) {
        if let Err(e) = self.sites.clear() {
            // A helper that isn't running, or serves someone else, left nothing of ours.
            if !matches!(
                self.sites.helper(),
                Helper::NotInstalled | Helper::Off | Helper::OtherUser
            ) {
                self.error = Some(format!("Could not clear old blocks: {e}"));
            }
        }
    }

    pub fn sync(&mut self, plan: Plan, now_ms: i64) {
        let now = Instant::now();
        // Renew at a third of the lease so one missed renewal never lifts the block.
        let renew = Duration::from_secs((self.lease_secs / 3).max(1));
        if plan.sites.is_empty() {
            if self.applied.is_some() {
                match self.sites.clear() {
                    Ok(()) => {
                        self.applied = None;
                        self.error = None;
                    }
                    Err(e) => self.error = Some(format!("Could not lift the site block: {e}")),
                }
            }
            self.next_site_sync = None;
        } else {
            let changed = self.applied.as_ref() != Some(&plan.sites);
            let due = self.next_site_sync.is_none_or(|t| now >= t);
            if changed || due {
                match self.sites.apply(&plan.sites, self.lease_secs) {
                    Ok(()) => {
                        self.applied = Some(plan.sites.clone());
                        self.error = None;
                    }
                    Err(e) => {
                        self.applied = None;
                        self.error = Some(e);
                    }
                }
                self.next_site_sync = Some(now + renew);
            }
        }

        if !plan.apps.is_empty() && self.next_scan.is_none_or(|t| now >= t) {
            self.next_scan = Some(now + Duration::from_secs(2));
            if let Some(uid) = procs::own_uid() {
                let me = std::process::id() as i32;
                for (pid, app) in procs::select(&procs::list(), &plan.apps, uid, me) {
                    if self.apps.stop(pid, &app).is_ok() {
                        self.stopped.push_front(StoppedApp { app, at: now_ms });
                        self.stopped.truncate(20);
                    }
                }
            }
        }
        self.plan = Some(plan);
    }

    /// Lift everything (on exit).
    pub fn shutdown(&mut self) {
        if self.applied.take().is_some() {
            let _ = self.sites.clear();
        }
    }

    /// Whether this engine may turn the system's helper on (never in tests or dev builds).
    pub fn can_enable_helper(&self) -> bool {
        self.real_helper
    }

    pub fn status(&mut self) -> Option<Enforcement> {
        let plan = self.plan.clone()?;
        Some(Enforcement {
            helper: self.sites.helper(),
            sites_blocked: self.applied.is_some(),
            stopped: self.stopped.iter().cloned().collect(),
            error: self.error.clone(),
            plan,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::net::UnixListener;

    /// A fresh folder for one test.
    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("cloister-blocker-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn sites(socket: PathBuf, unit_dirs: Vec<PathBuf>) -> DaemonSites {
        DaemonSites { socket, unit_dirs }
    }

    #[test]
    fn a_silent_helper_is_off_only_when_its_unit_is_installed() {
        let dir = scratch("off");
        let units = dir.join("units");
        std::fs::create_dir_all(&units).unwrap();
        let socket = dir.join("blockd.sock");

        // No socket, no unit: an AppImage or a build from source.
        assert_eq!(
            sites(socket.clone(), vec![units.clone()]).helper(),
            Helper::NotInstalled
        );

        std::fs::write(units.join(UNIT_FILE), "[Unit]\n").unwrap();
        assert_eq!(
            sites(socket.clone(), vec![units.clone()]).helper(),
            Helper::Off
        );

        // A socket left behind with nobody listening: still off.
        drop(UnixListener::bind(&socket).unwrap());
        assert_eq!(
            sites(socket.clone(), vec![units.clone()]).helper(),
            Helper::Off
        );

        // Tests and dev builds pass no unit folders, so they never see `Off`.
        assert_eq!(sites(socket, Vec::new()).helper(), Helper::NotInstalled);
    }

    #[test]
    fn a_socket_we_may_not_open_belongs_to_another_account() {
        // Root ignores file permissions, so this case can't be staged as root.
        if unsafe { libc::geteuid() } == 0 {
            return;
        }
        let dir = scratch("other");
        let socket = dir.join("blockd.sock");
        let _listener = UnixListener::bind(&socket).unwrap();
        std::fs::set_permissions(&socket, std::fs::Permissions::from_mode(0o000)).unwrap();
        assert_eq!(sites(socket, Vec::new()).helper(), Helper::OtherUser);
    }

    #[test]
    fn connection_errors_map_to_states() {
        assert_eq!(
            helper_state(ErrorKind::NotFound, false),
            Helper::NotInstalled
        );
        assert_eq!(
            helper_state(ErrorKind::ConnectionRefused, true),
            Helper::Off
        );
        assert_eq!(
            helper_state(ErrorKind::PermissionDenied, true),
            Helper::OtherUser
        );
        assert_eq!(helper_state(ErrorKind::TimedOut, true), Helper::Error);
    }

    #[test]
    fn the_helper_is_enabled_for_this_uid_without_a_reload() {
        assert_eq!(
            enable_args(1000),
            [
                "--no-reload",
                "enable",
                "--now",
                "cloister-blockd@1000.service"
            ]
        );
    }

    #[test]
    fn systemctl_failures_become_short_reasons() {
        assert!(
            enable_failure("Failed to enable unit: Interactive authentication required.\n")
                .contains("no password dialog")
        );
        assert!(enable_failure("Failed to start unit: Access denied\n").contains("cancelled"));
        assert_eq!(
            enable_failure(
                "\nFailed to enable unit: Unit file cloister-blockd@.service does not exist.\n"
            ),
            "Failed to enable unit: Unit file cloister-blockd@.service does not exist."
        );
        assert_eq!(enable_failure(""), "systemctl failed.");
    }

    #[test]
    fn only_the_installed_app_may_turn_the_helper_on() {
        // e2e/run.sh and dev builds take the dry-run branch.
        let engine = Engine {
            sites: Box::new(sites(PathBuf::from("/nonexistent"), Vec::new())),
            apps: Box::new(SignalStopper),
            real_helper: false,
            lease_secs: 90,
            applied: None,
            next_site_sync: None,
            next_scan: None,
            stopped: VecDeque::new(),
            error: None,
            plan: None,
        };
        assert!(!engine.can_enable_helper());
    }
}
