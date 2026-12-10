# hasard-lm75a

[![Crates.io](https://img.shields.io/crates/v/hasard-lm75a.svg)](https://crates.io/crates/hasard-lm75a)
[![Docs.rs](https://img.shields.io/docsrs/hasard-lm75a)](https://docs.rs/hasard-lm75a)
[![CI](https://github.com/jorgeandrecastro/hasard-lm75a/actions/workflows/ci.yml/badge.svg)](https://github.com/jorgeandrecastro/hasard-lm75a/actions/workflows/ci.yml)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)
[![No Std](https://img.shields.io/badge/no__std-compatible-green.svg)](https://docs.rs/hasard-lm75a)
[![GitHub](https://img.shields.io/badge/GitHub-jorgeandrecastro-181717?logo=github)](https://github.com/jorgeandrecastro/hasard-lm75a)

Asynchronous `no_std` driver for the **LM75A** digital temperature sensor and
thermal watchdog over I²C, part of the
[Hasard](https://github.com/jorgeandrecastro/Hasard) ecosystem.

## Features

- Async API on `embedded-hal-async` 1.0, zero allocation, zero `unsafe`
- 0.125 °C temperature resolution, -55 °C to +125 °C, `f32` and
  **integer-only** conversions (°C, °F) for MCUs without an FPU
- Thermostat: over-temperature and hysteresis thresholds (0.5 °C steps) with
  range and ordering validation
- Typed configuration: shutdown, `OS` mode (comparator / interrupt),
  `OS` polarity, fault queue
- Low-power `read_one_shot()` (wake, convert, read, shutdown)
- Safety: device probing at init, optional read-back verification of every
  register write, plausibility check of every reading
- Validated I²C `Address` built from the `A0`/`A1`/`A2` pins
- Optional `defmt` support

## Backends

Select one of two mutually exclusive backends:

| Backend | Cargo configuration                                   | Time crate     |
|---------|-------------------------------------------------------|----------------|
| `riscv` | default                                               | `hasard-time`  |
| `arm`   | `default-features = false, features = ["arm"]`        | `embassy-time` |
| none    | `default-features = false` (bring your own `DelayNs`) | -              |

Do not enable features from both backend families, including their individual
`time-*` features. The application must provide the selected framework's time
driver.

## Installation

```toml
# RISC-V / Hasard
hasard-lm75a = "0.1"

# ARM / Embassy
hasard-lm75a = { version = "0.1", default-features = false, features = ["arm"] }
```

## Usage

```rust
use embedded_hal_async::i2c::I2c;
use hasard_lm75a::{Error, Lm75a, Temperature};

async fn run<I: I2c>(i2c: I) -> Result<(), Error<I::Error>> {
    let mut sensor = Lm75a::new_with_timer(i2c);
    sensor.init().await?;

    let t = sensor.temperature().await?;
    let celsius = t.celsius();             // f32
    let milli = t.milli_celsius();         // 25_125 = 25.125 °C, no FPU

    // Thermostat: OS active above 40 °C, released below 35 °C.
    sensor
        .set_thresholds(Temperature::from_celsius(40), Temperature::from_celsius(35))
        .await?;
    Ok(())
}
```

With your own delay: `Lm75a::new(i2c, my_delay)`.

### Choosing the address

The three low bits come from the `A0`/`A1`/`A2` pins (check the address
resistors on your board):

```rust
use hasard_lm75a::{Address, Lm75a};

let sensor = Lm75a::new_with_timer(i2c)
    .with_address(Address::from_pins(true, false, false)); // 0x49
```

### Low-power sampling

```rust
let t = sensor.read_one_shot().await?; // wake, convert, read, back to shutdown
```

### Configuring the `OS` pin

```rust
use hasard_lm75a::{FaultQueue, OsMode, OsPolarity, Settings};

sensor
    .set_settings(
        Settings::DEFAULT
            .with_os_mode(OsMode::Interrupt)
            .with_os_polarity(OsPolarity::ActiveHigh)
            .with_fault_queue(FaultQueue::Four),
    )
    .await?;
```

`OS` is an open-drain output: read it with your HAL's GPIO (for example an
async `Wait`), with a pull-up if your board has none.

### Driver options

```rust
use hasard_lm75a::Config;

let sensor = sensor.with_config(
    Config::DEFAULT
        .with_verify_writes(false) // skip register read-back
        .with_probe_on_init(false),
);
```

## Error handling

| Variant                     | Meaning                                          |
|-----------------------------|--------------------------------------------------|
| `Error::I2c(e)`             | Bus failure (NACK, arbitration, ...)             |
| `Error::DeviceNotFound`     | Reserved config bits set: no LM75A at address    |
| `Error::InvalidReading`     | Temperature outside -55 °C..=+125 °C             |
| `Error::ThresholdOutOfRange`| Threshold outside -55 °C..=+125 °C               |
| `Error::InvalidThresholds`  | Hysteresis not strictly below over-temperature   |
| `Error::VerifyFailed`       | Register read-back differs from what was written |

`Error` implements `Display` and `core::error::Error`.

## Wiring

| LM75A board | MCU                          |
|-------------|------------------------------|
| VCC         | 3.3 V                        |
| GND         | GND                          |
| SDA         | I²C SDA                      |
| SCL         | I²C SCL                      |
| OS          | GPIO input (optional alarm)  |

## Architecture

| Module        | Role                                                     |
|---------------|----------------------------------------------------------|
| `register`    | Pointer-register map and bit masks                       |
| `address`     | Validated I²C `Address`                                  |
| `config`      | Driver timing and safety options (`Config`)              |
| `settings`    | Configuration register (`Settings`, `OsMode`, ...)       |
| `temperature` | Fixed-point `Temperature`                                |
| `error`       | `Error<E>`                                               |
| `driver`      | `Lm75a`: init, temperature, thresholds, one-shot         |
| `delay`       | `TimerDelay` for the selected backend                    |

## API overview

| Item                              | Description                                     |
|-----------------------------------|-------------------------------------------------|
| `Lm75a::new_with_timer`           | Driver using the selected time backend          |
| `Lm75a::new`                      | Driver with your own `DelayNs`                  |
| `Lm75a::init`                     | Probe, apply defaults, wait first conversion    |
| `Lm75a::temperature`              | Read the temperature                            |
| `Lm75a::read_celsius`             | Shortcut returning `f32` °C                     |
| `Lm75a::read_one_shot`            | Wake, convert, read, shutdown                   |
| `Lm75a::shutdown` / `wake`        | Low-power control                               |
| `Lm75a::settings` / `set_settings`| Configuration register                          |
| `Lm75a::set_thresholds`           | Set `T_os` and `T_hyst` together                |
| `Lm75a::set_overtemp_threshold`   | Set `T_os` only                                 |
| `Lm75a::set_hysteresis`           | Set `T_hyst` only                               |
| `Lm75a::overtemp_threshold` / `hysteresis` | Read thresholds                        |
| `Lm75a::release`                  | Give back the I²C bus and the delay             |

## Minimum Supported Rust Version

Rust 1.85 or newer (edition 2024, like the other Hasard crates).

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or
  <http://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or
  <http://opensource.org/licenses/MIT>)

at your option.

### Contribution

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in the work by you, as defined in the Apache-2.0 license, shall be
dual licensed as above, without any additional terms or conditions.
