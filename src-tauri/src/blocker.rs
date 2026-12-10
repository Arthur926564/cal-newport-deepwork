//! Enforcing the blocklist. Two interfaces, each with a real and a dry-run implementation:
//! - `SiteBlocker`: the `cloister-blockd` helper (hosts file under a lease), or a log.
//! - `AppStopper`: SIGTERM to matching processes of this user, or a log.
//!
//! Crash safety: the helper drops the block when the lease is not renewed; this engine also
//! clears at startup and on exit. See docs/blocking-research.md.

use std::collections::VecDeque;
use std::ffi::OsStr;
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
/// Where `systemctl enable` puts its `*.wants` links for system units.
const WANTS_DIRS: [&str; 2] = ["/etc/systemd/system", "/run/systemd/system"];

/// Talks to `cloister-blockd` over its Unix socket.
pub struct DaemonSites {
    socket: PathBuf,
    /// Where to look for the helper's unit when it doesn't answer. Empty unless this is the
    /// installed app talking to the real helper, so tests and dev builds never report `Off`.
    unit_dirs: Vec<PathBuf>,
    /// Where to look for the helper enabled for another account (same rule as `unit_dirs`).
    wants_dirs: Vec<PathBuf>,
    /// This account: a helper enabled for another one makes the button unsafe.
    uid: u32,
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
            // Asked every poll (1.5 s): the folders are read only when the helper is silent.
            Err(e) => helper_state(
                e.kind(),
                || unit_installed(&self.unit_dirs),
                || enabled_for_other_account(&self.wants_dirs, self.uid),
            ),
        }
    }
}

/// What a failed connection to the helper's socket means.
fn helper_state(
    error: ErrorKind,
    unit_installed: impl FnOnce() -> bool,
    other_account: impl FnOnce() -> bool,
) -> Helper {
    match error {
        // No socket, or nobody listening: the helper isn't running.
        ErrorKind::NotFound | ErrorKind::ConnectionRefused => {
            if !unit_installed() {
                Helper::NotInstalled
            } else if other_account() {
                // Enabled for another account (restarting, stopped or failed): the helper
                // serves one account, so turning it on here would take it from them.
                Helper::OtherUser
            } else {
                Helper::Off
            }
        }
        // The socket belongs to the account the helper was turned on for. (For a moment while
        // the helper starts, the socket is root's before it is handed over: one poll may say
        // so; the next one is right.)
        ErrorKind::PermissionDenied => Helper::OtherUser,
        _ => Helper::Error,
    }
}

/// Whether `systemctl enable` linked the helper for another account: an instance symlink in a
/// `*.wants` folder whose instance (the uid) isn't `uid`.
fn enabled_for_other_account(dirs: &[PathBuf], uid: u32) -> bool {
    dirs.iter()
        .filter_map(|d| std::fs::read_dir(d).ok())
        .flatten()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().ends_with(".wants"))
        .filter_map(|e| std::fs::read_dir(e.path()).ok())
        .flatten()
        .flatten()
        .any(|e| instance_uid(&e.file_name().to_string_lossy()).is_some_and(|id| id != uid))
}

/// Whether the engine talks to the system's own helper: no test override of any kind
/// (`CLOISTER_BLOCKER`, `CLOISTER_BLOCKD_SOCKET`) and not a dev build. Only then may the app
/// report `Off` or run systemctl.
fn is_real_helper(blocker: Option<&OsStr>, socket: Option<&OsStr>, dev: bool) -> bool {
    blocker.is_none() && socket.is_none() && !dev
}

