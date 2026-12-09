//! Shared by the app and `cloister-blockd`: what a valid blocked name is, how the hosts
//! section looks, and the request/response protocol (one JSON object per line).

use serde::{Deserialize, Serialize};

pub const BEGIN: &str = "# BEGIN cloister-blockd (managed, do not edit)";
pub const END: &str = "# END cloister-blockd";
/// The markers used before the app was renamed (D26). A section between them is ours too:
/// stripping it lets the new helper clear a block the old one left behind.
const LEGACY: [(&str, &str); 1] = [(
    "# BEGIN deepwork-blockd (managed, do not edit)",
    "# END deepwork-blockd",
)];
pub const MAX_DOMAINS: usize = 2000;
pub const MAX_LEASE_SECS: u64 = 300;
pub const DEFAULT_SOCKET: &str = "/run/cloister-blockd/blockd.sock";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Request {
    /// Block exactly these names until `lease_secs` from now (a renewal is the same call).
    Apply {
        domains: Vec<String>,
        lease_secs: u64,
    },
    Clear,
    Status,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Response {
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    pub active: bool,
    pub domains: usize,
    pub expires_in_secs: u64,
}

/// Normalise user input ("https://www.YouTube.com/watch?v=1", "*.reddit.com") to a host
/// name, or `None` if it is not a plain DNS name. IP addresses are refused.
pub fn normalize_domain(input: &str) -> Option<String> {
    let mut s = input.trim().to_ascii_lowercase();
    if let Some(i) = s.find("://") {
        s = s[i + 3..].to_owned();
    }
    s = s.split(['/', '?', '#']).next()?.to_owned();
    if let Some(at) = s.rfind('@') {
        s = s[at + 1..].to_owned();
    }
    if let Some((host, port)) = s.rsplit_once(':') {
        if port.chars().all(|c| c.is_ascii_digit()) {
            s = host.to_owned();
        }
    }
    let s = s.trim_start_matches("*.").trim_end_matches('.').to_owned();
    let labels: Vec<&str> = s.split('.').collect();
    let valid_label = |l: &&str| {
        !l.is_empty()
            && l.len() <= 63
            && !l.starts_with('-')
            && !l.ends_with('-')
            && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    };
    let is_ip = labels.iter().all(|l| l.chars().all(|c| c.is_ascii_digit()));
    (s.len() <= 253 && labels.len() >= 2 && labels.iter().all(valid_label) && !is_ip).then_some(s)
}

/// Hosts files have no wildcards: block the common prefixes of a bare domain too.
pub fn expand(domains: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for d in domains.iter().filter_map(|d| normalize_domain(d)) {
        let bare = d.strip_prefix("www.").unwrap_or(&d).to_owned();
        out.push(d.clone());
        if bare.split('.').count() == 2 {
            out.push(bare.clone());
            out.push(format!("www.{bare}"));
            out.push(format!("m.{bare}"));
        }
    }
    out.sort();
    out.dedup();
    out
}

/// `hosts` without our section, current or legacy (and without the blank line we add
/// before it).
pub fn strip_section(hosts: &str) -> String {
    let markers = || std::iter::once((BEGIN, END)).chain(LEGACY);
    let mut out = String::with_capacity(hosts.len());
    let mut inside: Option<&str> = None;
    for line in hosts.lines() {
        let line_t = line.trim();
        if let Some(end) = inside {
            if line_t == end {
                inside = None;
            }
            continue;
        }
        if let Some((_, end)) = markers().find(|(begin, _)| line_t == *begin) {
            inside = Some(end);
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    while out.ends_with("\n\n") {
        out.pop();
    }
    out
}

/// `hosts` with our section replaced by one blocking `domains` (already validated).
pub fn render(hosts: &str, domains: &[String]) -> String {
    let mut out = strip_section(hosts);
    if domains.is_empty() {
        return out;
    }
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    out.push('\n');
    out.push_str(BEGIN);
    out.push('\n');
    for d in domains {
        out.push_str(&format!("0.0.0.0 {d}\n:: {d}\n"));
    }
    out.push_str(END);
    out.push('\n');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalises_what_people_paste() {
        let n = |s| normalize_domain(s);
        assert_eq!(
            n("https://www.YouTube.com/watch?v=1").as_deref(),
            Some("www.youtube.com")
        );
        assert_eq!(n("*.reddit.com").as_deref(), Some("reddit.com"));
        assert_eq!(
            n("news.ycombinator.com:443").as_deref(),
            Some("news.ycombinator.com")
        );
        assert_eq!(n("user@x.com").as_deref(), Some("x.com"));
        for bad in [
            "localhost",
            "127.0.0.1",
            "exa mple.com",
            "-a.com",
            "",
            "a..b",
            "x.com\n1.2.3.4 y",
        ] {
            assert_eq!(n(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn expands_bare_domains() {
        assert_eq!(
            expand(&[
                "youtube.com".into(),
                "news.ycombinator.com".into(),
                "bad".into()
            ]),
            [
                "m.youtube.com",
                "news.ycombinator.com",
                "www.youtube.com",
                "youtube.com"
            ]
        );
        assert_eq!(
            expand(&["www.reddit.com".into()]),
            ["m.reddit.com", "reddit.com", "www.reddit.com"]
        );
    }

    #[test]
    fn renders_and_strips_only_our_section() {
        let original = "127.0.0.1 localhost\n::1 localhost\n";
        let blocked = render(original, &["a.com".into()]);
        assert!(blocked.starts_with(original));
        assert!(blocked.contains("0.0.0.0 a.com\n:: a.com\n"));
        assert_eq!(strip_section(&blocked), original);
        assert_eq!(render(&blocked, &[]), original);
        // Idempotent, and tolerant of a file without a final newline.
        assert_eq!(render(&blocked, &["a.com".into()]), blocked);
        let no_newline = render("127.0.0.1 localhost", &["a.com".into()]);
        assert!(no_newline.starts_with("127.0.0.1 localhost\n\n# BEGIN"));
    }

    #[test]
    fn strips_the_section_left_by_the_old_helper() {
        let original = "127.0.0.1 localhost\n";
        let legacy = format!(
            "{original}\n# BEGIN deepwork-blockd (managed, do not edit)\n0.0.0.0 a.com\n\
             :: a.com\n# END deepwork-blockd\n"
        );
        assert_eq!(strip_section(&legacy), original);
        let both = render(&legacy, &["b.com".into()]);
        assert!(!both.contains("deepwork") && both.contains("0.0.0.0 b.com"));
        assert_eq!(render(&both, &[]), original);
    }

    #[test]
    fn protocol_round_trip() {
        let r: Request =
            serde_json::from_str(r#"{"op":"apply","domains":["a.com"],"leaseSecs":90}"#).unwrap();
        assert_eq!(
            r,
            Request::Apply {
                domains: vec!["a.com".into()],
                lease_secs: 90
            }
        );
        assert_eq!(
            serde_json::to_string(&Request::Clear).unwrap(),
            r#"{"op":"clear"}"#
        );
        let resp: Response =
            serde_json::from_str(r#"{"ok":true,"active":false,"domains":0,"expiresInSecs":0}"#)
                .unwrap();
        assert!(resp.ok && resp.error.is_none());
    }
}
