//! Grok usage, read from the endpoint the Grok CLI's own `/usage` view uses.
//!
//! `grok usage` only answers on some installs, so this asks xAI directly:
//! `GET https://cli-chat-proxy.grok.com/v1/billing?format=credits`, with the
//! CLI's stored sign-in (`Authorization: Bearer <access token>`, the `key`
//! in `~/.grok/auth.json`). Omarchy's agents panel reads the same endpoint
//! the same way. The live answer for a unified-billing account:
//!
//! ```text
//! {"config": {
//!    "currentPeriod": {"type": "USAGE_PERIOD_TYPE_WEEKLY",
//!                      "start": "2026-12-04T16:53:21.471+00:00",
//!                      "end":   "2026-12-11T16:53:21.471+00:00"},
//!    "creditUsagePercent": 1.0, "isUnifiedBillingUser": true, …}}
//! ```
//!
//! The rules:
//!
//! * **The token is only read, never refreshed**: Grok owns it, mints a new
//!   one (they last about 6 hours) whenever it starts, and an expired one
//!   isn't sent. That is "paused", not a sign-out, and the row drops away
//!   after [`crate::extras::MAX_AGE_SECS`] without a good read.
//! * **A missing percentage is 0 %, for a window that is still open.** The
//!   answer is protobuf JSON, which leaves out a field holding zero. A
//!   period already over says nothing about this one, and is no data.
//! * **Only the weekly window is read.** A unified-billing account with a
//!   monthly quota counts usage against that instead; the `/v1/billing`
//!   answer then has the quota and `creditUsagePercent` is absent. Without
//!   a quota (`monthlyLimit` of 0) the weekly window is the limit. A
//!   monthly quota is not read here: that account is no data, never a
//!   wrong "Weekly" number.
//! * **The device shows these only when swiped to** (`Engine::swiped`).
//!   They are listed in the app beside the accounts.

use std::path::Path;
use std::time::Duration;

use serde_json::Value;

use crate::extras::ExtraUsage;

/// The credits answer: the weekly window.
pub const CREDITS_URL: &str = "https://cli-chat-proxy.grok.com/v1/billing?format=credits";
/// The monthly quota answer, asked only when the credits answer has no
/// percentage on a unified-billing account.
pub const MONTHLY_URL: &str = "https://cli-chat-proxy.grok.com/v1/billing";
/// Timeout for each call.
pub const HTTP_TIMEOUT: Duration = Duration::from_secs(15);

/// Why a read gave nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// No Grok sign-in on this machine.
    NotSignedIn,
    /// The saved access token has expired; Grok mints a new one when it
    /// starts, so this passes.
    Lapsed,
    /// xAI refused the token.
    Refused,
    /// The request failed, or the answer isn't one this reads.
    Failed(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::NotSignedIn => f.write_str("no Grok sign-in"),
            Error::Lapsed => f.write_str("Grok's access token has lapsed (it renews when Grok starts)"),
            Error::Refused => f.write_str("xAI refused Grok's saved sign-in"),
            Error::Failed(why) => write!(f, "Grok usage failed: {why}"),
        }
    }
}

/// The CLI's stored sign-in, read from `<home>/auth.json`.
#[derive(Clone, PartialEq, Eq)]
pub struct Auth {
    access: String,
}

impl std::fmt::Debug for Auth {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Never the token.
        f.write_str("Auth(..)")
    }
}

/// Read the sign-in: the first login in `auth.json` (one per issuer; the
/// CLI's own is first). `Lapsed` when its access token has expired.
pub fn read_auth(home: &Path, now: i64) -> Result<Auth, Error> {
    let text = std::fs::read_to_string(home.join("auth.json")).map_err(|_| Error::NotSignedIn)?;
    let v: Value = serde_json::from_str(&text).map_err(|_| Error::NotSignedIn)?;
    let entry = v.as_object().and_then(|o| o.values().find(|e| e.is_object())).ok_or(Error::NotSignedIn)?;
    let access = entry.get("key").and_then(Value::as_str).filter(|k| !k.is_empty()).ok_or(Error::NotSignedIn)?;
    let expired = entry
        .get("expires_at")
        .and_then(Value::as_str)
        .and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok())
        .is_some_and(|t| t.timestamp() <= now);
    if expired {
        return Err(Error::Lapsed);
    }
    Ok(Auth { access: access.to_owned() })
}

/// One GET's answer: the status and the body.
pub type Answer = (u16, String);

/// One GET with the sign-in (blocking).
pub fn http_get(url: &str, auth: &Auth) -> Result<Answer, String> {
    let agent: ureq::Agent =
        ureq::Agent::config_builder().http_status_as_error(false).timeout_global(Some(HTTP_TIMEOUT)).build().into();
    let mut resp = agent
        .get(url)
        .header("Authorization", &format!("Bearer {}", auth.access))
        .header("User-Agent", &crate::oauth::user_agent())
        .header("Accept", "application/json")
        .call()
        .map_err(|e| e.to_string())?;
    let status = resp.status().as_u16();
    let body = resp.body_mut().read_to_string().unwrap_or_default();
    Ok((status, body))
}

