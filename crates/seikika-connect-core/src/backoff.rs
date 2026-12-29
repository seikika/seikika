//! Restart delays for a supervised connector: exponential, capped, jittered, and reset by a
//! session that stayed up.

/// Exponential restart backoff with equal jitter.
///
/// Each restart waits half the current step plus a random share of the other half, so a fleet of
/// portals restarting the same connector does not retry in lockstep. A session that lasted at
/// least [`Backoff::stable_ms`] resets the step.
#[derive(Debug, Clone)]
pub struct Backoff {
    /// The first step, in milliseconds.
    pub min_ms: u64,
    /// The largest step, in milliseconds.
    pub max_ms: u64,
    /// A session at least this long resets the step to [`Backoff::min_ms`].
    pub stable_ms: u64,
    step_ms: u64,
}

impl Default for Backoff {
    fn default() -> Self {
        Self::new(1_000, 30_000, 60_000)
    }
}

impl Backoff {
    /// A backoff from `min_ms` doubling to `max_ms`, reset by a session of `stable_ms`.
    pub fn new(min_ms: u64, max_ms: u64, stable_ms: u64) -> Self {
        Self {
            min_ms,
            max_ms,
            stable_ms,
            step_ms: min_ms,
        }
    }

    /// The delay before the next start, given how long the last session lasted (zero when the
    /// process never started) and 64 random bits.
    ///
    /// # Examples
    ///
    /// ```
    /// use seikika_connect_core::backoff::Backoff;
    ///
    /// let mut b = Backoff::default();
    /// let first = b.next_delay(0, 0);
    /// assert_eq!(first, 500);
    /// assert!(b.next_delay(0, u64::MAX) <= 2_000);
    /// assert_eq!(b.next_delay(120_000, 0), 500, "a stable session resets the step");
    /// ```
    pub fn next_delay(&mut self, session_ms: u64, random: u64) -> u64 {
        if session_ms >= self.stable_ms {
            self.step_ms = self.min_ms;
        }
        let step = self.step_ms;
        self.step_ms = (self.step_ms * 2).min(self.max_ms);
        let half = step / 2;
        half + random % (step - half + 1)
    }

    /// The step the next delay is drawn from, in milliseconds.
    pub fn step_ms(&self) -> u64 {
        self.step_ms
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_step_doubles_to_its_limit_and_a_stable_session_resets_it() {
        let mut backoff = Backoff::new(100, 350, 1_000);
        let mut steps = vec![backoff.step_ms()];
        for session in [0, 999, 0, 1_000] {
            backoff.next_delay(session, 0);
            steps.push(backoff.step_ms());
        }
        assert_eq!(steps, [100, 200, 350, 350, 200]);
    }
}
