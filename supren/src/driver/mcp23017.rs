/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#![allow(dead_code)]

use supren_no_panic::{no_panic, panic_unproven};

use embedded_hal_async::i2c::I2c;

trait BitOps {
    fn set_bit(&mut self, bit: usize, value: bool);
    fn get_bit(&self, bit: usize) -> bool;
}

impl BitOps for u8 {
    #[no_panic]
    fn set_bit(&mut self, bit: usize, value: bool) {
        if value {
            *self |= 1u8.wrapping_shl(bit as u32);
        } else {
            *self &= !(1u8.wrapping_shl(bit as u32));
        }
    }

    #[no_panic]
    fn get_bit(&self, bit: usize) -> bool {
        self.wrapping_shr(bit as u32) & 1 == 1
    }
}

/// MCP23017 register addresses (IOCON.BANK = 0 mapping)
const IODIRA: u8 = 0x00;
const IODIRB: u8 = 0x01;
const IPOLA: u8 = 0x02;
const IPOLB: u8 = 0x03;
const GPINTENA: u8 = 0x04;
const GPINTENB: u8 = 0x05;
const DEFVALA: u8 = 0x06;
const DEFVALB: u8 = 0x07;
const INTCONA: u8 = 0x08;
const INTCONB: u8 = 0x09;
const IOCON: u8 = 0x0A; // also 0x0B mirror
const GPPUA: u8 = 0x0C;
const GPPUB: u8 = 0x0D;
const INTFA: u8 = 0x0E;
const INTFB: u8 = 0x0F;
const INTCAPA: u8 = 0x10;
const INTCAPB: u8 = 0x11;
const GPIOA: u8 = 0x12;
const GPIOB: u8 = 0x13;
const OLATA: u8 = 0x14;
const OLATB: u8 = 0x15;

/// Async MCP23017 driver (BANK=0 addressing)
///
/// I2C type must implement `embedded_hal_async::i2c::I2c`.
pub struct Mcp23017<I2C> {
    i2c: I2C,
    address: u8,
}