/// Read Grok's usage from `home` (the CLI's folder, `~/.grok`). Blocking.
pub fn poll(home: &Path, now: i64) -> Result<ExtraUsage, Error> {
    poll_with(home, now, &mut http_get)
}

/// [`poll`] with the network injected (tests).
pub fn poll_with(
    home: &Path,
    now: i64,
    get: &mut dyn FnMut(&str, &Auth) -> Result<Answer, String>,
) -> Result<ExtraUsage, Error> {
    let auth = read_auth(home, now)?;
    let mut ask = |url: &str| -> Result<Value, Error> {
        let (status, body) = get(url, &auth).map_err(Error::Failed)?;
        match status {
            200 => serde_json::from_str(&body).map_err(|e| Error::Failed(format!("not JSON: {e}"))),
            401 | 403 => Err(Error::Refused),
            s => Err(Error::Failed(format!("status {s}"))),
        }
    };
    let credits = ask(CREDITS_URL)?;
    // A percentage-less unified-billing answer needs the monthly one to say
    // which counter is live.
    let monthly = if needs_monthly(&credits) { Some(ask(MONTHLY_URL)?) } else { None };
    parse(&credits, monthly.as_ref(), now)
}

/// The credits answer has no percentage on a unified-billing account.
fn needs_monthly(credits: &Value) -> bool {
    let c = &credits["config"];
    c.get("creditUsagePercent").is_none() && c.get("isUnifiedBillingUser").and_then(Value::as_bool) == Some(true)
}

/// A percentage or amount: a number, or a money field's `{"val": n}`
/// (protobuf JSON leaves `val` out when it is zero).
fn amount(v: &Value) -> Option<f64> {
    let n = match v {
        Value::Object(o) => o.get("val").map_or(Some(0.0), Value::as_f64),
        other => other.as_f64(),
    }?;
    n.is_finite().then_some(n)
}

fn time(v: &Value) -> Option<i64> {
    chrono::DateTime::parse_from_rfc3339(v.as_str()?).ok().map(|t| t.timestamp())
}

