//! Driver error type.

/// Errors returned by the driver.
///
/// `E` is the error type of the underlying I²C bus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum Error<E> {
    /// Underlying I²C bus error (NACK, arbitration loss, ...).
    I2c(E),
    /// The configuration register has reserved bits set: no LM75A answers at
    /// this address (floating bus, wrong chip or wrong address).
    DeviceNotFound,
    /// The temperature register holds a value outside -55 °C..=+125 °C.
    InvalidReading,
    /// A threshold is outside -55 °C..=+125 °C.
    ThresholdOutOfRange,
    /// The hysteresis threshold is not strictly below the over-temperature
    /// threshold.
    InvalidThresholds,
    /// A register read back after a write did not match what was written.
    VerifyFailed,
}

impl<E> Error<E> {
    /// `true` if the error comes from the I²C bus itself.
    pub fn is_bus_error(&self) -> bool {
        matches!(self, Error::I2c(_))
    }

    /// Returns the bus error, if this is one.
    pub fn into_i2c(self) -> Option<E> {
        match self {
            Error::I2c(e) => Some(e),
            _ => None,
        }
    }
}

impl<E: core::fmt::Debug> core::fmt::Display for Error<E> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Error::I2c(e) => write!(f, "I2C bus error: {:?}", e),
            Error::DeviceNotFound => f.write_str("LM75A not found at this address"),
            Error::InvalidReading => f.write_str("LM75A temperature reading out of range"),
            Error::ThresholdOutOfRange => f.write_str("threshold outside -55..=125 C"),
            Error::InvalidThresholds => {
                f.write_str("hysteresis must be below the over-temperature threshold")
            }
            Error::VerifyFailed => f.write_str("register read-back mismatch"),
        }
    }
}

impl<E: core::fmt::Debug> core::error::Error for Error<E> {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bus_error_helpers() {
        assert!(Error::I2c(1u8).is_bus_error());
        assert!(!Error::<u8>::VerifyFailed.is_bus_error());
        assert_eq!(Error::I2c(9u8).into_i2c(), Some(9));
        assert_eq!(Error::<u8>::InvalidReading.into_i2c(), None);
    }

    #[test]
    fn display_messages() {
        assert_eq!(
            format!("{}", Error::<u8>::DeviceNotFound),
            "LM75A not found at this address"
        );
        assert_eq!(format!("{}", Error::I2c(5u8)), "I2C bus error: 5");
    }
}
