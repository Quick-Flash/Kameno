/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Seiko S-3511A real-time clock on the cartridge GPIO port.
//!
//! The serial state machine follows mGBA's `src/gba/cart/gpio.c` (MPL-2.0,
//! commit `26b7884bc25a5933960f3cdcd98bac1ae14d42e2`), restructured around
//! Rust enums. The clock never reads host time itself: the caller supplies
//! Unix seconds with [`Rtc::set_time`].

/// Byte offsets of the GPIO registers inside cartridge ROM space.
pub(crate) const GPIO_DATA: u32 = 0xc4;
pub(crate) const GPIO_DIRECTION: u32 = 0xc6;
pub(crate) const GPIO_CONTROL: u32 = 0xc8;

const SCK: u8 = 1;
const SIO: u8 = 2;
const CS: u8 = 4;

/// The library string Seiko's RTC driver embeds in every game that uses it.
const DRIVER_SIGNATURE: &[u8] = b"SIIRTC_V";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Register {
    Reset,
    DateTime,
    ForceIrq,
    Control,
    Time,
    Unused,
}

impl Register {
    const fn from_command(command: u8) -> Self {
        match (command >> 4) & 7 {
            0 => Self::Reset,
            2 => Self::DateTime,
            3 => Self::ForceIrq,
            4 => Self::Control,
            6 => Self::Time,
            _ => Self::Unused,
        }
    }

    const fn len(self) -> u8 {
        match self {
            Self::DateTime => 7,
            Self::Control => 1,
            Self::Time => 3,
            _ => 0,
        }
    }
}

/// Where the chip-select handshake stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Link {
    Idle,
    /// Clock high with chip select low; waiting for chip select to rise.
    Starting,
    Selected,
}

/// A command byte that has been accepted and still has bytes to transfer.
#[derive(Clone, Copy, Debug)]
struct Command {
    register: Register,
    reading: bool,
    remaining: u8,
}

pub(crate) struct Rtc {
    pins: u8,
    direction: u8,
    readable: bool,
    link: Link,
    command: Option<Command>,
    shift: u8,
    bits: u8,
    control: u8,
    time: [u8; 7],
    unix_seconds: i64,
}

impl Rtc {
    pub(crate) const fn new() -> Self {
        Self {
            pins: 0,
            direction: 0,
            readable: false,
            link: Link::Idle,
            command: None,
            shift: 0,
            bits: 0,
            control: 0x40,
            time: [0; 7],
            unix_seconds: 0,
        }
    }

    /// Whether a cartridge contains Seiko's RTC driver.
    pub(crate) fn detect(rom: &[u8]) -> bool {
        // Compare only where the first byte matches: this runs over the whole ROM.
        rom.iter()
            .enumerate()
            .filter(|&(_, &byte)| byte == DRIVER_SIGNATURE[0])
            .any(|(start, _)| rom.get(start..start + DRIVER_SIGNATURE.len()) == Some(DRIVER_SIGNATURE))
    }

    /// Set the wall-clock time the guest sees on its next date or time read.
    pub(crate) fn set_time(&mut self, unix_seconds: i64) {
        self.unix_seconds = unix_seconds;
    }

    /// Read a GPIO register. Returns `None` while the port is write-only, so
    /// the bus falls back to the ROM bytes underneath.
    pub(crate) fn read(&self, offset: u32) -> Option<u16> {
        if !self.readable {
            return None;
        }
        Some(match offset {
            GPIO_DATA => u16::from(self.pins),
            GPIO_DIRECTION => u16::from(self.direction),
            GPIO_CONTROL => 1,
            _ => 0,
        })
    }

    pub(crate) fn write(&mut self, offset: u32, value: u16) {
        match offset {
            GPIO_DATA => {
                self.pins = (self.pins & !self.direction) | (value as u8 & self.direction & 0xf);
                self.clock_pins();
            }
            GPIO_DIRECTION => self.direction = value as u8 & 0xf,
            GPIO_CONTROL => self.readable = value & 1 != 0,
            _ => {}
        }
    }

    /// Drive the input pins (those the game configured as inputs).
    fn output(&mut self, pins: u8) {
        self.pins = (self.pins & self.direction) | (pins & !self.direction & 0xf);
    }

    fn clock_pins(&mut self) {
        let sck = self.pins & SCK != 0;
        let cs = self.pins & CS != 0;
        match self.link {
            Link::Idle => {
                if sck && !cs {
                    self.link = Link::Starting;
                }
            }
            Link::Starting => {
                self.link = match (sck, cs) {
                    (true, true) => Link::Selected,
                    (true, false) => Link::Starting,
                    _ => Link::Idle,
                };
            }
            Link::Selected if !sck => {
                // Falling clock edge: the game presents the next input bit.
                let bit = (self.pins & SIO) >> 1;
                self.shift = (self.shift & !(1 << self.bits)) | (bit << self.bits);
            }
            Link::Selected if cs => self.rising_edge(),
            Link::Selected => {
                // Chip select dropped: end of transfer.
                self.command = None;
                self.bits = 0;
                self.link = if sck { Link::Starting } else { Link::Idle };
                self.output(SCK);
            }
        }
    }

    fn rising_edge(&mut self) {
        match self.command {
            Some(command) if command.reading => {
                let bit = self.output_byte(command.register) >> self.bits & 1;
                self.output(SCK | CS | bit << 1);
                self.bits += 1;
                if self.bits == 8 {
                    self.bits = 0;
                    let remaining = command.remaining - 1;
                    self.command = (remaining > 0).then_some(Command { remaining, ..command });
                }
            }
            _ => {
                self.bits += 1;
                if self.bits == 8 {
                    self.receive_byte();
                }
            }
        }
    }

