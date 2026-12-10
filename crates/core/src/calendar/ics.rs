//! Reading a timetable from an iCalendar (.ics) file: every timed event becomes concrete
//! occurrences in the app's local time. Pure: the caller gives the time zone and the range.
//!
//! `icalendar` reads the file (unfolding, parameters, text unescaping); `rrule` expands RRULE
//! only. EXDATE, RDATE, RECURRENCE-ID overrides, UNTIL and cancellations are applied here,
//! because rrule reads a non-UTC UNTIL in the machine's zone and matches EXDATE by exact
//! instant only.

use std::collections::{BTreeMap, BTreeSet};
use std::str::FromStr;

use chrono::{DateTime, Duration, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Timelike, Utc};
use icalendar::parser::{read_calendar, unfold, Component, Property};
use rrule::{RRule, Unvalidated};

/// Most occurrences one file may hold (a term of lectures is a few hundred).
pub const MAX_OCCURRENCES: usize = 5000;

/// One occurrence of one event, in the app's local time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Occurrence {
    pub uid: String,
    /// The occurrence's original start, as a RECURRENCE-ID would name it.
    pub occurrence: String,
    pub start: NaiveDateTime,
    pub end: NaiveDateTime,
    /// "SUMMARY · LOCATION".
    pub title: String,
}

/// Events left out, by reason.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Skipped {
    pub all_day: u32,
    pub cancelled: u32,
    /// No end, or under a minute once rounded to minutes.
    pub no_length: u32,
    pub unreadable: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Parsed {
    /// The calendar's own name (X-WR-CALNAME).
    pub name: Option<String>,
    /// Sorted by start, then title.
    pub occurrences: Vec<Occurrence>,
    pub skipped: Skipped,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    NotACalendar,
    TooLarge,
}

/// A DATE-TIME or DATE value as the file gives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum When {
    /// No zone: the same wall time wherever you are (and in the app's zone).
    Floating(NaiveDateTime),
    /// UTC (trailing Z) or a known TZID.
    Zoned(DateTime<chrono_tz::Tz>),
    Date(NaiveDate),
}

impl When {
    /// The key a RECURRENCE-ID or EXDATE uses for the same occurrence.
    fn key(self) -> String {
        match self {
            When::Floating(n) => n.format("%Y%m%dT%H%M%S").to_string(),
            When::Zoned(z) => z.with_timezone(&Utc).format("%Y%m%dT%H%M%SZ").to_string(),
            When::Date(d) => d.format("%Y%m%d").to_string(),
        }
    }

    /// The date of this time in its own zone (to match a DATE-valued EXDATE).
    fn own_date(self) -> NaiveDate {
        match self {
            When::Floating(n) => n.date(),
            When::Zoned(z) => z.date_naive(),
            When::Date(d) => d,
        }
    }

    /// Local wall time in the app's zone, rounded down to the minute.
    fn local<Tz: TimeZone>(self, tz: &Tz) -> NaiveDateTime {
        let n = match self {
            When::Floating(n) => n,
            When::Zoned(z) => z.with_timezone(tz).naive_local(),
            When::Date(d) => d.and_time(NaiveTime::MIN),
        };
        n.with_second(0)
            .and_then(|n| n.with_nanosecond(0))
            .unwrap_or(n)
    }

    fn plus(self, d: Duration) -> When {
        match self {
            When::Floating(n) => When::Floating(n + d),
            // Instants: an hour-long lecture lasts an hour across a clock change.
            When::Zoned(z) => When::Zoned(z + d),
            When::Date(x) => When::Date(x + d),
        }
    }
}

/// Reads properties by name, whatever their case.
fn props<'a>(c: &'a Component<'a>, name: &'a str) -> impl Iterator<Item = &'a Property<'a>> {
    c.properties
        .iter()
        .filter(move |p| p.name.as_str().eq_ignore_ascii_case(name))
}

fn prop<'a>(c: &'a Component<'a>, name: &'a str) -> Option<&'a Property<'a>> {
    props(c, name).next()
}

