//! Antigravity quota, read from its CLI: `agy usage --json`.
//!
//! Antigravity has no folder of readings to follow like a Claude config dir,
//! so the source is the CLI's own quota command. It needs no sign-in handling
//! here (the CLI owns it) and no network access from this app. The JSON, as
//! the CLI prints it:
//!
//! ```text
//! {"status":"SUCCESS","command":{"name":"usage","data":{"groups":[
//!   {"name":"Gemini Models","buckets":[
//!     {"window":"weekly","remaining_fraction":0.9996,"reset_time":"2026-12-13T09:28:50Z"},
//!     {"window":"5h","remaining_fraction":0.9985,"reset_time":"2026-12-06T14:28:50Z"}]},
//!   {"name":"Claude and GPT models","buckets":[…]}]}}}
//! ```
//!
//! The rules:
//!
//! * **One group, one reading.** The groups share nothing (each has its own
//!   weekly and 5-hour limit), so each is its own row: Gemini's is
//!   "Antigravity", the third-party models' (Claude, GPT) is "Antigravity+".
//! * **Remaining, not used.** The CLI reports the fraction left; the
//!   reading is `100 - remaining`, rounded, never below 0 or above 100.
//! * **A reset of 1970-01-01 is "not started"**, the CLI's way of saying the
//!   window hasn't begun: no reset time, never a date in 1970.
//! * **A group with no bucket we know is no data**, not a zero.
//! * **These never reach the device.** They are listed in the app only; the
//!   board keeps showing the account its selector chose.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc;
use std::time::Duration;

use serde_json::Value;

/// How long a quota command may run before it is given up on.
pub const TIMEOUT: Duration = Duration::from_secs(20);
/// How often the quota is read.
pub const POLL_SECS: i64 = 300;

/// One quota group's numbers, in the shape the list shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtraUsage {
    /// "Antigravity" (the Gemini group) or "Antigravity+" (the third-party models).
    pub name: String,
    /// The 5-hour window's % used.
    pub session_pct: Option<u32>,
    /// The weekly window's % used.
    pub week_pct: Option<u32>,
    /// Unix seconds the 5-hour window resets (`None`: not started).
    pub session_resets_at: Option<i64>,
    /// Unix seconds the weekly window resets (`None`: not started).
    pub week_resets_at: Option<i64>,
    /// Unix seconds this was read.
    pub read_at: i64,
}

/// Why a read gave nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// No `agy` binary was found.
    NotInstalled,
    /// The command failed, timed out or printed something unexpected.
    Failed(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::NotInstalled => f.write_str("the agy command wasn't found"),
            Error::Failed(why) => write!(f, "agy usage failed: {why}"),
        }
    }
}

/// Where `agy` lives: the usual install folders first (an app started from
/// the Dock has no shell PATH), then `PATH`.
pub fn find(home: &Path) -> Option<PathBuf> {
    let fixed = [
        home.join(".local/bin/agy"),
        home.join(".antigravity/antigravity/bin/agy"),
        PathBuf::from("/opt/homebrew/bin/agy"),
        PathBuf::from("/usr/local/bin/agy"),
    ];
    let on_path = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).map(|d| d.join("agy")).collect::<Vec<_>>())
        .unwrap_or_default();
    // A dangling symlink (a moved app bundle) isn't a binary: `is_file`
    // follows it.
    fixed.into_iter().chain(on_path).find(|p| p.is_file())
}

/// Run `agy usage --json` and read it. Blocking; call it off the async loop.
pub fn poll(agy: &Path, now: i64) -> Result<Vec<ExtraUsage>, Error> {
    let (tx, rx) = mpsc::channel();
    let agy = agy.to_owned();
    std::thread::spawn(move || {
        let _ = tx.send(Command::new(agy).args(["usage", "--json"]).stdin(std::process::Stdio::null()).output());
    });
    let out = rx
        .recv_timeout(TIMEOUT)
        .map_err(|_| Error::Failed("timed out".into()))?
        .map_err(|e| Error::Failed(e.to_string()))?;
    if !out.status.success() {
        return Err(Error::Failed(format!("exit {}", out.status.code().unwrap_or(-1))));
    }
    parse(&String::from_utf8_lossy(&out.stdout), now)
}