    fn receive_byte(&mut self) {
        let byte = self.shift;
        self.shift = 0;
        self.bits = 0;
        match self.command {
            None => {
                if byte & 0xf != 6 {
                    return;
                }
                let register = Register::from_command(byte);
                match register {
                    Register::Reset => self.control = 0,
                    Register::DateTime | Register::Time => self.latch_time(),
                    _ => {}
                }
                let remaining = register.len();
                self.command = (remaining > 0).then_some(Command { register, reading: byte & 0x80 != 0, remaining });
            }
            Some(command) => {
                if command.register == Register::Control {
                    self.control = byte;
                }
                let remaining = command.remaining - 1;
                self.command = (remaining > 0).then_some(Command { remaining, ..command });
            }
        }
    }

    fn output_byte(&self, register: Register) -> u8 {
        let Some(command) = self.command else { return 0 };
        match register {
            Register::Control => self.control,
            // A time-only read returns the last three date/time bytes.
            Register::DateTime | Register::Time => {
                self.time.get(usize::from(7 - command.remaining)).copied().unwrap_or(0)
            }
            _ => 0,
        }
    }

    fn latch_time(&mut self) {
        let days = self.unix_seconds.div_euclid(86_400);
        let seconds = self.unix_seconds.rem_euclid(86_400);
        let (year, month, day) = civil_from_days(days);
        let hour = (seconds / 3600) as u8;
        let hour = if self.control & 0x40 != 0 { hour } else { hour % 12 };
        self.time = [
            bcd(year.rem_euclid(100) as u8),
            bcd(month),
            bcd(day),
            bcd(days.wrapping_add(4).rem_euclid(7) as u8),
            bcd(hour),
            bcd((seconds / 60 % 60) as u8),
            bcd((seconds % 60) as u8),
        ];
    }
}

/// Days since the Unix epoch to a Gregorian date, after Howard Hinnant's
/// `civil_from_days`.
fn civil_from_days(days: i64) -> (i64, u8, u8) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(month <= 2), month as u8, day as u8)
}

const fn bcd(value: u8) -> u8 {
    ((value / 10) << 4) | (value % 10)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2004-09-17 12:34:56 UTC, a Friday.
    const FRIDAY: i64 = 1_095_424_496;

    struct Port(Rtc);

    impl Port {
        fn new() -> Self {
            let mut rtc = Rtc::new();
            rtc.set_time(FRIDAY);
            rtc.write(GPIO_CONTROL, 1);
            rtc.write(GPIO_DIRECTION, 7);
            Self(rtc)
        }

        fn pins(&mut self, value: u8) {
            self.0.write(GPIO_DATA, u16::from(value));
        }

        fn start(&mut self) {
            self.pins(SCK);
            self.pins(SCK | CS);
        }

        fn stop(&mut self) {
            self.pins(SCK);
        }

        /// Send a byte MSB first, as Seiko's driver does on the wire.
        fn send(&mut self, byte: u8) {
            for bit in (0..8).rev() {
                let sio = (byte >> bit & 1) << 1;
                self.pins(CS | sio);
                self.pins(CS | SCK | sio);
            }
        }

        fn receive(&mut self) -> u8 {
            self.0.write(GPIO_DIRECTION, u16::from(SCK | CS));
            let mut byte = 0;
            for bit in 0..8 {
                self.pins(CS);
                self.pins(CS | SCK);
                byte |= ((self.0.read(GPIO_DATA).unwrap() as u8 & SIO) >> 1) << bit;
            }
            self.0.write(GPIO_DIRECTION, 7);
            byte
        }
    }

    #[test]
    fn detects_driver_signature() {
        assert!(Rtc::detect(b"....SIIRTC_V001...."));
        assert!(!Rtc::detect(b"SIIRTC"));
    }

    #[test]
    fn control_round_trip() {
        let mut port = Port::new();
        port.start();
        port.send(0x62); // write control
        port.send(0x02); // 0x40, MSB first on the wire
        port.stop();
        port.start();
        port.send(0x63); // read control
        assert_eq!(port.receive(), 0x40);
        port.stop();
    }

    #[test]
    fn reads_date_and_time() {
        let mut port = Port::new();
        port.start();
        port.send(0x65); // read date/time
        let bytes: [u8; 7] = core::array::from_fn(|_| port.receive());
        assert_eq!(bytes, [0x04, 0x09, 0x17, 0x05, 0x12, 0x34, 0x56]);
        port.stop();

        port.start();
        port.send(0x67); // read time
        let bytes: [u8; 3] = core::array::from_fn(|_| port.receive());
        assert_eq!(bytes, [0x12, 0x34, 0x56]);
    }

    #[test]
    fn reset_clears_control() {
        let mut port = Port::new();
        port.start();
        port.send(0x60);
        port.stop();
        port.start();
        port.send(0x63);
        assert_eq!(port.receive(), 0);
    }

    #[test]
    fn write_only_port_reads_rom() {
        let mut rtc = Rtc::new();
        assert_eq!(rtc.read(GPIO_DATA), None);
        rtc.write(GPIO_CONTROL, 1);
        assert_eq!(rtc.read(GPIO_CONTROL), Some(1));
    }
}