/// The folders to read for the unit and for `*.wants` links: the system's own only when this
/// is the installed app talking to the real helper; otherwise `CLOISTER_BLOCKD_UNIT_DIR`,
/// where a test pretends the unit is installed (turning it on stays refused there).
fn helper_dirs(real_helper: bool, test_dir: Option<PathBuf>) -> (Vec<PathBuf>, Vec<PathBuf>) {
    if real_helper {
        (
            UNIT_DIRS.iter().map(PathBuf::from).collect(),
            WANTS_DIRS.iter().map(PathBuf::from).collect(),
        )
    } else {
        let dirs: Vec<PathBuf> = test_dir.into_iter().collect();
        (dirs.clone(), dirs)
    }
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

/// Why turning the helper on failed. `kind` tells the page what to suggest next: `auth` (no
/// password given: the terminal command), `start` (the helper didn't start: its log),
/// `conflict` (another account's helper: nothing), `failed` (anything else: the command).
#[derive(Debug, PartialEq)]
pub struct EnableError {
    pub kind: &'static str,
    pub message: String,
}

fn systemctl_output(args: &[String]) -> Result<std::process::Output, EnableError> {
    Command::new(systemctl())
        .args(args)
        .stdin(Stdio::null())
        // An AppImage's runtime libraries are for the app, not for the system's systemctl.
        .env_remove("LD_LIBRARY_PATH")
        .env_remove("LD_PRELOAD")
        .output()
        .map_err(|e| EnableError {
            kind: "failed",
            message: format!("Could not run systemctl: {e}"),
        })
}

/// Turn the helper on for `uid`. systemd asks for the password through the desktop's own
/// dialog (polkit), so this blocks until the user answers: call it off the main thread.
/// stdin is closed so a terminal never becomes the password prompt.
pub fn enable_helper(uid: u32) -> Result<(), EnableError> {
    // Another account's helper, started without being enabled, leaves no `*.wants` link and,
    // while it restarts, no socket: ask systemd itself (no password needed for this).
    let listed = systemctl_output(&list_args())?;
    if let Some(unit) = other_instance(&String::from_utf8_lossy(&listed.stdout), uid) {
        return Err(EnableError {
            kind: "conflict",
            message: format!(
                "Site blocking is set up for another account on this computer ({unit}), so \
                 Cloister won't take it over."
            ),
        });
    }
    let out = systemctl_output(&enable_args(uid))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(enable_failure(&String::from_utf8_lossy(&out.stderr)))
    }
}

/// `systemctl` arguments that list every instance of the helper systemd knows, running or not.
fn list_args() -> Vec<String> {
    [
        "list-units",
        "--all",
        "--plain",
        "--no-legend",
        "--full",
        "cloister-blockd@*",
    ]
    .map(String::from)
    .to_vec()
}

/// The first helper instance in `list-units` output that isn't `uid`'s.
fn other_instance(list: &str, uid: u32) -> Option<String> {
    list.lines()
        .filter_map(|l| l.split_whitespace().next())
        .find(|unit| instance_uid(unit).is_some_and(|id| id != uid))
        .map(str::to_string)
}

/// The uid of a `cloister-blockd@<uid>.service` name.
fn instance_uid(name: &str) -> Option<u32> {
    name.strip_prefix("cloister-blockd@")
        .and_then(|rest| rest.strip_suffix(".service"))
        .and_then(|id| id.parse().ok())
}

