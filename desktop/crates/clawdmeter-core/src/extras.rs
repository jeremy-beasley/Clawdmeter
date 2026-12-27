//! Quota read from other tools' CLIs (Antigravity, Grok), listed beside the
//! accounts in the app, and shown on the device once a swipe there picks one.

/// How often each source is read.
pub const POLL_SECS: i64 = 300;
/// A source's rows are dropped after this long without a good read: numbers
/// that old describe a window that has probably moved on, and "no data" is
/// better than a stale zero.
pub const MAX_AGE_SECS: i64 = 3 * 3600;

/// One tool's quota, in the shape the list shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtraUsage {
    /// The row's name ("Antigravity", "Grok").
    pub name: String,
    /// Whose mark leads the row (`ui::logo_path`'s key).
    pub logo: &'static str,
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