fn param<'a>(p: &'a Property<'a>, key: &str) -> Option<&'a str> {
    p.params
        .iter()
        .find(|x| x.key.as_str().eq_ignore_ascii_case(key))
        .and_then(|x| x.val.as_ref().map(|v| v.as_str()))
}

fn text(c: &Component<'_>, name: &str) -> String {
    prop(c, name)
        .map(|p| {
            p.val
                .as_str()
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        })
        .unwrap_or_default()
}

/// A time zone by name: an IANA name, or one ending in one ("/mozilla.org/…/Europe/Zurich").
fn zone(name: &str) -> Option<chrono_tz::Tz> {
    let name = name.trim().trim_matches('"');
    if let Ok(z) = chrono_tz::Tz::from_str(name) {
        return Some(z);
    }
    let parts: Vec<&str> = name.split('/').filter(|s| !s.is_empty()).collect();
    (1..parts.len()).find_map(|i| chrono_tz::Tz::from_str(&parts[i..].join("/")).ok())
}

/// Reads time values, noting zones it doesn't know (Outlook's Windows names).
struct Times {
    unknown_zones: BTreeSet<String>,
}

impl Times {
    /// One value: "20260914T091500", "…Z", or "20260914".
    fn value(&mut self, raw: &str, tzid: Option<&str>, date: bool) -> Option<When> {
        let raw = raw.trim();
        if date || (raw.len() == 8 && !raw.contains('T')) {
            return NaiveDate::parse_from_str(raw, "%Y%m%d")
                .ok()
                .map(When::Date);
        }
        if let Some(utc) = raw.strip_suffix('Z').or_else(|| raw.strip_suffix('z')) {
            let n = NaiveDateTime::parse_from_str(utc, "%Y%m%dT%H%M%S").ok()?;
            return Some(When::Zoned(chrono_tz::UTC.from_utc_datetime(&n)));
        }
        let n = NaiveDateTime::parse_from_str(raw, "%Y%m%dT%H%M%S").ok()?;
        match tzid {
            None => Some(When::Floating(n)),
            Some(name) => match zone(name) {
                // In a clock change's gap, the first valid instant after it.
                Some(z) => Some(When::Zoned(
                    z.from_local_datetime(&n)
                        .earliest()
                        .unwrap_or_else(|| z.from_utc_datetime(&(n - z_offset(z, n)))),
                )),
                None => {
                    self.unknown_zones.insert(name.trim_matches('"').to_owned());
                    Some(When::Floating(n))
                }
            },
        }
    }

    /// All values of a property (EXDATE and RDATE may list several, comma separated).
    fn values(&mut self, p: &Property<'_>) -> Vec<Option<When>> {
        let tzid = param(p, "TZID");
        let date = param(p, "VALUE").is_some_and(|v| v.eq_ignore_ascii_case("DATE"));
        let period = param(p, "VALUE").is_some_and(|v| v.eq_ignore_ascii_case("PERIOD"));
        p.val
            .as_str()
            .split(',')
            .map(|v| {
                if period || v.contains('/') {
                    None
                } else {
                    self.value(v, tzid, date)
                }
            })
            .collect()
    }

    fn one(&mut self, p: &Property<'_>) -> Option<When> {
        self.values(p).into_iter().next().flatten()
    }
}

/// The zone's standard offset around `n` (for a time in a clock change's gap).
fn z_offset(z: chrono_tz::Tz, n: NaiveDateTime) -> Duration {
    use chrono::Offset;
    let probe = z.from_utc_datetime(&n);
    Duration::seconds(i64::from(probe.offset().fix().local_minus_utc()))
}

/// "PT1H30M", "P1D", "P1W", "-PT15M".
fn duration(raw: &str) -> Option<Duration> {
    let raw = raw.trim();
    let (sign, rest) = match raw.strip_prefix('-') {
        Some(r) => (-1, r),
        None => (1, raw.strip_prefix('+').unwrap_or(raw)),
    };
    let rest = rest.strip_prefix('P')?;
    let mut total = 0i64;
    let mut number = String::new();
    let mut in_time = false;
    for ch in rest.chars() {
        match ch {
            'T' => in_time = true,
            '0'..='9' => number.push(ch),
            unit => {
                let n: i64 = number.parse().ok()?;
                number.clear();
                total += n * match (unit, in_time) {
                    ('W', false) => 7 * 86_400,
                    ('D', false) => 86_400,
                    ('H', true) => 3600,
                    ('M', true) => 60,
                    ('S', true) => 1,
                    _ => return None,
                };
            }
        }
    }
    number.is_empty().then(|| Duration::seconds(sign * total))
}

