//! I²C address handling.

/// A valid LM75A 7-bit I²C address (`0x48..=0x4F`).
///
/// The three low bits are set by the `A0`, `A1`, `A2` pins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Address(u8);

impl Address {
    /// All address pins low: `0x48`.
    pub const DEFAULT: Self = Self(0x48);

    #[allow(clippy::manual_range_contains)]
    /// Validates a raw 7-bit address; `None` outside `0x48..=0x4F`.
    pub const fn new(raw: u8) -> Option<Self> {
        if raw >= 0x48 && raw <= 0x4F {
            Some(Self(raw))
        } else {
            None
        }
    }

    /// Builds the address from the logic level of the `A0`, `A1`, `A2` pins
    /// (`true` = tied high).
    pub const fn from_pins(a0: bool, a1: bool, a2: bool) -> Self {
        Self(0x48 | (a0 as u8) | ((a1 as u8) << 1) | ((a2 as u8) << 2))
    }

    /// Raw 7-bit address.
    pub const fn get(&self) -> u8 {
        self.0
    }
}

impl Default for Address {
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pins_map_to_addresses() {
        assert_eq!(Address::from_pins(false, false, false).get(), 0x48);
        assert_eq!(Address::from_pins(true, false, false).get(), 0x49);
        assert_eq!(Address::from_pins(false, true, false).get(), 0x4A);
        assert_eq!(Address::from_pins(false, false, true).get(), 0x4C);
        assert_eq!(Address::from_pins(true, true, true).get(), 0x4F);
    }

    #[test]
    fn validates_range() {
        assert!(Address::new(0x47).is_none());
        assert!(Address::new(0x50).is_none());
        assert_eq!(Address::new(0x4B).unwrap().get(), 0x4B);
        assert_eq!(Address::default(), Address::DEFAULT);
    }
}
