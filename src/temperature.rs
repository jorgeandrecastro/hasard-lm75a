//! Fixed-point temperature type.

use crate::register::{MAX_HALF_DEGREES, MIN_HALF_DEGREES};

/// A temperature stored as a whole number of **eighths of a degree Celsius**
/// (the LM75A resolution of 0.125 °C).
///
/// Integer-only conversions are provided for MCUs without an FPU.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Temperature(i16);

impl Temperature {
    /// Lowest temperature guaranteed by the datasheet (-55 °C).
    pub const MIN: Self = Self(MIN_HALF_DEGREES * 4);
    /// Highest temperature guaranteed by the datasheet (+125 °C).
    pub const MAX: Self = Self(MAX_HALF_DEGREES * 4);

    /// Builds a temperature from eighths of a degree (`200` = 25 °C).
    pub const fn from_eighths(eighths: i16) -> Self {
        Self(eighths)
    }

    /// Builds a temperature from whole degrees Celsius (saturating).
    pub const fn from_celsius(degrees: i16) -> Self {
        Self(degrees.saturating_mul(8))
    }

    /// Builds a temperature from thousandths of °C, rounded to the nearest
    /// eighth of a degree (saturating).
    pub fn from_milli_celsius(milli: i32) -> Self {
        let eighths = (milli as i64 * 2 + 125).div_euclid(250);
        Self(eighths.clamp(i16::MIN as i64, i16::MAX as i64) as i16)
    }

    /// Builds a temperature from degrees Celsius, rounded to the nearest
    /// eighth. Returns `None` for NaN or values that do not fit.
    pub fn from_celsius_f32(celsius: f32) -> Option<Self> {
        if celsius.is_nan() {
            return None;
        }
        let v = celsius * 8.0;
        if v >= i16::MAX as f32 || v <= i16::MIN as f32 {
            return None;
        }
        let rounded = if v >= 0.0 { v + 0.5 } else { v - 0.5 };
        Some(Self(rounded as i16))
    }

    /// Temperature in eighths of a degree.
    pub const fn eighths(&self) -> i16 {
        self.0
    }

    /// Temperature in thousandths of °C (`25_125` = 25.125 °C).
    pub const fn milli_celsius(&self) -> i32 {
        self.0 as i32 * 125
    }

    /// Temperature in thousandths of °F.
    pub const fn milli_fahrenheit(&self) -> i32 {
        self.milli_celsius() * 9 / 5 + 32_000
    }

    /// Temperature in degrees Celsius.
    pub fn celsius(&self) -> f32 {
        self.0 as f32 * 0.125
    }

    /// Temperature in degrees Fahrenheit.
    pub fn fahrenheit(&self) -> f32 {
        self.celsius() * 1.8 + 32.0
    }

    /// `true` if within the datasheet range (-55 °C..=+125 °C).
    pub fn is_within_spec(&self) -> bool {
        (Self::MIN..=Self::MAX).contains(self)
    }

    /// Decodes the temperature register: 11-bit two's complement,
    /// left-justified in 16 bits.
    pub(crate) fn from_register(bytes: [u8; 2]) -> Self {
        Self(i16::from_be_bytes(bytes) >> 5)
    }

    /// Threshold value in half degrees, rounded to nearest (ties upward).
    pub(crate) fn to_half_degrees(self) -> i16 {
        self.0.saturating_add(2).div_euclid(4)
    }

    /// Builds a temperature from a threshold in half degrees.
    pub(crate) fn from_half_degrees(half: i16) -> Self {
        Self(half.saturating_mul(4))
    }
}

/// Decodes a `T_os` / `T_hyst` register: 9-bit two's complement,
/// left-justified in 16 bits, in half degrees.
pub(crate) fn half_degrees_from_register(bytes: [u8; 2]) -> i16 {
    i16::from_be_bytes(bytes) >> 7
}

/// Encodes a threshold in half degrees for a `T_os` / `T_hyst` register.
pub(crate) fn half_degrees_to_register(half: i16) -> [u8; 2] {
    (((half as u16) & 0x1FF) << 7).to_be_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_datasheet_table() {
        let cases: [([u8; 2], i32); 8] = [
            ([0x7F, 0xE0], 127_875),
            ([0x7D, 0x00], 125_000),
            ([0x19, 0x00], 25_000),
            ([0x00, 0x20], 125),
            ([0x00, 0x00], 0),
            ([0xFF, 0xE0], -125),
            ([0xE7, 0x00], -25_000),
            ([0xC9, 0x00], -55_000),
        ];
        for (bytes, milli) in cases {
            assert_eq!(Temperature::from_register(bytes).milli_celsius(), milli);
        }
    }

    #[test]
    fn undefined_low_bits_are_ignored() {
        assert_eq!(
            Temperature::from_register([0x19, 0x1F]),
            Temperature::from_register([0x19, 0x00])
        );
    }

    #[test]
    fn threshold_encoding_matches_datasheet_defaults() {
        // Power-on defaults: T_os = 80 °C, T_hyst = 75 °C.
        assert_eq!(half_degrees_to_register(160), [0x50, 0x00]);
        assert_eq!(half_degrees_to_register(150), [0x4B, 0x00]);
        assert_eq!(half_degrees_to_register(-110), [0xC9, 0x00]);
        assert_eq!(half_degrees_from_register([0x50, 0x00]), 160);
        assert_eq!(half_degrees_from_register([0xC9, 0x00]), -110);
    }

    #[test]
    fn half_degree_rounding() {
        assert_eq!(Temperature::from_celsius(80).to_half_degrees(), 160);
        assert_eq!(Temperature::from_eighths(641).to_half_degrees(), 160); // 80.125
        assert_eq!(Temperature::from_eighths(643).to_half_degrees(), 161); // 80.375
        assert_eq!(Temperature::from_eighths(-3).to_half_degrees(), -1); // -0.375 -> -0.5
        assert_eq!(Temperature::from_half_degrees(161).milli_celsius(), 80_500);
    }

    #[test]
    fn constructors_round_to_nearest_eighth() {
        assert_eq!(Temperature::from_milli_celsius(25_000).eighths(), 200);
        assert_eq!(Temperature::from_milli_celsius(25_060).eighths(), 200);
        assert_eq!(Temperature::from_milli_celsius(25_070).eighths(), 201);
        assert_eq!(Temperature::from_milli_celsius(-25_000).eighths(), -200);
        assert_eq!(Temperature::from_celsius_f32(25.0).unwrap().eighths(), 200);
        assert_eq!(Temperature::from_celsius_f32(-0.125).unwrap().eighths(), -1);
        assert!(Temperature::from_celsius_f32(f32::NAN).is_none());
        assert!(Temperature::from_celsius_f32(1.0e9).is_none());
    }

    #[test]
    fn conversions_agree() {
        let t = Temperature::from_eighths(201); // 25.125 °C
        assert!((t.celsius() - 25.125).abs() < 1e-4);
        assert!((t.fahrenheit() - 77.225).abs() < 1e-3);
        assert_eq!(t.milli_celsius(), 25_125);
        assert_eq!(t.milli_fahrenheit(), 77_225);
    }

    #[test]
    fn spec_range() {
        assert!(Temperature::MIN.is_within_spec());
        assert!(Temperature::MAX.is_within_spec());
        assert!(!Temperature::from_celsius(126).is_within_spec());
        assert!(!Temperature::from_celsius(-56).is_within_spec());
        assert!(Temperature::from_celsius(10) < Temperature::from_celsius(20));
    }
}
