/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! PIO I2S output with one permanently running DMA ring.

use core::marker::PhantomData;
use core::sync::atomic::{Ordering, compiler_fence};

use embassy_rp::dma;
use embassy_rp::dma::ChannelInstance;
use embassy_rp::pac;
use embassy_rp::pio::program::pio_asm;
use embassy_rp::pio::{
    Common, Config, Direction, FifoJoin, Instance, PioPin, ShiftConfig, ShiftDirection,
    StateMachine,
};
use embassy_rp::pio_programs::clock_divider::calculate_pio_clock_divider;
use embassy_rp::{Peri, interrupt};

const PIO_I2S_OUT_PROGRAM_CLK_MULTIPLIER: u32 = 2;

pub struct PioI2sRing<'d, P: Instance, const S: usize> {
    dma: dma::Channel<'d>,
    sm: StateMachine<'d, P, S>,
    _pio: PhantomData<P>,
}

impl<'d, P: Instance, const S: usize> PioI2sRing<'d, P, S> {
    pub fn new<D: ChannelInstance>(
        common: &mut Common<'d, P>,
        mut sm: StateMachine<'d, P, S>,
        dma_peripheral: Peri<'d, D>,
        irq: impl interrupt::typelevel::Binding<D::Interrupt, dma::InterruptHandler<D>> + 'd,
        data_pin: Peri<'d, impl PioPin>,
        bit_clock_pin: Peri<'d, impl PioPin>,
        lr_clock_pin: Peri<'d, impl PioPin>,
        sample_rate: u32,
        bit_depth: u32,
    ) -> Self {
        let program = pio_asm!(
            ".side_set 2",
            "mov x, y side 0b01",
            "left_data:",
            "out pins, 1 side 0b00",
            "jmp x-- left_data side 0b01",
            "out pins, 1 side 0b10",
            "mov x, y side 0b11",
            "right_data:",
            "out pins, 1 side 0b10",
            "jmp x-- right_data side 0b11",
            "out pins, 1 side 0b00",
        );
        let program = common.load_program(&program.program);
        let data_pin = common.make_pio_pin(data_pin);
        let bit_clock_pin = common.make_pio_pin(bit_clock_pin);
        let lr_clock_pin = common.make_pio_pin(lr_clock_pin);

        let mut config = Config::default();
        config.use_program(&program, &[&bit_clock_pin, &lr_clock_pin]);
        config.set_out_pins(&[&data_pin]);
        config.clock_divider = calculate_pio_clock_divider(
            sample_rate * bit_depth * 2 * PIO_I2S_OUT_PROGRAM_CLK_MULTIPLIER,
        );
        config.shift_out = ShiftConfig {
            threshold: 32,
            direction: ShiftDirection::Left,
            auto_fill: true,
        };
        config.fifo_join = FifoJoin::TxOnly;
        sm.set_config(&config);
        sm.set_pin_dirs(Direction::Out, &[&data_pin, &lr_clock_pin, &bit_clock_pin]);
        unsafe { sm.set_y(bit_depth - 2) };

        let dma = dma::Channel::new(dma_peripheral, irq);

        Self {
            dma,
            sm,
            _pio: PhantomData,
        }
    }

    /// Start DMA from ring. Caller must keep ring allocated and exclusively
    /// owned by this DMA stream until `stop` returns.
    pub unsafe fn start(&mut self, ring: *const u32, ring_len: usize) {
        assert!(ring_len.is_power_of_two());
        let regs = self.dma.regs();
        regs.read_addr().write_value(ring as u32);
        regs.write_addr().write_value(self.sm.tx_fifo_ptr() as u32);
        regs.trans_count().write(|w| {
            // ENDLESS never decrements the count and never triggers another
            // channel (including itself) — a plain, single-shot ring that
            // runs forever until explicitly disabled. TRIGGER_SELF was tried
            // first, but combined with CHAIN_TO pointing at this same
            // channel it double-fires on every wrap (the mode's own
            // self-retrigger *and* the chain-to-self trigger, per the
            // RP2350 datasheet), which glitched the ring badly enough to
            // wedge the system after tens of seconds of playback.
            w.set_mode(pac::dma::vals::TransCountMode::ENDLESS);
            w.set_count(ring_len as u32);
        });
        regs.ctrl_trig().write(|w| {
            w.set_treq_sel(self.sm.tx_treq());
            w.set_data_size(pac::dma::vals::DataSize::SIZE_WORD);
            w.set_incr_read(true);
            w.set_incr_write(false);
            w.set_ring_size((ring_len * 4).trailing_zeros() as u8);
            w.set_ring_sel(false);
            // Nothing awaits this channel's completion (no `Transfer` future),
            // so a per-block IRQ buys nothing but exposure to embassy's shared
            // DMA_IRQ_0 handler, which panics unconditionally on AHB errors
            // for whichever channel raised the interrupt. ENDLESS mode never
            // raises one regardless, but keep this explicit.
            w.set_irq_quiet(true);
            w.set_en(true);
        });
        compiler_fence(Ordering::SeqCst);
        self.sm.set_enable(true);
    }

    pub fn read_position(&self, ring_base: usize, ring_len: usize) -> usize {
        compiler_fence(Ordering::Acquire);
        let address = self.dma.regs().read_addr().read() as usize;
        (address.wrapping_sub(ring_base) & (ring_len * 4 - 1)) / 4
    }

    pub fn stop(&mut self) {
        self.sm.set_enable(false);
        self.dma.regs().ctrl_trig().modify(|w| w.set_en(false));
    }
}
