//! I²C driver: temperature, configuration and thermostat thresholds.

use embedded_hal_async::delay::DelayNs;
use embedded_hal_async::i2c::I2c;

use crate::address::Address;
use crate::config::Config;
use crate::error::Error;
use crate::register::{self, CONFIG_RESERVED_MASK, MAX_HALF_DEGREES, MIN_HALF_DEGREES};
use crate::settings::Settings;
use crate::temperature::{Temperature, half_degrees_from_register, half_degrees_to_register};

/// Async LM75A driver.
///
/// Generic over an [`I2c`] bus and a [`DelayNs`] provider. With a time
/// backend feature enabled, `Lm75a::new_with_timer` needs no delay argument.
#[derive(Debug)]
pub struct Lm75a<I2C, D> {
    i2c: I2C,
    delay: D,
    address: Address,
    config: Config,
}

#[cfg(any(feature = "time-riscv", feature = "time-arm"))]
impl<I2C: I2c> Lm75a<I2C, crate::delay::TimerDelay> {
    /// Creates a driver that waits with the selected time backend
    /// (`hasard-time` or `embassy-time`), at address `0x48`.
    pub fn new_with_timer(i2c: I2C) -> Self {
        Self::new(i2c, crate::delay::TimerDelay)
    }
}

impl<I2C, D> Lm75a<I2C, D>
where
    I2C: I2c,
    D: DelayNs,
{
    /// Creates a driver at the default address (`0x48`) with the default
    /// [`Config`]. No bus traffic happens here; call [`init`](Self::init).
    pub fn new(i2c: I2C, delay: D) -> Self {
        Self {
            i2c,
            delay,
            address: Address::DEFAULT,
            config: Config::DEFAULT,
        }
    }

    /// Uses another I²C address (see [`Address::from_pins`]).
    #[must_use]
    pub fn with_address(mut self, address: Address) -> Self {
        self.address = address;
        self
    }

    /// Uses another [`Config`].
    #[must_use]
    pub fn with_config(mut self, config: Config) -> Self {
        self.config = config;
        self
    }

    /// Configured I²C address.
    pub fn address(&self) -> Address {
        self.address
    }

    /// Active driver configuration.
    pub fn config(&self) -> &Config {
        &self.config
    }

    /// Probes the device, applies [`Settings::DEFAULT`] (which also wakes it
    /// from shutdown) and waits for the first conversion.
    ///
    /// Thresholds are left untouched (power-on defaults: 80 °C / 75 °C).
    ///
    /// # Errors
    ///
    /// [`Error::DeviceNotFound`] if probing is enabled and the reserved
    /// configuration bits are not zero.
    pub async fn init(&mut self) -> Result<(), Error<I2C::Error>> {
        if self.config.probe_on_init {
            let raw = self.read_reg::<1>(register::CONFIGURATION).await?[0];
            if raw & CONFIG_RESERVED_MASK != 0 {
                return Err(Error::DeviceNotFound);
            }
        }
        self.write_settings(Settings::DEFAULT).await?;
        self.delay.delay_ms(self.config.conversion_delay_ms).await;
        Ok(())
    }

    /// Reads the current temperature.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidReading`] if the value is outside -55 °C..=+125 °C.
    pub async fn temperature(&mut self) -> Result<Temperature, Error<I2C::Error>> {
        let raw = self.read_reg::<2>(register::TEMPERATURE).await?;
        let t = Temperature::from_register(raw);
        if t.is_within_spec() {
            Ok(t)
        } else {
            Err(Error::InvalidReading)
        }
    }

    /// Convenience: temperature in °C as `f32`.
    pub async fn read_celsius(&mut self) -> Result<f32, Error<I2C::Error>> {
        Ok(self.temperature().await?.celsius())
    }

    /// Reads the configuration register.
    pub async fn settings(&mut self) -> Result<Settings, Error<I2C::Error>> {
        let raw = self.read_reg::<1>(register::CONFIGURATION).await?[0];
        Ok(Settings::from_byte(raw))
    }

    /// Writes the configuration register (verified if enabled in [`Config`]).
    pub async fn set_settings(&mut self, settings: Settings) -> Result<(), Error<I2C::Error>> {
        self.write_settings(settings).await
    }

    /// Enters low-power shutdown (conversions stop, the bus stays active).
    pub async fn shutdown(&mut self) -> Result<(), Error<I2C::Error>> {
        let s = self.settings().await?;
        self.write_settings(s.with_shutdown(true)).await
    }

    /// Leaves shutdown and waits for a fresh conversion.
    pub async fn wake(&mut self) -> Result<(), Error<I2C::Error>> {
        let s = self.settings().await?;
        self.write_settings(s.with_shutdown(false)).await?;
        self.delay.delay_ms(self.config.conversion_delay_ms).await;
        Ok(())
    }

    /// Wakes the device, waits for a conversion, reads the temperature and
    /// returns to shutdown. Best for battery-powered, low-rate sampling.
    ///
    /// The device is put back to shutdown even if the read fails.
    pub async fn read_one_shot(&mut self) -> Result<Temperature, Error<I2C::Error>> {
        let s = self.settings().await?;
        self.write_settings(s.with_shutdown(false)).await?;
        self.delay.delay_ms(self.config.conversion_delay_ms).await;
        let t = self.temperature().await;
        let back = self.write_settings(s.with_shutdown(true)).await;
        let t = t?;
        back?;
        Ok(t)
    }

    /// Over-temperature threshold `T_os` (resolution 0.5 °C).
    pub async fn overtemp_threshold(&mut self) -> Result<Temperature, Error<I2C::Error>> {
        let raw = self.read_reg::<2>(register::OVERTEMP).await?;
        Ok(Temperature::from_half_degrees(half_degrees_from_register(
            raw,
        )))
    }

    /// Hysteresis threshold `T_hyst` (resolution 0.5 °C).
    pub async fn hysteresis(&mut self) -> Result<Temperature, Error<I2C::Error>> {
        let raw = self.read_reg::<2>(register::HYSTERESIS).await?;
        Ok(Temperature::from_half_degrees(half_degrees_from_register(
            raw,
        )))
    }

    /// Sets both thresholds. Values are rounded to the nearest 0.5 °C
    /// (ties upward).
    ///
    /// # Errors
    ///
    /// * [`Error::ThresholdOutOfRange`]: outside -55 °C..=+125 °C
    /// * [`Error::InvalidThresholds`]: `hysteresis >= overtemp`
    pub async fn set_thresholds(
        &mut self,
        overtemp: Temperature,
        hysteresis: Temperature,
    ) -> Result<(), Error<I2C::Error>> {
        let tos = checked_half::<I2C::Error>(overtemp)?;
        let thyst = checked_half::<I2C::Error>(hysteresis)?;
        if thyst >= tos {
            return Err(Error::InvalidThresholds);
        }
        self.write_threshold(register::OVERTEMP, tos).await?;
        self.write_threshold(register::HYSTERESIS, thyst).await
    }

    /// Sets `T_os`, checking it against the current `T_hyst`.
    pub async fn set_overtemp_threshold(
        &mut self,
        overtemp: Temperature,
    ) -> Result<(), Error<I2C::Error>> {
        let tos = checked_half::<I2C::Error>(overtemp)?;
        let thyst = self.hysteresis().await?.to_half_degrees();
        if thyst >= tos {
            return Err(Error::InvalidThresholds);
        }
        self.write_threshold(register::OVERTEMP, tos).await
    }

    /// Sets `T_hyst`, checking it against the current `T_os`.
    pub async fn set_hysteresis(
        &mut self,
        hysteresis: Temperature,
    ) -> Result<(), Error<I2C::Error>> {
        let thyst = checked_half::<I2C::Error>(hysteresis)?;
        let tos = self.overtemp_threshold().await?.to_half_degrees();
        if thyst >= tos {
            return Err(Error::InvalidThresholds);
        }
        self.write_threshold(register::HYSTERESIS, thyst).await
    }

    /// Consumes the driver and gives back the I²C bus and the delay.
    pub fn release(self) -> (I2C, D) {
        (self.i2c, self.delay)
    }

    async fn read_reg<const N: usize>(&mut self, reg: u8) -> Result<[u8; N], Error<I2C::Error>> {
        let mut buf = [0u8; N];
        self.i2c
            .write_read(self.address.get(), &[reg], &mut buf)
            .await
            .map_err(Error::I2c)?;
        Ok(buf)
    }

    async fn write_settings(&mut self, settings: Settings) -> Result<(), Error<I2C::Error>> {
        let byte = settings.to_byte();
        self.i2c
            .write(self.address.get(), &[register::CONFIGURATION, byte])
            .await
            .map_err(Error::I2c)?;
        if self.config.verify_writes {
            let back = self.read_reg::<1>(register::CONFIGURATION).await?[0];
            if Settings::masked(back) != Settings::masked(byte) {
                return Err(Error::VerifyFailed);
            }
        }
        Ok(())
    }

    async fn write_threshold(&mut self, reg: u8, half: i16) -> Result<(), Error<I2C::Error>> {
        let [hi, lo] = half_degrees_to_register(half);
        self.i2c
            .write(self.address.get(), &[reg, hi, lo])
            .await
            .map_err(Error::I2c)?;
        if self.config.verify_writes {
            let back = half_degrees_from_register(self.read_reg::<2>(reg).await?);
            if back != half {
                return Err(Error::VerifyFailed);
            }
        }
        Ok(())
    }
}