/// When a series stops (inclusive, RFC 5545): a date, an instant, or a floating wall time.
#[derive(Debug, Clone, Copy)]
enum Until {
    Date(NaiveDate),
    Instant(DateTime<Utc>),
    Wall(NaiveDateTime),
}

impl Until {
    fn keeps(self, start: When) -> bool {
        match (self, start) {
            (Until::Date(d), s) => s.own_date() <= d,
            (Until::Instant(i), When::Zoned(z)) => z.with_timezone(&Utc) <= i,
            (Until::Instant(i), When::Floating(n)) => n <= i.naive_utc(),
            (Until::Wall(w), When::Floating(n)) => n <= w,
            (Until::Wall(w), When::Zoned(z)) => z.naive_local() <= w,
            (_, When::Date(d)) => d <= self.date(),
        }
    }

    fn date(self) -> NaiveDate {
        match self {
            Until::Date(d) => d,
            Until::Instant(i) => i.date_naive(),
            Until::Wall(w) => w.date(),
        }
    }
}

/// The RRULE without UNTIL, and UNTIL apart.
fn split_until(rule: &str) -> (String, Option<Until>) {
    let rule = rule.trim();
    let rule = rule
        .strip_prefix("RRULE:")
        .or_else(|| rule.strip_prefix("rrule:"))
        .unwrap_or(rule);
    let mut until = None;
    let rest: Vec<&str> = rule
        .split(';')
        .filter(|part| {
            let Some(v) = part
                .split_once('=')
                .filter(|(k, _)| k.trim().eq_ignore_ascii_case("UNTIL"))
                .map(|(_, v)| v.trim())
            else {
                return true;
            };
            until = if let Some(utc) = v.strip_suffix('Z') {
                NaiveDateTime::parse_from_str(utc, "%Y%m%dT%H%M%S")
                    .ok()
                    .map(|n| Until::Instant(n.and_utc()))
            } else if v.len() == 8 {
                NaiveDate::parse_from_str(v, "%Y%m%d").ok().map(Until::Date)
            } else {
                NaiveDateTime::parse_from_str(v, "%Y%m%dT%H%M%S")
                    .ok()
                    .map(Until::Wall)
            };
            false
        })
        .collect();
    (rest.join(";"), until)
}

/// The starts an RRULE gives from `start`, between `from` and `to` (wall times, generous:
/// the caller filters exactly). `None` when rrule can't read or build the rule.
fn expand<Tz: TimeZone>(
    rule: &str,
    start: When,
    from: NaiveDateTime,
    to: NaiveDateTime,
    tz: &Tz,
) -> Option<Result<Vec<When>, ParseError>> {
    let (rule, until) = split_until(rule);
    // Floating times are the app's local time: a UTC UNTIL (Outlook writes the last start in
    // UTC) is compared in that zone.
    let until = until.map(|u| match (u, start) {
        (Until::Instant(i), When::Floating(_)) => Until::Wall(i.with_timezone(tz).naive_local()),
        _ => u,
    });
    let parsed: RRule<Unvalidated> = rule.parse().ok()?;
    // Floating times are expanded as wall clock on UTC, so nothing depends on the machine's
    // zone; zoned ones in their own zone (rrule keeps the wall time across clock changes).
    let (zone, dtstart) = match start {
        When::Floating(n) => (chrono_tz::UTC, n),
        When::Zoned(z) => (z.timezone(), z.naive_local()),
        When::Date(_) => return None,
    };
    let rz = rrule::Tz::Tz(zone);
    let at = |n: NaiveDateTime| {
        rz.from_local_datetime(&n)
            .earliest()
            .unwrap_or_else(|| rz.from_utc_datetime(&n))
    };
    let set = parsed.build(at(dtstart)).ok()?;
    let result = set
        .after(at(from))
        .before(at(to))
        .all(u16::try_from(MAX_OCCURRENCES + 1).unwrap_or(u16::MAX));
    if result.limited || result.dates.len() > MAX_OCCURRENCES {
        return Some(Err(ParseError::TooLarge));
    }
    let starts = result
        .dates
        .into_iter()
        .map(|d| match start {
            When::Floating(_) => When::Floating(d.naive_utc()),
            _ => When::Zoned(d.with_timezone(&zone)),
        })
        .filter(|s| until.is_none_or(|u| u.keeps(*s)))
        .collect();
    Some(Ok(starts))
}