/// Read the CLI's JSON. Pure, so it is tested without the CLI.
pub fn parse(json: &str, now: i64) -> Result<Vec<ExtraUsage>, Error> {
    let v: Value = serde_json::from_str(json).map_err(|e| Error::Failed(format!("not JSON: {e}")))?;
    if v.get("status").and_then(Value::as_str).is_some_and(|s| s != "SUCCESS") {
        return Err(Error::Failed(format!("status {}", v["status"])));
    }
    let groups = v
        .pointer("/command/data/groups")
        .and_then(Value::as_array)
        .ok_or_else(|| Error::Failed("no quota groups".into()))?;
    let mut out = Vec::new();
    for g in groups {
        let name = g.get("name").and_then(Value::as_str).unwrap_or("quota");
        let mut usage = ExtraUsage {
            name: row_name(name),
            session_pct: None,
            week_pct: None,
            session_resets_at: None,
            week_resets_at: None,
            read_at: now,
        };
        for b in g.get("buckets").and_then(Value::as_array).into_iter().flatten() {
            let Some(remaining) = b.get("remaining_fraction").and_then(Value::as_f64) else { continue };
            let pct = ((1.0 - remaining) * 100.0).round().clamp(0.0, 100.0) as u32;
            let resets = b
                .get("reset_time")
                .and_then(Value::as_str)
                .and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok())
                .map(|t| t.timestamp())
                .filter(|t| *t > 0);
            match b.get("window").and_then(Value::as_str) {
                Some("5h") => (usage.session_pct, usage.session_resets_at) = (Some(pct), resets),
                Some("weekly") => (usage.week_pct, usage.week_resets_at) = (Some(pct), resets),
                _ => {}
            }
        }
        if usage.session_pct.is_some() || usage.week_pct.is_some() {
            out.push(usage);
        }
    }
    Ok(out)
}

/// The row's name. Gemini is Antigravity's own model, so its group is just
/// "Antigravity"; the other group is the third-party models Antigravity
/// serves ("Claude and GPT models"), named after them.
fn row_name(group: &str) -> String {
    let short = group.strip_suffix(" Models").or_else(|| group.strip_suffix(" models")).unwrap_or(group);
    if short.eq_ignore_ascii_case("gemini") {
        "Antigravity".to_owned()
    } else if short.to_ascii_lowercase().contains("claude") {
        "Antigravity+".to_owned()
    } else {
        format!("Antigravity · {short}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_796_000_000;

    // The CLI's real output, abridged.
    const REAL: &str = r#"{"conversation_id":"","status":"SUCCESS","response":"…","command":{"name":"usage","data":{"description":"…","groups":[
      {"name":"Gemini Models","buckets":[
        {"id":"gemini-weekly","name":"Weekly Limit Remaining","window":"weekly","remaining_fraction":0.62,"reset_time":"2026-12-13T09:28:50Z"},
        {"id":"gemini-5h","name":"Five Hour Limit Remaining","window":"5h","remaining_fraction":0.9985076189041138,"reset_time":"2026-12-06T14:28:50Z"}]},
      {"name":"Claude and GPT models","buckets":[
        {"id":"3p-weekly","name":"Weekly Limit Remaining","window":"weekly","remaining_fraction":1,"reset_time":"1970-01-01T00:00:00Z"},
        {"id":"3p-5h","name":"Five Hour Limit Remaining","window":"5h","remaining_fraction":1,"reset_time":"1970-01-01T00:00:00Z"}]}]}}}"#;

    #[test]
    fn each_group_is_a_row_of_used_percentages() {
        let r = parse(REAL, NOW).unwrap();
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].name, "Antigravity");
        assert_eq!((r[0].week_pct, r[0].session_pct), (Some(38), Some(0)), "100 - remaining, rounded");
        assert_eq!(r[1].name, "Antigravity+");
        assert_eq!(r[0].read_at, NOW);
    }

    #[test]
    fn a_1970_reset_is_not_started() {
        let r = parse(REAL, NOW).unwrap();
        assert_eq!((r[1].session_resets_at, r[1].week_resets_at), (None, None));
        let gemini_week = chrono::DateTime::parse_from_rfc3339("2026-12-13T09:28:50Z").unwrap().timestamp();
        assert_eq!(r[0].week_resets_at, Some(gemini_week));
    }

    #[test]
    fn a_group_with_no_known_bucket_is_left_out() {
        let json = r#"{"status":"SUCCESS","command":{"data":{"groups":[{"name":"X","buckets":[{"window":"daily","remaining_fraction":0.5}]}]}}}"#;
        assert_eq!(parse(json, NOW).unwrap(), vec![], "no data is not a zero");
    }

    #[test]
    fn overspent_or_odd_fractions_stay_in_range() {
        let json = r#"{"status":"SUCCESS","command":{"data":{"groups":[{"name":"X models","buckets":[
            {"window":"weekly","remaining_fraction":-0.2,"reset_time":"2026-12-13T09:28:50Z"},
            {"window":"5h","remaining_fraction":1.4,"reset_time":"2026-12-06T14:28:50Z"}]}]}}}"#;
        let r = parse(json, NOW).unwrap();
        assert_eq!((r[0].name.as_str(), r[0].week_pct, r[0].session_pct), ("Antigravity · X", Some(100), Some(0)));
    }

    #[test]
    fn failures_are_errors_not_empty_data() {
        assert!(parse("not json", NOW).is_err());
        assert!(parse(r#"{"status":"ERROR"}"#, NOW).is_err());
        assert!(parse(r#"{"status":"SUCCESS"}"#, NOW).is_err(), "no groups at all");
    }
}