/// A short reason from systemctl's error output. `enable --now` enables first (logging
/// "Created symlink …") and starts second, so a failure may leave the helper enabled.
fn enable_failure(stderr: &str) -> EnableError {
    let lower = stderr.to_lowercase();
    let enabled = lower.contains("created symlink");
    let auth = if lower.contains("interactive authentication required") {
        Some("This desktop has no password dialog (polkit agent), so Cloister can't ask for you.")
    } else if lower.contains("access denied") || lower.contains("not authorized") {
        Some("The password request was cancelled or refused.")
    } else {
        None
    };
    if let Some(reason) = auth {
        return EnableError {
            kind: "auth",
            message: if enabled {
                format!("{reason} Site blocking is enabled, though, and starts when the computer restarts.")
            } else {
                reason.to_string()
            },
        };
    }
    let lines: Vec<&str> = stderr
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let message = lines
        .iter()
        .find(|l| l.starts_with("Failed") || l.starts_with("Job for"))
        .or(lines.last())
        .map_or_else(|| "systemctl failed.".to_string(), |l| l.to_string());
    // Enabled, then the start failed: the helper itself is the problem, and its log says why.
    let started = enabled || lower.contains("job for");
    EnableError {
        kind: if started { "start" } else { "failed" },
        message,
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
        let blocker_env = std::env::var_os("CLOISTER_BLOCKER");
        let socket_env = std::env::var_os("CLOISTER_BLOCKD_SOCKET");
        let real_helper = is_real_helper(
            blocker_env.as_deref(),
            socket_env.as_deref(),
            dev_log.is_some(),
        );
        let uid = unsafe { libc::getuid() };
        let (unit_dirs, wants_dirs) = helper_dirs(
            real_helper,
            std::env::var_os("CLOISTER_BLOCKD_UNIT_DIR").map(PathBuf::from),
        );
        let (sites, apps): (Box<dyn SiteBlocker>, Box<dyn AppStopper>) =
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
                                unit_dirs: unit_dirs.clone(),
                                wants_dirs: wants_dirs.clone(),
                                uid,
                            }),
                            None => Box::new(d.clone()),
                        };
                    (sites, Box::new(d))
                }
                None => {
                    let sites = DaemonSites {
                        socket: socket_env
                            .map_or_else(|| PathBuf::from(DEFAULT_SOCKET), PathBuf::from),
                        unit_dirs,
                        wants_dirs,
                        uid,
                    };
                    (Box::new(sites), Box::new(SignalStopper))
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

    /// Ask the helper how it is, now.
    pub fn helper(&mut self) -> Helper {
        self.sites.helper()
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

    /// A fresh folder for one test, removed when the test ends.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir()
                .join(format!("cloister-blocker-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    const ME: u32 = 1000;

    fn sites(socket: PathBuf, unit_dirs: Vec<PathBuf>) -> DaemonSites {
        DaemonSites {
            socket,
            wants_dirs: unit_dirs.clone(),
            unit_dirs,
            uid: ME,
        }
    }

    #[test]
    fn a_silent_helper_is_off_only_when_its_unit_is_installed() {
        let dir = Scratch::new("off");
        let units = dir.0.join("units");
        std::fs::create_dir_all(&units).unwrap();
        let socket = dir.0.join("blockd.sock");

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
    fn a_helper_enabled_for_another_account_is_theirs_even_while_it_restarts() {
        let dir = Scratch::new("enabled");
        let units = dir.0.join("units");
        let wants = units.join("multi-user.target.wants");
        std::fs::create_dir_all(&wants).unwrap();
        std::fs::write(units.join(UNIT_FILE), "[Unit]\n").unwrap();
        let socket = dir.0.join("blockd.sock");

        // Enabled for this account but not running (crashed, stopped): one click fixes it.
        std::fs::write(wants.join(format!("cloister-blockd@{ME}.service")), "").unwrap();
        assert_eq!(
            sites(socket.clone(), vec![units.clone()]).helper(),
            Helper::Off
        );

        // Enabled for someone else: never offer to take it over.
        std::fs::write(wants.join("cloister-blockd@1001.service"), "").unwrap();
        assert_eq!(sites(socket, vec![units]).helper(), Helper::OtherUser);
    }

    #[test]
    fn a_socket_we_may_not_open_belongs_to_another_account() {
        // Root ignores file permissions, so this case can't be staged as root.
        if unsafe { libc::geteuid() } == 0 {
            return;
        }
        let dir = Scratch::new("other");
        let socket = dir.0.join("blockd.sock");
        let _listener = UnixListener::bind(&socket).unwrap();
        std::fs::set_permissions(&socket, std::fs::Permissions::from_mode(0o000)).unwrap();
        assert_eq!(sites(socket, Vec::new()).helper(), Helper::OtherUser);
    }

    #[test]
    fn connection_errors_map_to_states() {
        let yes = || true;
        let no = || false;
        let never = || -> bool { panic!("read only when the helper is silent") };
        assert_eq!(
            helper_state(ErrorKind::NotFound, no, never),
            Helper::NotInstalled
        );
        assert_eq!(
            helper_state(ErrorKind::ConnectionRefused, yes, no),
            Helper::Off
        );
        assert_eq!(
            helper_state(ErrorKind::NotFound, yes, yes),
            Helper::OtherUser
        );
        assert_eq!(
            helper_state(ErrorKind::PermissionDenied, never, never),
            Helper::OtherUser
        );
        assert_eq!(
            helper_state(ErrorKind::TimedOut, never, never),
            Helper::Error
        );
    }

    #[test]
    fn only_the_installed_app_reads_the_systems_unit_folders() {
        let test = PathBuf::from("/tmp/units");
        // The installed app ignores a test folder, even if one is set.
        let (units, wants) = helper_dirs(true, Some(test.clone()));
        assert!(units.contains(&PathBuf::from("/usr/lib/systemd/system")));
        assert_eq!(
            wants,
            [
                PathBuf::from("/etc/systemd/system"),
                PathBuf::from("/run/systemd/system")
            ]
        );
        assert_eq!(
            helper_dirs(false, Some(test.clone())),
            (vec![test.clone()], vec![test])
        );
        assert_eq!(helper_dirs(false, None), (vec![], vec![]));
    }

    #[test]
    fn a_helper_systemd_knows_for_another_account_blocks_the_click() {
        let list = "cloister-blockd@1000.service loaded inactive dead Cloister site blocker\n\
                    cloister-blockd@1001.service loaded activating auto-restart Cloister site blocker\n";
        assert_eq!(
            other_instance(list, 1000).as_deref(),
            Some("cloister-blockd@1001.service")
        );
        assert_eq!(
            other_instance(list, 1001).as_deref(),
            Some("cloister-blockd@1000.service")
        );
        assert_eq!(
            other_instance(
                "cloister-blockd@1000.service loaded active running x\n",
                1000
            ),
            None
        );
        assert_eq!(other_instance("", 1000), None);
        assert_eq!(
            list_args().last().map(String::as_str),
            Some("cloister-blockd@*")
        );
    }

    #[test]
    fn only_the_installed_app_talks_to_the_system_helper() {
        let some = Some(OsStr::new("x"));
        assert!(is_real_helper(None, None, false));
        // Any test override, a dry run or not, and any dev build: never.
        assert!(!is_real_helper(some, None, false));
        assert!(!is_real_helper(None, some, false));
        assert!(!is_real_helper(None, None, true));
        assert!(!is_real_helper(some, some, true));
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
    fn systemctl_failures_become_short_reasons_and_what_to_try_next() {
        let e = enable_failure("Failed to enable unit: Interactive authentication required.\n");
        assert_eq!(e.kind, "auth");
        assert!(e.message.contains("no password dialog"));
        assert_eq!(
            enable_failure("Failed to start unit: Access denied\n"),
            EnableError {
                kind: "auth",
                message: "The password request was cancelled or refused.".into()
            }
        );
        // Enabled, then the start failed: the helper's log says why; no boot promise.
        let crashed = enable_failure(
            "Created symlink '/etc/systemd/system/multi-user.target.wants/cloister-blockd@1000.service' → '/usr/lib/systemd/system/cloister-blockd@.service'.\n\
             Job for cloister-blockd@1000.service failed because the control process exited with error code.\n\
             See \"systemctl status cloister-blockd@1000.service\" for details.\n",
        );
        assert_eq!(crashed.kind, "start");
        assert!(crashed
            .message
            .starts_with("Job for cloister-blockd@1000.service failed"));
        assert!(!crashed.message.contains("restarts"));
        // Enabled, then the start's password prompt was cancelled: it starts at boot.
        let half = enable_failure("Created symlink …\nFailed to start unit: Access denied\n");
        assert_eq!(half.kind, "auth");
        assert!(half.message.contains("enabled, though"));
        assert_eq!(enable_failure("Unit file is masked.\n").kind, "failed");
        assert_eq!(enable_failure("one\ntwo\n").message, "two");
        assert_eq!(enable_failure("").message, "systemctl failed.");
    }
}