/// What one VEVENT says, before expansion.
struct Event {
    start: When,
    length: Option<Duration>,
    title: String,
    cancelled: bool,
}

fn title(c: &Component<'_>) -> String {
    let summary = text(c, "SUMMARY");
    let summary = if summary.is_empty() {
        "Untitled".to_owned()
    } else {
        summary
    };
    match text(c, "LOCATION") {
        l if l.is_empty() => summary,
        l => format!("{summary} · {l}"),
    }
}

/// Every timed occurrence in `ics` whose local start lies in `[from, to)` (app zone).
pub fn parse<Tz: TimeZone>(
    ics: &str,
    tz: &Tz,
    from: NaiveDateTime,
    to: NaiveDateTime,
) -> Result<Parsed, ParseError> {
    let unfolded = unfold(ics.trim_start_matches('\u{feff}'));
    let cal = read_calendar(&unfolded).map_err(|_| ParseError::NotACalendar)?;
    let mut events: Vec<&Component<'_>> = Vec::new();
    let mut seen_calendar = false;
    for c in &cal.components {
        if c.name.as_str().eq_ignore_ascii_case("VEVENT") {
            events.push(c);
        }
        seen_calendar |= c.name.as_str().eq_ignore_ascii_case("VEVENT")
            || c.name.as_str().eq_ignore_ascii_case("VTIMEZONE");
    }
    if !seen_calendar && cal.properties.is_empty() {
        return Err(ParseError::NotACalendar);
    }
    let name = cal
        .properties
        .iter()
        .find(|p| p.name.as_str().eq_ignore_ascii_case("X-WR-CALNAME"))
        .map(|p| p.val.as_str().trim().to_owned())
        .filter(|n| !n.is_empty());

    let mut times = Times {
        unknown_zones: BTreeSet::new(),
    };
    let mut skipped = Skipped::default();
    let mut warnings = Vec::new();
    // (uid, occurrence key) → occurrence; overrides replace by key, last one wins.
    let mut out: BTreeMap<(String, String), (When, Duration, String)> = BTreeMap::new();
    let mut overrides: Vec<(String, String, Event)> = Vec::new();
    // Series left out (cancelled, all-day, …): their moved occurrences go too.
    let mut dropped: BTreeSet<String> = BTreeSet::new();

    for c in &events {
        let Some(start) = prop(c, "DTSTART").and_then(|p| times.one(p)) else {
            skipped.unreadable += 1;
            continue;
        };
        let uid = match text(c, "UID") {
            u if u.is_empty() => format!(
                "{}|{}",
                text(c, "SUMMARY"),
                prop(c, "DTSTART").map_or("", |p| p.val.as_str())
            ),
            u => u,
        };
        let end = prop(c, "DTEND").and_then(|p| times.one(p));
        let length = match (end, prop(c, "DURATION")) {
            (Some(e), _) => Some(match (start, e) {
                (When::Zoned(s), When::Zoned(e)) => e.with_timezone(&Utc) - s.with_timezone(&Utc),
                (s, e) => e.local(&Utc) - s.local(&Utc),
            }),
            (None, Some(d)) => duration(d.val.as_str()),
            (None, None) => None,
        };
        let event = Event {
            start,
            length,
            title: title(c),
            cancelled: text(c, "STATUS").eq_ignore_ascii_case("CANCELLED"),
        };
        if let Some(rid) = prop(c, "RECURRENCE-ID") {
            match times.one(rid) {
                Some(original) => overrides.push((uid, original.key(), event)),
                None => skipped.unreadable += 1,
            }
            continue;
        }
        if event.cancelled {
            skipped.cancelled += 1;
            dropped.insert(uid);
            continue;
        }
        if matches!(start, When::Date(_)) {
            skipped.all_day += 1;
            dropped.insert(uid);
            continue;
        }
        let Some(length) = event.length.filter(|l| *l >= Duration::minutes(1)) else {
            skipped.no_length += 1;
            dropped.insert(uid);
            continue;
        };

        // Expansion runs on wall times a day wider than asked: zones differ by under a day.
        let margin = Duration::days(2);
        let mut starts = vec![start];
        if let Some(rule) = prop(c, "RRULE") {
            match expand(rule.val.as_str(), start, from - margin, to + margin, tz) {
                Some(Ok(s)) => starts = s,
                Some(Err(e)) => return Err(e),
                None => {
                    skipped.unreadable += 1;
                    dropped.insert(uid.clone());
                    warnings.push(format!(
                        "\"{}\" repeats in a way Cloister can't read, so it was left out.",
                        event.title
                    ));
                    continue;
                }
            }
        }
        for p in props(c, "RDATE") {
            // Timed values only: a DATE or a PERIOD isn't a lecture time.
            for v in times.values(p) {
                if let Some(w @ (When::Floating(_) | When::Zoned(_))) = v {
                    starts.push(w);
                }
            }
        }
        let mut excluded_keys = BTreeSet::new();
        let mut excluded_dates = BTreeSet::new();
        for p in props(c, "EXDATE") {
            for v in times.values(p).into_iter().flatten() {
                match v {
                    When::Date(d) => excluded_dates.insert(d),
                    w => excluded_keys.insert(w.key()),
                };
            }
        }
        for s in starts {
            if excluded_keys.contains(&s.key()) || excluded_dates.contains(&s.own_date()) {
                continue;
            }
            // Past one-off events (a whole calendar's history) don't count against the limit.
            let local = s.local(tz);
            if local < from - margin || local >= to + margin {
                continue;
            }
            out.insert((uid.clone(), s.key()), (s, length, event.title.clone()));
            if out.len() > MAX_OCCURRENCES {
                return Err(ParseError::TooLarge);
            }
        }
    }

    for (uid, key, event) in overrides {
        if dropped.contains(&uid) {
            continue;
        }
        if event.cancelled {
            if out.remove(&(uid, key)).is_some() {
                skipped.cancelled += 1;
            }
            continue;
        }
        let length = event
            .length
            .or_else(|| out.get(&(uid.clone(), key.clone())).map(|o| o.1));
        match (event.start, length) {
            (When::Date(_), _) => {
                out.remove(&(uid, key));
                skipped.all_day += 1;
            }
            (s, Some(l)) if l >= Duration::minutes(1) => {
                out.insert((uid, key), (s, l, event.title));
            }
            _ => {
                out.remove(&(uid, key));
                skipped.no_length += 1;
            }
        }
    }

    let mut occurrences: Vec<Occurrence> = Vec::new();
    for ((uid, key), (start, length, title)) in out {
        let local_start = start.local(tz);
        if local_start < from || local_start >= to {
            continue;
        }
        let local_end = start.plus(length).local(tz);
        // Under a minute once rounded, or folded back by a clock change.
        if local_end <= local_start {
            skipped.no_length += 1;
            continue;
        }
        occurrences.push(Occurrence {
            uid,
            occurrence: key,
            start: local_start,
            end: local_end,
            title,
        });
    }
    if occurrences.len() > MAX_OCCURRENCES {
        return Err(ParseError::TooLarge);
    }
    occurrences.sort_by(|a, b| (a.start, &a.title).cmp(&(b.start, &b.title)));
    for z in &times.unknown_zones {
        warnings.push(format!(
            "Times in the \"{z}\" time zone were read as your own local time."
        ));
    }
    Ok(Parsed {
        name,
        occurrences,
        skipped,
        warnings,
    })
}

#[cfg(test)]
mod tests;
