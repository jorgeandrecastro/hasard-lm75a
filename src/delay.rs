//! [`DelayNs`](embedded_hal_async::delay::DelayNs) backed by the selected
//! time backend.

use embedded_hal_async::delay::DelayNs;

#[cfg(feature = "time-arm")]
use embassy_time::Timer;
#[cfg(feature = "time-riscv")]
use hasard_time::Timer;

/// Async delay using the selected time backend
/// (`hasard-time` with `riscv`, `embassy-time` with `arm`).
///
/// The application must provide the selected framework's time driver.
#[derive(Debug, Default, Clone, Copy)]
pub struct TimerDelay;

impl DelayNs for TimerDelay {
    async fn delay_ns(&mut self, ns: u32) {
        Timer::after_micros((ns as u64).div_ceil(1000)).await;
    }

    async fn delay_us(&mut self, us: u32) {
        Timer::after_micros(us as u64).await;
    }

    async fn delay_ms(&mut self, ms: u32) {
        Timer::after_millis(ms as u64).await;
    }
}
