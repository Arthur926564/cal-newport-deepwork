//! Runs the real daemon against a temporary hosts file and socket: no root, no /etc.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::time::Duration;

use deepwork_blockd::{Config, Daemon};
use deepwork_blockproto::{Request, Response, BEGIN};

const ORIGINAL: &str = "127.0.0.1 localhost\n::1 localhost\n";

fn setup() -> (tempfile::TempDir, Config) {
    let dir = tempfile::tempdir().unwrap();
    let hosts = dir.path().join("hosts");
    std::fs::write(&hosts, ORIGINAL).unwrap();
    let config = Config {
        hosts,
        socket: dir.path().join("run/blockd.sock"),
        allow_uid: None,
    };
    (dir, config)
}

fn ask(config: &Config, request: &Request) -> Response {
    let mut s = UnixStream::connect(&config.socket).unwrap();
    let mut line = serde_json::to_string(request).unwrap();
    line.push('\n');
    s.write_all(line.as_bytes()).unwrap();
    let mut out = String::new();
    BufReader::new(s).read_line(&mut out).unwrap();
    serde_json::from_str(&out).unwrap()
}

fn hosts(config: &Config) -> String {
    std::fs::read_to_string(&config.hosts).unwrap()
}

#[test]
fn applies_renews_clears_and_expires_over_the_socket() {
    let (_dir, config) = setup();
    let daemon = Daemon::new(config.clone()).unwrap();
    let listener = daemon.bind().unwrap();
    std::thread::spawn(move || daemon.run(listener));

    let apply = |lease| Request::Apply {
        domains: vec!["reddit.com".into(), "www.reddit.com".into()],
        lease_secs: lease,
    };
    let r = ask(&config, &apply(60));
    assert!(r.ok && r.active && r.domains == 2, "{r:?}");
    assert!(hosts(&config).contains("0.0.0.0 www.reddit.com"));
    assert!(hosts(&config).starts_with(ORIGINAL));

    assert!(ask(&config, &Request::Clear).ok);
    assert_eq!(hosts(&config), ORIGINAL);

    // The app "crashes": nobody renews a 1 s lease.
    assert!(ask(&config, &apply(1)).ok);
    assert!(hosts(&config).contains(BEGIN));
    std::thread::sleep(Duration::from_millis(2_000));
    assert_eq!(hosts(&config), ORIGINAL, "lease expiry removes the block");
    assert!(!ask(&config, &Request::Status).active);
}

#[test]
fn refuses_anything_but_plain_domains() {
    let (_dir, config) = setup();
    let daemon = Daemon::new(config.clone()).unwrap();
    for domains in [
        vec!["1.2.3.4".to_owned()],
        vec!["a.com\n1.2.3.4 bank.com".into()],
        vec!["UPPER.com".into()],
    ] {
        let r = daemon.handle(Request::Apply {
            domains,
            lease_secs: 30,
        });
        assert!(!r.ok);
    }
    assert!(
        !daemon
            .handle(Request::Apply {
                domains: vec!["a.com".into()],
                lease_secs: 10_000
            })
            .ok
    );
    assert_eq!(hosts(&config), ORIGINAL);
}

#[test]
fn starting_clears_a_section_left_by_a_crash() {
    let (_dir, config) = setup();
    let stale = deepwork_blockproto::render(ORIGINAL, &["x.com".into()]);
    std::fs::write(&config.hosts, stale).unwrap();
    let _daemon = Daemon::new(config.clone()).unwrap();
    assert_eq!(hosts(&config), ORIGINAL);
}

#[test]
fn sweep_only_clears_expired_leases() {
    let (_dir, config) = setup();
    let daemon = Daemon::new(config.clone()).unwrap();
    daemon.handle(Request::Apply {
        domains: vec!["a.com".into()],
        lease_secs: 30,
    });
    assert!(!daemon.sweep());
    assert!(hosts(&config).contains("a.com"));
}
