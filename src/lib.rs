//! # hasard-lm75a
//!
//! Asynchronous `no_std` driver for the LM75A digital temperature sensor and
//! thermal watchdog over I²C, part of the
//! [Hasard](https://github.com/jorgeandrecastro/Hasard) ecosystem.
//!
//! Select one of two mutually exclusive backends:
//!
//! - `riscv` (default): Hasard async time dependencies for RISC-V.
//! - `arm`: Embassy time dependencies for ARM/Cortex-M.
//!
//! For Embassy, disable default features and select `arm`:
//!
//! ```toml
//! hasard-lm75a = { version = "0.1", default-features = false, features = ["arm"] }
//! ```
//!
//! Do not enable features from both backend families, including their
//! individual `time-*` features. The application must provide the selected
//! framework's time driver. Without any backend feature, the driver still
//! works with your own [`DelayNs`](embedded_hal_async::delay::DelayNs).
//!
//! The crate is organized into independent layers:
//!
//! | Module          | Role                                                       |
//! | --------------- | ---------------------------------------------------------- |
//! | [`register`]    | Pointer-register map and bit masks                         |
//! | [`address`]     | Validated I²C [`Address`] (`0x48..=0x4F`, from A0/A1/A2)   |
//! | [`config`]      | Driver timing and safety options ([`Config`])              |
//! | [`settings`]    | Configuration register: shutdown, `OS` mode/polarity, queue |
//! | [`temperature`] | Fixed-point [`Temperature`] (0.125 °C resolution)          |
//! | [`error`]       | [`Error`] type                                             |
//! | [`driver`]      | [`Lm75a`]: init, temperature, thresholds, one-shot         |
//!
//! ## Error handling
//!
//! | Variant                      | Meaning                                         |
//! | ---------------------------- | ----------------------------------------------- |
//! | [`Error::I2c`]               | Bus failure (NACK, arbitration, ...)            |
//! | [`Error::DeviceNotFound`]    | Reserved config bits set: no LM75A at address   |
//! | [`Error::InvalidReading`]    | Temperature outside -55 °C..=+125 °C            |
//! | [`Error::ThresholdOutOfRange`] | Threshold outside -55 °C..=+125 °C            |
//! | [`Error::InvalidThresholds`] | Hysteresis not strictly below over-temperature  |
//! | [`Error::VerifyFailed`]      | Register read-back differs from what was written |
//!
//! ## Example
//!
//! ```ignore
//! use embedded_hal_async::i2c::I2c;
//! use hasard_lm75a::{Lm75a, Temperature};
//!
//! async fn run<I: I2c>(i2c: I) -> Result<(), hasard_lm75a::Error<I::Error>> {
//!     let mut sensor = Lm75a::new_with_timer(i2c);
//!     sensor.init().await?;
//!
//!     // Thermostat: OS pin goes active above 40 °C, releases below 35 °C.
//!     sensor
//!         .set_thresholds(Temperature::from_celsius(40), Temperature::from_celsius(35))
//!         .await?;
//!
//!     let t = sensor.temperature().await?;
//!     let _c = t.celsius();               // f32
//!     let _milli = t.milli_celsius();     // 25_125 = 25.125 °C, no FPU needed
//!     Ok(())
//! }
//! ```
//!
//! ## Notes
//!
//! - The `OS` output is an open-drain pin: read it with your HAL's GPIO
//!   (for example an async `Wait` on the edge) and add a pull-up if your
//!   board has none.
//! - The temperature register has 0.125 °C resolution; thresholds have
//!   0.5 °C resolution.
//! - The LM75A has no ID register. [`Lm75a::init`] probes the configuration
//!   register's reserved bits to detect a missing device.

#![cfg_attr(not(test), no_std)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

#[cfg(all(feature = "time-riscv", feature = "time-arm"))]
compile_error!(
    "the `riscv` and `arm` backends are mutually exclusive: enable features from one family only"
);

pub mod address;
pub mod config;
pub mod driver;
pub mod error;
pub mod register;
pub mod settings;
pub mod temperature;

#[cfg(any(feature = "time-riscv", feature = "time-arm"))]
pub mod delay;

#[cfg(test)]
mod test_util;

pub use address::Address;
pub use config::Config;
#[cfg(any(feature = "time-riscv", feature = "time-arm"))]
pub use delay::TimerDelay;
pub use driver::Lm75a;
pub use error::Error;
pub use settings::{FaultQueue, OsMode, OsPolarity, Settings};
pub use temperature::Temperature;
