//! Driver timing and safety options.

/// Timing and safety options of the driver.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Config {
    /// Wait for a fresh conversion (after init, wake-up, one-shot), in ms.
    /// The LM75A converts about every 100 ms.
    pub conversion_delay_ms: u32,
    /// Read back and compare every register write.
    pub verify_writes: bool,
    /// Check at [`init`](crate::Lm75a::init) that the configuration reserved
    /// bits read as zero (detects a missing or wrong device).
    pub probe_on_init: bool,
}

impl Config {
    /// Datasheet-based defaults, with write verification and probing enabled.
    pub const DEFAULT: Self = Self {
        conversion_delay_ms: 100,
        verify_writes: true,
        probe_on_init: true,
    };

    /// Returns a copy with another conversion wait.
    pub const fn with_conversion_delay_ms(mut self, ms: u32) -> Self {
        self.conversion_delay_ms = ms;
        self
    }

    /// Returns a copy with write verification switched on or off.
    pub const fn with_verify_writes(mut self, verify: bool) -> Self {
        self.verify_writes = verify;
        self
    }

    /// Returns a copy with the init-time probe switched on or off.
    pub const fn with_probe_on_init(mut self, probe: bool) -> Self {
        self.probe_on_init = probe;
        self
    }
}

impl Default for Config {
    fn default() -> Self {
        Self::DEFAULT
    }
}
