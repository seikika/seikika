//! Which releases of Seikika a file says it works with: `0.22`, `>=0.22` or `>=0.22 <1.0`.
//!
//! A bare version is the oldest release that works, not the only one. The syntax stays this small on
//! purpose, because files in other repositories keep whatever it accepts.

/// The release this program was built as.
pub const RUNNING: &str = env!("CARGO_PKG_VERSION");

/// The releases a file works with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Range {
    oldest: Version,
    before: Option<Version>,
}

type Version = (u64, u64, u64);

impl Range {
    /// Read a range, or say how to write one.
    pub fn parse(text: &str) -> Result<Self, String> {
        let bad = || {
            format!(
                "{text:?} is not a Seikika release; write \"0.22\", \">=0.22\" or \">=0.22 <1.0\""
            )
        };
        let mut parts = text.split_whitespace();
        let first = parts.next().ok_or_else(bad)?;
        let oldest = version(first.strip_prefix(">=").unwrap_or(first)).ok_or_else(bad)?;
        let before = match parts.next() {
            None => None,
            Some(end) => Some(end.strip_prefix('<').and_then(version).ok_or_else(bad)?),
        };
        if parts.next().is_some() || before.is_some_and(|b| b <= oldest) {
            return Err(bad());
        }
        Ok(Range { oldest, before })
    }

    /// Whether `release` is in the range. A pre-release counts as the release it leads to, so
    /// 0.22.0-rc.1 can load what needs 0.22.
    pub fn includes(&self, release: &str) -> bool {
        let release = release.split(['-', '+']).next().and_then(version);
        release.is_some_and(|r| self.oldest <= r && self.before.is_none_or(|b| r < b))
    }

    /// An error if `what` cannot be used by the release `running`, because the range leaves it out.
    pub fn check(&self, what: &str, running: &str) -> Result<(), String> {
        if self.includes(running) {
            return Ok(());
        }
        Err(format!(
            "{what} works with Seikika {self}, and this is {running}"
        ))
    }
}

impl std::fmt::Display for Range {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (major, minor, patch) = self.oldest;
        write!(f, ">={major}.{minor}.{patch}")?;
        match self.before {
            Some((major, minor, patch)) => write!(f, " <{major}.{minor}.{patch}"),
            None => Ok(()),
        }
    }
}

/// `major.minor` or `major.minor.patch`, in digits only.
fn version(text: &str) -> Option<Version> {
    let mut parts = text.split('.').map(|part| {
        let digits = !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
        digits.then(|| part.parse().ok()).flatten()
    });
    let version = (
        parts.next()??,
        parts.next()??,
        parts.next().unwrap_or(Some(0))?,
    );
    parts.next().is_none().then_some(version)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bare_release_is_the_oldest_that_works() {
        for text in ["0.22", ">=0.22", "0.22.0", " >=0.22 "] {
            let range = Range::parse(text).unwrap();
            for (release, works) in [
                ("0.21.9", false),
                ("0.22.0", true),
                ("0.100.0", true),
                ("1.0.0", true),
            ] {
                assert_eq!(range.includes(release), works, "{text} and {release}");
            }
        }
    }

    #[test]
    fn an_end_is_left_out_and_a_pre_release_counts_as_its_release() {
        let range = Range::parse(">=0.22 <1.0").unwrap();
        for (release, works) in [
            ("0.22.0-rc.1", true),
            ("0.99.0+build", true),
            ("1.0.0-rc.1", false),
            ("1.0.0", false),
            ("unknown", false),
        ] {
            assert_eq!(range.includes(release), works, "{release}");
        }
    }

    #[test]
    fn everything_else_is_refused_with_the_syntax() {
        for text in [
            "",
            "1",
            "v0.22",
            "^0.22",
            "~0.22",
            "=0.22",
            ">0.22",
            "<1.0",
            "0.x",
            "0.22-rc.1",
            "0.22.0.1",
            "0.+2",
            ">= 0.22",
            ">=0.22, <1.0",
            ">=0.22 <0.22",
            ">=0.22 <1.0 <2.0",
        ] {
            let why = Range::parse(text).unwrap_err();
            assert!(why.contains(">=0.22 <1.0"), "{text}: {why}");
        }
        assert!(Range::parse(RUNNING).is_ok());
    }
}