/// Read the credits answer (and the monthly one, when it was needed). Pure,
/// so it is tested without the network.
pub fn parse(credits: &Value, monthly: Option<&Value>, now: i64) -> Result<ExtraUsage, Error> {
    let bad = |why: &str| Error::Failed(why.to_owned());
    let config = credits.get("config").ok_or_else(|| bad("no config"))?;
    let period = config.get("currentPeriod").ok_or_else(|| bad("no current period"))?;
    if !period.get("type").and_then(Value::as_str).is_some_and(|t| t.contains("WEEK")) {
        return Err(bad("not a weekly window"));
    }
    let ends = period.get("end").and_then(time).ok_or_else(|| bad("no period end"))?;
    if ends <= now {
        return Err(bad("an ended period"));
    }
    let used = match config.get("creditUsagePercent") {
        Some(p) => amount(p).ok_or_else(|| bad("an unreadable percentage"))?,
        None => match monthly {
            // A unified-billing account counts against its monthly quota
            // when it has one; with none, the weekly window is the limit and
            // nothing used yet is the missing field.
            Some(m) => {
                let quota =
                    m.pointer("/config/monthlyLimit").and_then(amount).ok_or_else(|| bad("no monthly limit"))?;
                if quota > 0.0 {
                    return Err(bad("a monthly quota, not read"));
                }
                0.0
            }
            None if config.get("isUnifiedBillingUser").and_then(Value::as_bool) == Some(true) => {
                return Err(bad("unified billing without its monthly answer"))
            }
            None => 0.0,
        },
    };
    Ok(ExtraUsage {
        name: "Grok".to_owned(),
        logo: "xai",
        session_pct: None,
        week_pct: Some(used.round().clamp(0.0, 100.0) as u32),
        session_resets_at: None,
        week_resets_at: Some(ends),
        read_at: now,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const NOW: i64 = 1_796_000_000; // 2026-11-30: before the period below
    const ENDS: &str = "2026-12-11T16:53:21.471+00:00";

    fn ends() -> i64 {
        chrono::DateTime::parse_from_rfc3339(ENDS).unwrap().timestamp()
    }

    // The live answer, abridged.
    fn credits(extra: Value) -> Value {
        let mut c = json!({"config": {
            "currentPeriod": {"type": "USAGE_PERIOD_TYPE_WEEKLY", "start": "2026-12-04T16:53:21.471+00:00", "end": ENDS},
            "creditUsagePercent": 1.0,
            "productUsage": [{"product": "GrokBot", "usagePercent": 1.0}],
            "isUnifiedBillingUser": true}});
        if let Value::Object(m) = extra {
            for (k, v) in m {
                if v.is_null() {
                    c["config"].as_object_mut().unwrap().remove(&k);
                } else {
                    c["config"][k] = v;
                }
            }
        }
        c
    }

    #[test]
    fn the_weekly_window_is_the_row() {
        let u = parse(&credits(json!({})), None, NOW).unwrap();
        assert_eq!((u.name.as_str(), u.logo, u.session_pct), ("Grok", "xai", None));
        assert_eq!((u.week_pct, u.week_resets_at), (Some(1), Some(ends())));
    }

    #[test]
    fn a_missing_percentage_is_zero_only_without_a_monthly_quota() {
        let none = credits(json!({"creditUsagePercent": null}));
        assert!(needs_monthly(&none));
        let no_quota = json!({"config": {"monthlyLimit": {"val": 0}}});
        assert_eq!(parse(&none, Some(&no_quota), NOW).unwrap().week_pct, Some(0));
        // `val` is left out of a zero amount too.
        assert_eq!(parse(&none, Some(&json!({"config": {"monthlyLimit": {}}})), NOW).unwrap().week_pct, Some(0));
        // A real monthly quota counts usage elsewhere: no data, not a wrong week.
        let quota = json!({"config": {"monthlyLimit": {"val": 50}}});
        assert!(parse(&none, Some(&quota), NOW).is_err());
        // Without the monthly answer a unified account can't be told apart.
        assert!(parse(&none, None, NOW).is_err());
        // A plain account with no percentage and an open window: nothing used.
        let plain = credits(json!({"creditUsagePercent": null, "isUnifiedBillingUser": false}));
        assert_eq!(parse(&plain, None, NOW).unwrap().week_pct, Some(0));
    }

    #[test]
    fn a_finished_or_foreign_period_is_no_data() {
        assert!(parse(&credits(json!({})), None, ends() + 1).is_err(), "the period is over");
        let monthly = json!({"currentPeriod": {"type": "USAGE_PERIOD_TYPE_MONTHLY", "end": ENDS}});
        assert!(parse(&credits(monthly), None, NOW).is_err(), "not a weekly window");
        assert!(parse(&json!({}), None, NOW).is_err());
    }

    #[test]
    fn percentages_stay_in_range() {
        assert_eq!(parse(&credits(json!({"creditUsagePercent": 140.0})), None, NOW).unwrap().week_pct, Some(100));
        assert_eq!(
            parse(&credits(json!({"creditUsagePercent": {"val": 37.4}})), None, NOW).unwrap().week_pct,
            Some(37)
        );
        assert!(parse(&credits(json!({"creditUsagePercent": "lots"})), None, NOW).is_err());
    }

    fn home_with(auth: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("clawdmeter-grok-{}-{}", std::process::id(), auth.len()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("auth.json"), auth).unwrap();
        dir
    }

    #[test]
    fn the_token_is_read_not_renewed_and_never_shown() {
        let live = r#"{"https://auth.x.ai::abc": {"key": "SECRET-TOKEN", "expires_at": "2099-01-01T00:00:00Z", "refresh_token": "r"}}"#;
        let home = home_with(live);
        let auth = read_auth(&home, NOW).unwrap();
        assert!(!format!("{auth:?}").contains("SECRET"), "Debug never shows the token");
        // The request carries it; a refused one is `Refused`, a server error `Failed`.
        let mut seen = Vec::new();
        let mut get = |url: &str, a: &Auth| -> Result<Answer, String> {
            seen.push((url.to_owned(), a.access.clone()));
            Ok((200, credits(json!({})).to_string()))
        };
        assert_eq!(poll_with(&home, NOW, &mut get).unwrap().week_pct, Some(1));
        assert_eq!(
            seen,
            [(CREDITS_URL.to_owned(), "SECRET-TOKEN".to_owned())],
            "one call when the percentage is there"
        );
        assert_eq!(poll_with(&home, NOW, &mut |_, _| Ok((401, String::new()))), Err(Error::Refused));
        assert!(matches!(poll_with(&home, NOW, &mut |_, _| Ok((500, String::new()))), Err(Error::Failed(_))));
        assert!(matches!(poll_with(&home, NOW, &mut |_, _| Err("offline".into())), Err(Error::Failed(_))));
        let _ = std::fs::remove_dir_all(home);

        // An expired access token isn't sent at all.
        let old = r#"{"x": {"key": "T", "expires_at": "2020-01-01T00:00:00Z", "refresh_token": "r"}}"#;
        let home = home_with(old);
        let mut calls = 0;
        assert_eq!(
            poll_with(&home, NOW, &mut |_, _| {
                calls += 1;
                Ok((200, "{}".into()))
            }),
            Err(Error::Lapsed)
        );
        assert_eq!(calls, 0);
        let _ = std::fs::remove_dir_all(home);
        assert_eq!(read_auth(Path::new("/no/such/home"), NOW), Err(Error::NotSignedIn));
    }
}
