//! Enforcing the blocklist. Two interfaces, each with a real and a dry-run implementation:
//! - `SiteBlocker`: the `deepwork-blockd` helper (hosts file under a lease), or a log.
//! - `AppStopper`: SIGTERM to matching processes of this user, or a log.
//!
//! Crash safety: the helper drops the block when the lease is not renewed; this engine also
//! clears at startup and on exit. See docs/blocking-research.md.

use std::collections::VecDeque;
use std::fs::OpenOptions;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use deepwork_blockproto::{Request, Response, DEFAULT_SOCKET};
use deepwork_core::blocking::{procs, Enforcement, Helper, Plan, StoppedApp};

pub trait SiteBlocker: Send {
    fn apply(&mut self, domains: &[String], lease_secs: u64) -> Result<(), String>;
    fn clear(&mut self) -> Result<(), String>;
    fn helper(&mut self) -> Helper;
}

pub trait AppStopper: Send {
    fn stop(&mut self, pid: i32, app: &str) -> Result<(), String>;
}

/// Talks to `deepwork-blockd` over its Unix socket.
pub struct DaemonSites {
    socket: PathBuf,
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
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::NotFound | std::io::ErrorKind::ConnectionRefused
                ) =>
            {
                Helper::NotInstalled
            }
            Err(_) => Helper::Error,
        }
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
    lease_secs: u64,
    applied: Option<Vec<String>>,
    next_site_sync: Option<Instant>,
    next_scan: Option<Instant>,
    stopped: VecDeque<StoppedApp>,
    error: Option<String>,
    plan: Option<Plan>,
}

impl Engine {
    /// `DEEPWORK_BLOCKER=dry-run:<file>` logs instead of acting (tests).
    /// `DEEPWORK_BLOCKD_SOCKET` and `DEEPWORK_BLOCK_LEASE_SECS` point at a test daemon.
    /// `dev_log`: a dev build defaults to a dry run so it never touches the real helper (whose
    /// block belongs to the installed app) or closes your apps.
    pub fn from_env(dev_log: Option<PathBuf>) -> Self {
        let lease_secs = std::env::var("DEEPWORK_BLOCK_LEASE_SECS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(90);
        let (sites, apps): (Box<dyn SiteBlocker>, Box<dyn AppStopper>) =
            match std::env::var("DEEPWORK_BLOCKER")
                .ok()
                .and_then(|v| v.strip_prefix("dry-run:").map(PathBuf::from))
                .or(dev_log)
            {
                Some(log) => {
                    let d = DryRun { log };
                    let sites: Box<dyn SiteBlocker> =
                        match std::env::var_os("DEEPWORK_BLOCKD_SOCKET") {
                            Some(socket) => Box::new(DaemonSites {
                                socket: socket.into(),
                            }),
                            None => Box::new(d.clone()),
                        };
                    (sites, Box::new(d))
                }
                None => (
                    Box::new(DaemonSites {
                        socket: std::env::var_os("DEEPWORK_BLOCKD_SOCKET")
                            .map_or_else(|| PathBuf::from(DEFAULT_SOCKET), PathBuf::from),
                    }),
                    Box::new(SignalStopper),
                ),
            };
        Self {
            sites,
            apps,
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
            // Not installed is the normal case without the helper.
            if self.sites.helper() != Helper::NotInstalled {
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
