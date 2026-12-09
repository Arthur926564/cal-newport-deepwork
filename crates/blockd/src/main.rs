//! Usage: cloister-blockd [--hosts PATH] [--socket PATH] [--allow-uid UID] [--clear]
//! `--clear` removes the managed section and exits (used by systemd ExecStopPost).

use std::path::PathBuf;
use std::process::ExitCode;

use cloister_blockd::{clear_hosts, Config, Daemon};
use cloister_blockproto::DEFAULT_SOCKET;

fn main() -> ExitCode {
    let mut config = Config {
        hosts: PathBuf::from("/etc/hosts"),
        socket: PathBuf::from(DEFAULT_SOCKET),
        allow_uid: None,
    };
    let mut clear_only = false;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or(format!("{arg} needs a value"));
        let parsed: Result<(), String> = match arg.as_str() {
            "--hosts" => value().map(|v| config.hosts = v.into()),
            "--socket" => value().map(|v| config.socket = v.into()),
            "--allow-uid" => value().and_then(|v| {
                v.parse()
                    .map(|u| config.allow_uid = Some(u))
                    .map_err(|_| "bad uid".into())
            }),
            "--clear" => {
                clear_only = true;
                Ok(())
            }
            other => Err(format!("unknown argument {other}")),
        };
        if let Err(e) = parsed {
            eprintln!("cloister-blockd: {e}");
            return ExitCode::from(2);
        }
    }
    if clear_only {
        return match clear_hosts(&config.hosts) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("cloister-blockd: {e}");
                ExitCode::FAILURE
            }
        };
    }
    let result = Daemon::new(config).and_then(|d| {
        let listener = d.bind()?;
        d.run(listener)
    });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("cloister-blockd: {e}");
            ExitCode::FAILURE
        }
    }
}
