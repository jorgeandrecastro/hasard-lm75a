//! Configuration register (shutdown, OS pin behaviour, fault queue).

use crate::register::CONFIG_VALID_MASK;

/// Behaviour of the `OS` output pin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum OsMode {
    /// `OS` is active while `T > T_os` and releases once `T <= T_hyst`.
    Comparator = 0,
    /// `OS` is asserted when a threshold is crossed and stays asserted until
    /// any register is read (thermostat interrupt).
    Interrupt = 1,
}

/// Active level of the `OS` output pin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum OsPolarity {
    /// `OS` is low when active (open-drain, needs a pull-up).
    ActiveLow = 0,
    /// `OS` is high when active.
    ActiveHigh = 1,
}

/// Number of consecutive out-of-limit conversions required before `OS`
/// is activated (filters noise).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum FaultQueue {
    /// 1 conversion.
    One = 0,
    /// 2 conversions.
    Two = 1,
    /// 4 conversions.
    Four = 2,
    /// 6 conversions.
    Six = 3,
}

impl FaultQueue {
    const fn from_bits(bits: u8) -> Self {
        match bits & 0b11 {
            0 => FaultQueue::One,
            1 => FaultQueue::Two,
            2 => FaultQueue::Four,
            _ => FaultQueue::Six,
        }
    }
}

/// Decoded LM75A configuration register.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Settings {
    /// Low-power shutdown: conversions stop, the bus stays active.
    pub shutdown: bool,
    /// `OS` pin mode.
    pub os_mode: OsMode,
    /// `OS` pin polarity.
    pub os_polarity: OsPolarity,
    /// Fault queue length.
    pub fault_queue: FaultQueue,
}

impl Settings {
    /// Power-on defaults: continuous conversion, comparator mode,
    /// active-low `OS`, fault queue of 1.
    pub const DEFAULT: Self = Self {
        shutdown: false,
        os_mode: OsMode::Comparator,
        os_polarity: OsPolarity::ActiveLow,
        fault_queue: FaultQueue::One,
    };

    /// Decodes a configuration register value (reserved bits ignored).
    pub const fn from_byte(byte: u8) -> Self {
        Self {
            shutdown: byte & 0x01 != 0,
            os_mode: if byte & 0x02 != 0 {
                OsMode::Interrupt
            } else {
                OsMode::Comparator
            },
            os_polarity: if byte & 0x04 != 0 {
                OsPolarity::ActiveHigh
            } else {
                OsPolarity::ActiveLow
            },
            fault_queue: FaultQueue::from_bits(byte >> 3),
        }
    }

    /// Encodes the settings as a configuration register value.
    pub const fn to_byte(&self) -> u8 {
        (self.shutdown as u8)
            | ((self.os_mode as u8) << 1)
            | ((self.os_polarity as u8) << 2)
            | ((self.fault_queue as u8) << 3)
    }

    /// Returns a copy with shutdown set or cleared.
    #[must_use]
    pub const fn with_shutdown(mut self, shutdown: bool) -> Self {
        self.shutdown = shutdown;
        self
    }

    /// Returns a copy with another `OS` mode.
    #[must_use]
    pub const fn with_os_mode(mut self, mode: OsMode) -> Self {
        self.os_mode = mode;
        self
    }

    /// Returns a copy with another `OS` polarity.
    #[must_use]
    pub const fn with_os_polarity(mut self, polarity: OsPolarity) -> Self {
        self.os_polarity = polarity;
        self
    }

    /// Returns a copy with another fault queue length.
    #[must_use]
    pub const fn with_fault_queue(mut self, queue: FaultQueue) -> Self {
        self.fault_queue = queue;
        self
    }

    pub(crate) const fn masked(byte: u8) -> u8 {
        byte & CONFIG_VALID_MASK
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_zero() {
        assert_eq!(Settings::DEFAULT.to_byte(), 0x00);
        assert_eq!(Settings::from_byte(0x00), Settings::DEFAULT);
    }

    #[test]
    fn encodes_every_field() {
        let s = Settings::DEFAULT
            .with_shutdown(true)
            .with_os_mode(OsMode::Interrupt)
            .with_os_polarity(OsPolarity::ActiveHigh)
            .with_fault_queue(FaultQueue::Six);
        assert_eq!(s.to_byte(), 0b0001_1111);
        assert_eq!(Settings::from_byte(0b0001_1111), s);
    }

    #[test]
    fn fault_queue_bits() {
        for (bits, q) in [
            (0u8, FaultQueue::One),
            (1, FaultQueue::Two),
            (2, FaultQueue::Four),
            (3, FaultQueue::Six),
        ] {
            let s = Settings::DEFAULT.with_fault_queue(q);
            assert_eq!(s.to_byte(), bits << 3);
            assert_eq!(Settings::from_byte(bits << 3).fault_queue, q);
        }
    }

    #[test]
    fn reserved_bits_are_ignored_on_decode() {
        assert_eq!(Settings::from_byte(0xE0), Settings::DEFAULT);
        assert_eq!(Settings::masked(0xFF), 0x1F);
    }
}
