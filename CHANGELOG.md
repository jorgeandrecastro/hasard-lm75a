# Changelog

## [0.1.0] - 2026-12-10

### Added
- Initial release.
- Async driver on `embedded-hal-async` 1.0 (`I2c` + `DelayNs`).
- Layered modules: `register`, `address`, `config`, `settings`, `temperature`,
  `error`, `driver`.
- Backend features aligned with the Hasard ecosystem: `riscv` / `time-riscv`
  (`hasard-time`) and `arm` / `time-arm` (`embassy-time`), mutually exclusive.
- `TimerDelay` and `Lm75a::new_with_timer` for the selected backend.
- Validated `Address` (`0x48..=0x4F`) built from the A0/A1/A2 pins.
- Fixed-point `Temperature` (0.125 °C) with float and integer-only conversions.
- Typed configuration register (`Settings`, `OsMode`, `OsPolarity`, `FaultQueue`).
- Thermostat thresholds with range and ordering validation.
- Shutdown / wake and `read_one_shot` for low-power sampling.
- Write verification (read-back) and device probing at init.
- `Error<E>` with `Display` and `core::error::Error`.
- Optional `defmt` feature.