impl<I2C, E> Mcp23017<I2C>
where
    I2C: I2c<Error = E> + Unpin,
{
    /// Creates an expander with specific address.
    #[no_panic]
    pub fn new(i2c: I2C, address: u8) -> Self {
        Self { i2c, address }
    }

    /// Creates an expander with the default address (0x20).
    #[no_panic]
    pub fn new_default(i2c: I2C) -> Self {
        Mcp23017::new(i2c, 0x20)
    }

    #[no_panic]
    pub fn set_address(&mut self, address: u8) {
        self.address = address;
    }

    /// Borrow the bus for other devices sharing it.
    #[no_panic]
    pub fn i2c(&mut self) -> &mut I2C {
        &mut self.i2c
    }

    /// Consume driver and return the underlying I2C bus
    #[no_panic]
    pub fn free(self) -> I2C {
        self.i2c
    }

    /// Write a single register
    #[panic_unproven(
        reason = "async state machine; awaits hardware or timer futures outside driver proof"
    )]
    pub async fn write_register(&mut self, reg: u8, val: u8) -> Result<(), E> {
        let buf = [reg, val];
        self.i2c.write(self.address, &buf).await
    }

    /// Configure all pins as pulled-up inputs with change interrupts. Retry
    /// the entire sequence after an I2C failure; never accept partial setup.
    #[panic_unproven(
        reason = "async state machine; awaits hardware or timer futures outside driver proof"
    )]
    pub async fn initialize_inputs(
        &mut self,
        delay: &mut impl embedded_hal_async::delay::DelayNs,
    ) -> Result<(), E> {
        let mut attempts = 10;
        loop {
            let result = self.configure_inputs().await;
            if result.is_ok() {
                return result;
            }
            attempts -= 1;
            if attempts == 0 {
                return result;
            }
            delay.delay_ms(5).await;
        }
    }

    #[panic_unproven(
        reason = "async state machine; awaits hardware or timer futures outside driver proof"
    )]
    async fn configure_inputs(&mut self) -> Result<(), E> {
        self.configure_iocon(0x00).await?;
        self.set_direction(0xFFFF).await?;
        self.set_pullups(0xFFFF).await?;
        self.write_register(IPOLA, 0x00).await?;
        self.write_register(IPOLB, 0x00).await?;
        self.write_register(INTCONA, 0x00).await?;
        self.write_register(INTCONB, 0x00).await?;
        self.write_register(GPINTENA, 0xFF).await?;
        self.write_register(GPINTENB, 0xFF).await?;
        Ok(())
    }

    /// Read a single register
    #[panic_unproven(
        reason = "async state machine; awaits hardware or timer futures outside driver proof"
    )]
    pub async fn read_register(&mut self, reg: u8) -> Result<u8, E> {
        let mut buf = [0u8];
        self.i2c.write_read(self.address, &[reg], &mut buf).await?;
        Ok(buf[0])
    }

    /// Read both GPIOA and GPIOB and return as u16 (GPIOA = low byte, GPIOB = high byte)
    #[panic_unproven(
        reason = "async state machine; awaits hardware or timer futures outside driver proof"
    )]
    pub async fn read_gpio(&mut self) -> Result<u16, E> {
        let mut buf = [0u8; 2];
        // In BANK=0 layout consecutive registers GPIOA (0x12) then GPIOB (0x13)
        self.i2c
            .write_read(self.address, &[GPIOA], &mut buf)
            .await?;
        Ok((buf[0] as u16) | ((buf[1] as u16) << 8))
    }

    /// Write both OLATA/OLATB (output latches) from a u16 (low=GPIOA)
    #[panic_unproven(
        reason = "async state machine; awaits hardware or timer futures outside driver proof"
    )]
    pub async fn write_gpio(&mut self, value: u16) -> Result<(), E> {
        let buf = [OLATA, (value & 0xFF) as u8, ((value >> 8) & 0xFF) as u8];
        self.i2c.write(self.address, &buf).await
    }

    /// Set direction for both ports (1 = input, 0 = output). supply 16-bit mask.
    #[panic_unproven(
        reason = "async state machine; awaits hardware or timer futures outside driver proof"
    )]
    pub async fn set_direction(&mut self, mask: u16) -> Result<(), E> {
        let a = (mask & 0xFF) as u8;
        let b = ((mask >> 8) & 0xFF) as u8;
        // IODIRA, IODIRB
        self.write_register(IODIRA, a).await?;
        self.write_register(IODIRB, b).await?;
        Ok(())
    }

    /// Set direction for a single pin (pin 0..15). true=input, false=output
    #[panic_unproven(
        reason = "async state machine; awaits hardware or timer futures outside driver proof"
    )]
    pub async fn set_pin_direction(&mut self, pin: u8, input: bool) -> Result<(), E> {
        let (reg, bit) = if pin < 8 {
            (IODIRA, pin)
        } else {
            (IODIRB, pin - 8)
        };
        let mut v = self.read_register(reg).await?;
        v.set_bit(bit as usize, input);
        self.write_register(reg, v).await?;
        Ok(())
    }

    /// Read single pin level (true = high)
    #[panic_unproven(
        reason = "async state machine; awaits hardware or timer futures outside driver proof"
    )]
    pub async fn read_pin(&mut self, pin: u8) -> Result<bool, E> {
        let (reg, bit) = if pin < 8 {
            (GPIOA, pin)
        } else {
            (GPIOB, pin - 8)
        };
        let v = self.read_register(reg).await?;
        Ok(v.get_bit(bit as usize))
    }

    /// Write a single pin (only affects OLAT register)
    #[panic_unproven(
        reason = "async state machine; awaits hardware or timer futures outside driver proof"
    )]
    pub async fn write_pin(&mut self, pin: u8, high: bool) -> Result<(), E> {
        let (reg, bit) = if pin < 8 {
            (OLATA, pin)
        } else {
            (OLATB, pin - 8)
        };
        let mut v = self.read_register(reg).await?;
        v.set_bit(bit as usize, high);
        self.write_register(reg, v).await?;
        Ok(())
    }

    /// Enable/disable pull-ups for all pins using 16-bit mask (1=enable)
    #[panic_unproven(
        reason = "async state machine; awaits hardware or timer futures outside driver proof"
    )]
    pub async fn set_pullups(&mut self, mask: u16) -> Result<(), E> {
        let a = (mask & 0xFF) as u8;
        let b = ((mask >> 8) & 0xFF) as u8;
        self.write_register(GPPUA, a).await?;
        self.write_register(GPPUB, b).await?;
        Ok(())
    }

    /// Read the interrupt flags (INTFA, INTFB) as u16 (low = A)
    #[panic_unproven(
        reason = "async state machine; awaits hardware or timer futures outside driver proof"
    )]
    pub async fn read_int_flags(&mut self) -> Result<u16, E> {
        let a = self.read_register(INTFA).await?;
        let b = self.read_register(INTFB).await?;
        Ok((a as u16) | ((b as u16) << 8))
    }

    /// Read the interrupt capture registers (INTCAPA, INTCAPB) as u16 (low = A)
    /// These capture the GPIO state at the time of interrupt
    #[panic_unproven(
        reason = "async state machine; awaits hardware or timer futures outside driver proof"
    )]
    pub async fn read_int_capture(&mut self) -> Result<u16, E> {
        let a = self.read_register(INTCAPA).await?;
        let b = self.read_register(INTCAPB).await?;
        Ok((a as u16) | ((b as u16) << 8))
    }

    /// Convenience: configure IOCON register
    #[panic_unproven(
        reason = "async state machine; awaits hardware or timer futures outside driver proof"
    )]
    pub async fn configure_iocon(&mut self, value: u8) -> Result<(), E> {
        self.write_register(IOCON, value).await
    }
}
