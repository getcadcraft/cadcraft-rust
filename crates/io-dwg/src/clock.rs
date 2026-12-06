//! Time, for the phase/report stamps. `web-time` is `std` on native targets, so the clock comes from
//! `cc-platform`, which has a `std` backend on the host and a libc backend on SerenityOS.

/// A monotonic instant, in milliseconds.
#[derive(Debug, Clone, Copy)]
pub struct Instant(u64);

impl Instant {
    #[must_use]
    pub fn now() -> Self {
        Self(cc_platform::monotonic_ms())
    }
    #[must_use]
    pub fn elapsed_secs_f64(&self) -> f64 {
        (cc_platform::monotonic_ms().saturating_sub(self.0)) as f64 / 1000.0
    }
}
