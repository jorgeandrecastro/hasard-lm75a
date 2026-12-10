//! LM75A pointer-register map and bit masks.

/// Temperature register (read-only, 2 bytes, 11-bit, 0.125 °C/LSB).
pub const TEMPERATURE: u8 = 0x00;

/// Configuration register (1 byte).
pub const CONFIGURATION: u8 = 0x01;

/// Hysteresis register `T_hyst` (2 bytes, 9-bit, 0.5 °C/LSB).
pub const HYSTERESIS: u8 = 0x02;

/// Over-temperature shutdown register `T_os` (2 bytes, 9-bit, 0.5 °C/LSB).
pub const OVERTEMP: u8 = 0x03;

/// Configuration bits 7..5 are reserved and read as zero.
pub const CONFIG_RESERVED_MASK: u8 = 0xE0;

/// Configuration bits that are actually stored (bits 4..0).
pub const CONFIG_VALID_MASK: u8 = 0x1F;

/// Lowest temperature guaranteed by the datasheet, in half degrees (-55 °C).
pub const MIN_HALF_DEGREES: i16 = -110;

/// Highest temperature guaranteed by the datasheet, in half degrees (+125 °C).
pub const MAX_HALF_DEGREES: i16 = 250;
