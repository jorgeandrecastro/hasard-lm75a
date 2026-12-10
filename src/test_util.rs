//! Shared mocks for unit tests.

use core::future::Future;
use core::task::{Context, Poll, Waker};
use embedded_hal_async::delay::DelayNs;
use embedded_hal_async::i2c::{ErrorKind, ErrorType, I2c, Operation};

pub fn block_on<F: Future>(f: F) -> F::Output {
    let mut f = core::pin::pin!(f);
    let mut cx = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(v) = f.as_mut().poll(&mut cx) {
            return v;
        }
    }
}

/// Delay that records the total time requested.
#[derive(Default)]
pub struct RecDelay {
    total_ns: u64,
}

impl RecDelay {
    pub fn total_ms(&self) -> u64 {
        self.total_ns / 1_000_000
    }
}

impl DelayNs for RecDelay {
    async fn delay_ns(&mut self, ns: u32) {
        self.total_ns += ns as u64;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BusError;

impl embedded_hal_async::i2c::Error for BusError {
    fn kind(&self) -> ErrorKind {
        ErrorKind::Other
    }
}

/// Simulated LM75A register file with a pointer register.
pub struct MockLm75a {
    pub temp: [u8; 2],
    pub conf: u8,
    pub thyst: [u8; 2],
    pub tos: [u8; 2],
    /// When set, register writes are silently dropped.
    pub ignore_writes: bool,
    /// Every write that carried data (not just a pointer), in order.
    pub writes: Vec<Vec<u8>>,
    pointer: u8,
    ops: usize,
    fail_on_op: Option<usize>,
}

impl Default for MockLm75a {
    /// Power-on state at 25 °C: T_os = 80 °C, T_hyst = 75 °C.
    fn default() -> Self {
        Self {
            temp: [0x19, 0x00],
            conf: 0x00,
            thyst: [0x4B, 0x00],
            tos: [0x50, 0x00],
            ignore_writes: false,
            writes: Vec::new(),
            pointer: 0,
            ops: 0,
            fail_on_op: None,
        }
    }
}

impl MockLm75a {
    /// Makes the n-th bus operation (1-based) fail.
    pub fn fail_on_op(mut self, n: usize) -> Self {
        self.fail_on_op = Some(n);
        self
    }
}

impl ErrorType for MockLm75a {
    type Error = BusError;
}

impl I2c for MockLm75a {
    async fn transaction(
        &mut self,
        _address: u8,
        operations: &mut [Operation<'_>],
    ) -> Result<(), Self::Error> {
        for op in operations {
            self.ops += 1;
            if self.fail_on_op == Some(self.ops) {
                return Err(BusError);
            }
            match op {
                Operation::Write(data) => {
                    self.pointer = data[0];
                    if data.len() > 1 {
                        self.writes.push(data.to_vec());
                        if !self.ignore_writes {
                            let p = &data[1..];
                            match self.pointer {
                                0x01 => self.conf = p[0],
                                0x02 => self.thyst = [p[0], p[1]],
                                0x03 => self.tos = [p[0], p[1]],
                                _ => {}
                            }
                        }
                    }
                }
                Operation::Read(buf) => {
                    let src: Vec<u8> = match self.pointer {
                        0x00 => self.temp.to_vec(),
                        0x01 => vec![self.conf],
                        0x02 => self.thyst.to_vec(),
                        _ => self.tos.to_vec(),
                    };
                    for (i, b) in buf.iter_mut().enumerate() {
                        *b = src.get(i).copied().unwrap_or(0);
                    }
                }
            }
        }
        Ok(())
    }
}
