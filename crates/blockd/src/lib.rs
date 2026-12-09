//! `cloister-blockd`: keeps a section of the hosts file in sync with the app's request, but
//! only while the app keeps renewing its lease. Started at boot, it first clears any section
//! left behind, so a crash, power loss or uninstall never leaves sites blocked.

use std::fs::{self, OpenOptions};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use cloister_blockproto::{
    normalize_domain, render, Request, Response, MAX_DOMAINS, MAX_LEASE_SECS,
};

#[derive(Debug, Clone)]
pub struct Config {
    pub hosts: PathBuf,
    pub socket: PathBuf,
    /// Owner of the socket; only this user (and root) may connect.
    pub allow_uid: Option<u32>,
}

#[derive(Default)]
struct Block {
    domains: Vec<String>,
    until: Option<Instant>,
}

pub struct Daemon {
    config: Config,
    state: Mutex<Block>,
}

/// Rewrite the hosts file in place (no rename, so only the file itself must be writable).
fn write_hosts(path: &Path, domains: &[String]) -> io::Result<()> {
    let current = fs::read_to_string(path)?;
    let next = render(&current, domains);
    if next != current {
        let mut f = OpenOptions::new().write(true).truncate(true).open(path)?;
        f.write_all(next.as_bytes())?;
        f.sync_all()?;
    }
    Ok(())
}

pub fn clear_hosts(path: &Path) -> io::Result<()> {
    write_hosts(path, &[])
}

impl Daemon {
    pub fn new(config: Config) -> io::Result<Arc<Self>> {
        clear_hosts(&config.hosts)?;
        Ok(Arc::new(Self {
            config,
            state: Mutex::new(Block::default()),
        }))
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Block> {
        self.state.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn status(&self, b: &Block) -> Response {
        let left = b
            .until
            .map_or(0, |u| u.saturating_duration_since(Instant::now()).as_secs());
        Response {
            ok: true,
            error: None,
            active: b.until.is_some(),
            domains: b.domains.len(),
            expires_in_secs: left,
        }
    }

    pub fn handle(&self, request: Request) -> Response {
        let mut b = self.lock();
        let result = match request {
            Request::Status => Ok(()),
            Request::Clear => {
                b.domains.clear();
                b.until = None;
                clear_hosts(&self.config.hosts).map_err(|e| e.to_string())
            }
            Request::Apply {
                domains,
                lease_secs,
            } => {
                let valid: Option<Vec<String>> = domains
                    .iter()
                    .map(|d| normalize_domain(d).filter(|n| n == d))
                    .collect();
                match valid {
                    None => Err("refused: a name is not a plain domain".to_owned()),
                    Some(_) if domains.len() > MAX_DOMAINS => {
                        Err("refused: too many names".to_owned())
                    }
                    Some(_) if lease_secs == 0 || lease_secs > MAX_LEASE_SECS => {
                        Err(format!("refused: lease must be 1..={MAX_LEASE_SECS} s"))
                    }
                    Some(mut valid) => {
                        valid.sort();
                        valid.dedup();
                        let written = if valid != b.domains || b.until.is_none() {
                            write_hosts(&self.config.hosts, &valid)
                        } else {
                            Ok(())
                        };
                        written.map_err(|e| e.to_string()).map(|()| {
                            b.domains = valid;
                            b.until = Some(Instant::now() + Duration::from_secs(lease_secs));
                        })
                    }
                }
            }
        };
        match result {
            Ok(()) => self.status(&b),
            Err(e) => Response {
                ok: false,
                error: Some(e),
                ..self.status(&b)
            },
        }
    }

    /// Clear the block if its lease ran out. Returns whether it did.
    pub fn sweep(&self) -> bool {
        let mut b = self.lock();
        if b.until.is_some_and(|u| Instant::now() >= u) {
            b.domains.clear();
            b.until = None;
            if let Err(e) = clear_hosts(&self.config.hosts) {
                eprintln!("cloister-blockd: could not clear hosts: {e}");
            }
            return true;
        }
        false
    }

    pub fn bind(&self) -> io::Result<UnixListener> {
        let path = &self.config.socket;
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let _ = fs::remove_file(path);
        let listener = UnixListener::bind(path)?;
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
        if let Some(uid) = self.config.allow_uid {
            std::os::unix::fs::chown(path, Some(uid), None)?;
        }
        Ok(listener)
    }

    fn serve_one(&self, stream: UnixStream) -> io::Result<()> {
        stream.set_read_timeout(Some(Duration::from_secs(5)))?;
        let mut line = String::new();
        BufReader::new(&stream).take(1 << 20).read_line(&mut line)?;
        let response = match serde_json::from_str::<Request>(&line) {
            Ok(r) => self.handle(r),
            Err(e) => Response {
                ok: false,
                error: Some(format!("bad request: {e}")),
                ..Response::default()
            },
        };
        let mut out = serde_json::to_string(&response).unwrap_or_default();
        out.push('\n');
        (&stream).write_all(out.as_bytes())
    }

    /// Accept connections forever; a sweeper thread enforces the lease.
    pub fn run(self: Arc<Self>, listener: UnixListener) -> io::Result<()> {
        let sweeper = Arc::clone(&self);
        std::thread::spawn(move || loop {
            sweeper.sweep();
            std::thread::sleep(Duration::from_millis(500));
        });
        for stream in listener.incoming() {
            match stream {
                Ok(s) => {
                    if let Err(e) = self.serve_one(s) {
                        eprintln!("cloister-blockd: {e}");
                    }
                }
                Err(e) => eprintln!("cloister-blockd: accept failed: {e}"),
            }
        }
        Ok(())
    }
}
