//! UTC timestamps in the protocol's `YYYY-MM-DDTHH:MM:SSZ` form, from injected clocks.

/// Formats whole Unix seconds as UTC with a `Z` suffix and no fractional seconds.
///
/// Keep times within the four-digit year range for RFC 3339 and [`parse_rfc3339`].
///
/// # Examples
///
/// ```
/// use seikika_connect_core::time::{parse_rfc3339, rfc3339};
///
/// let start = rfc3339(0);
/// assert_eq!(start, "1970-01-01T00:00:00Z");
/// assert_eq!(parse_rfc3339(&start), Some(0));
/// ```
pub fn rfc3339(secs: u64) -> String {
    let days = secs / 86_400;
    let (h, m, s) = ((secs % 86_400) / 3600, (secs % 3600) / 60, secs % 60);
    // Civil-from-days (Howard Hinnant's algorithm).
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mo = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(mo <= 2);
    format!("{y:04}-{mo:02}-{d:02}T{h:02}:{m:02}:{s:02}Z")
}

/// Parses whole Unix seconds from the UTC format produced by [`rfc3339`].
///
/// Returns `None` if the expected fields cannot be read or the result precedes the Unix epoch.
/// Pass trusted timestamps in `YYYY-MM-DDTHH:MM:SSZ` form. This helper reads fixed-position fields
/// and performs limited format checks. Use a full RFC 3339 parser to validate user input or handle offsets.
pub fn parse_rfc3339(s: &str) -> Option<u64> {
    let b = s.as_bytes();
    if b.len() < 20 || b[4] != b'-' || b[10] != b'T' {
        return None;
    }
    let n = |r: std::ops::Range<usize>| s.get(r)?.parse::<i64>().ok();
    let (y, m, d) = (n(0..4)?, n(5..7)?, n(8..10)?);
    let (hh, mm, ss) = (n(11..13)?, n(14..16)?, n(17..19)?);
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    u64::try_from(days * 86_400 + hh * 3_600 + mm * 60 + ss).ok()
}