/// Converts to half degrees and checks the datasheet range.
fn checked_half<E>(t: Temperature) -> Result<i16, Error<E>> {
    let half = t.to_half_degrees();
    if (MIN_HALF_DEGREES..=MAX_HALF_DEGREES).contains(&half) {
        Ok(half)
    } else {
        Err(Error::ThresholdOutOfRange)
    }
}

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;
    use crate::test_util::{BusError, MockLm75a, RecDelay, block_on};

    fn driver(mock: MockLm75a) -> Lm75a<MockLm75a, RecDelay> {
        Lm75a::new(mock, RecDelay::default())
    }

    #[test]
    fn reads_positive_and_negative_temperatures() {
        let mut s = driver(MockLm75a::default());
        assert_eq!(block_on(s.temperature()).unwrap().milli_celsius(), 25_000);

        let mut m = MockLm75a::default();
        m.temp = [0xE7, 0x00];
        let mut s = driver(m);
        assert_eq!(block_on(s.temperature()).unwrap().milli_celsius(), -25_000);
        assert!((block_on(s.read_celsius()).unwrap() + 25.0).abs() < 1e-3);
    }

    #[test]
    fn rejects_out_of_spec_readings() {
        for raw in [[0x7F, 0xE0], [0xC8, 0x00]] {
            let mut m = MockLm75a::default();
            m.temp = raw;
            let mut s = driver(m);
            assert_eq!(block_on(s.temperature()), Err(Error::InvalidReading));
        }
    }

    #[test]
    fn init_applies_defaults_and_waits() {
        let mut s = driver(MockLm75a::default());
        block_on(s.init()).unwrap();
        let (i2c, d) = s.release();
        assert_eq!(i2c.writes, vec![vec![0x01, 0x00]]);
        assert_eq!(d.total_ms(), 100);
    }

    #[test]
    fn init_wakes_from_shutdown() {
        let mut m = MockLm75a::default();
        m.conf = 0x01;
        let mut s = driver(m);
        block_on(s.init()).unwrap();
        let (i2c, _) = s.release();
        assert_eq!(i2c.conf, 0x00);
    }

    #[test]
    fn init_detects_missing_device() {
        let mut m = MockLm75a::default();
        m.conf = 0xE0;
        let mut s = driver(m);
        assert_eq!(block_on(s.init()), Err(Error::DeviceNotFound));
        let (i2c, _) = s.release();
        assert!(i2c.writes.is_empty());
    }

    #[test]
    fn probe_can_be_disabled() {
        let mut m = MockLm75a::default();
        m.conf = 0xE0;
        let mut s = driver(m).with_config(Config::DEFAULT.with_probe_on_init(false));
        assert!(block_on(s.init()).is_ok());
    }

    #[test]
    fn thresholds_roundtrip() {
        let mut s = driver(MockLm75a::default());
        block_on(s.set_thresholds(Temperature::from_celsius(90), Temperature::from_celsius(80)))
            .unwrap();
        assert_eq!(
            block_on(s.overtemp_threshold()).unwrap().milli_celsius(),
            90_000
        );
        assert_eq!(block_on(s.hysteresis()).unwrap().milli_celsius(), 80_000);
        let (i2c, _) = s.release();
        assert_eq!(i2c.tos, [0x5A, 0x00]);
        assert_eq!(i2c.thyst, [0x50, 0x00]);
    }

    #[test]
    fn reads_power_on_default_thresholds() {
        let mut s = driver(MockLm75a::default());
        assert_eq!(
            block_on(s.overtemp_threshold()).unwrap().milli_celsius(),
            80_000
        );
        assert_eq!(block_on(s.hysteresis()).unwrap().milli_celsius(), 75_000);
    }

    #[test]
    fn threshold_ordering_is_enforced() {
        let mut s = driver(MockLm75a::default());
        let t = Temperature::from_celsius;
        assert_eq!(
            block_on(s.set_thresholds(t(80), t(80))),
            Err(Error::InvalidThresholds)
        );
        assert_eq!(
            block_on(s.set_thresholds(t(80), t(90))),
            Err(Error::InvalidThresholds)
        );
        // Current T_hyst is 75 °C.
        assert_eq!(
            block_on(s.set_overtemp_threshold(t(70))),
            Err(Error::InvalidThresholds)
        );
        // Current T_os is 80 °C.
        assert_eq!(
            block_on(s.set_hysteresis(t(85))),
            Err(Error::InvalidThresholds)
        );
        block_on(s.set_overtemp_threshold(t(85))).unwrap();
        block_on(s.set_hysteresis(t(82))).unwrap();
        let (i2c, _) = s.release();
        assert_eq!(i2c.tos, [0x55, 0x00]);
    }

    #[test]
    fn threshold_range_is_enforced() {
        let mut s = driver(MockLm75a::default());
        let t = Temperature::from_celsius;
        assert_eq!(
            block_on(s.set_thresholds(t(126), t(80))),
            Err(Error::ThresholdOutOfRange)
        );
        assert_eq!(
            block_on(s.set_thresholds(t(90), t(-56))),
            Err(Error::ThresholdOutOfRange)
        );
        block_on(s.set_thresholds(t(125), t(-55))).unwrap();
        let (i2c, _) = s.release();
        assert_eq!(i2c.thyst, [0xC9, 0x00]);
    }

    #[test]
    fn write_verification_catches_ignored_writes() {
        let mut m = MockLm75a::default();
        m.ignore_writes = true;
        let mut s = driver(m);
        let cfg = Settings::DEFAULT.with_shutdown(true);
        assert_eq!(block_on(s.set_settings(cfg)), Err(Error::VerifyFailed));

        let mut m = MockLm75a::default();
        m.ignore_writes = true;
        let mut s = driver(m).with_config(Config::DEFAULT.with_verify_writes(false));
        assert!(block_on(s.set_settings(cfg)).is_ok());
    }

    #[test]
    fn one_shot_returns_to_shutdown() {
        let mut m = MockLm75a::default();
        m.conf = 0x01;
        let mut s = driver(m);
        let t = block_on(s.read_one_shot()).unwrap();
        assert_eq!(t.milli_celsius(), 25_000);
        let (i2c, d) = s.release();
        assert_eq!(i2c.writes, vec![vec![0x01, 0x00], vec![0x01, 0x01]]);
        assert_eq!(i2c.conf, 0x01);
        assert_eq!(d.total_ms(), 100);
    }

    #[test]
    fn one_shot_shuts_down_even_when_reading_is_invalid() {
        let mut m = MockLm75a::default();
        m.temp = [0x7F, 0xE0];
        let mut s = driver(m);
        assert_eq!(block_on(s.read_one_shot()), Err(Error::InvalidReading));
        let (i2c, _) = s.release();
        assert_eq!(i2c.conf, 0x01);
    }

    #[test]
    fn shutdown_and_wake_preserve_other_bits() {
        let mut m = MockLm75a::default();
        m.conf = 0b0001_0110; // fault queue 4... interrupt + active high
        let mut s = driver(m);
        block_on(s.shutdown()).unwrap();
        assert_eq!(block_on(s.settings()).unwrap().to_byte(), 0b0001_0111);
        block_on(s.wake()).unwrap();
        let (i2c, d) = s.release();
        assert_eq!(i2c.conf, 0b0001_0110);
        assert_eq!(d.total_ms(), 100);
    }

    #[test]
    fn bus_errors_are_propagated() {
        let mut s = driver(MockLm75a::default().fail_on_op(1));
        assert_eq!(block_on(s.temperature()), Err(Error::I2c(BusError)));
    }

    #[test]
    fn custom_address_is_kept() {
        let s = driver(MockLm75a::default()).with_address(Address::from_pins(true, true, true));
        assert_eq!(s.address().get(), 0x4F);
    }
}
