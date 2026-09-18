/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#[path = "../../../src/driver/mcp23017.rs"]
mod mcp23017;

use embassy_futures::block_on;
use embedded_hal::i2c::{ErrorKind, ErrorType, Operation};
use embedded_hal_async::{delay::DelayNs, i2c::I2c};

struct Bus {
    fail_at: Option<usize>,
    always_fail: bool,
    writes: Vec<[u8; 2]>,
}
impl ErrorType for Bus {
    type Error = ErrorKind;
}
impl I2c for Bus {
    async fn transaction(
        &mut self,
        address: u8,
        operations: &mut [Operation<'_>],
    ) -> Result<(), ErrorKind> {
        assert_eq!(address, 0x20);
        let [Operation::Write(bytes)] = operations else {
            panic!("expected register write")
        };
        self.writes.push((*bytes).try_into().unwrap());
        if self.always_fail || self.fail_at == Some(self.writes.len() - 1) {
            Err(ErrorKind::Bus)
        } else {
            Ok(())
        }
    }
}
#[derive(Default)]
struct Delay(usize);
impl DelayNs for Delay {
    async fn delay_ns(&mut self, ns: u32) {
        assert_eq!(ns, 5_000_000);
        self.0 += 1;
    }
}
const CONFIG: [[u8; 2]; 11] = [
    [0x0a, 0],
    [0, 0xff],
    [1, 0xff],
    [0x0c, 0xff],
    [0x0d, 0xff],
    [2, 0],
    [3, 0],
    [8, 0],
    [9, 0],
    [4, 0xff],
    [5, 0xff],
];

#[test]
fn every_partial_failure_restarts_complete_configuration() {
    for fail_at in 0..CONFIG.len() {
        let mut driver = mcp23017::Mcp23017::new_default(Bus {
            fail_at: Some(fail_at),
            always_fail: false,
            writes: Vec::new(),
        });
        let mut delay = Delay::default();
        assert!(block_on(driver.initialize_inputs(&mut delay)).is_ok());
        assert_eq!(delay.0, 1);
        let bus = driver.free();
        assert_eq!(&bus.writes[..=fail_at], &CONFIG[..=fail_at]);
        assert_eq!(&bus.writes[fail_at + 1..], &CONFIG);
    }
}
#[test]
fn persistent_failure_returns_error_after_bounded_retries() {
    let mut driver = mcp23017::Mcp23017::new_default(Bus {
        fail_at: None,
        always_fail: true,
        writes: Vec::new(),
    });
    let mut delay = Delay::default();
    assert!(block_on(driver.initialize_inputs(&mut delay)).is_err());
    assert_eq!(delay.0, 9);
    assert_eq!(driver.free().writes.len(), 10);
}
