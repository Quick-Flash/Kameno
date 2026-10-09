/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! PIO I2S output with one permanently running DMA ring.

use supren_no_panic::{no_panic, panic_unproven};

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
    /// Captured from `D::number()` at construction — needed for `begin_stop()`'s
    /// `CHAN_ABORT` write, which addresses channels by bit position in a
    /// DMA-wide register, not through the per-channel register block
    /// `dma.regs()` otherwise uses. `embassy_rp::dma::Channel` doesn't
    /// expose its own number publicly, so this is the only place it's ever
    /// available to us.
    dma_number: u8,
    sm: StateMachine<'d, P, S>,
    _pio: PhantomData<P>,
}

impl<'d, P: Instance, const S: usize> PioI2sRing<'d, P, S> {
    #[panic_unproven(
        reason = "Embassy PIO setup and clock divider assert program, pin and clock invariants"
    )]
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

        let dma_number = D::number();
        let dma = dma::Channel::new(dma_peripheral, irq);

        Self {
            dma,
            dma_number,
            sm,
            _pio: PhantomData,
        }
    }

    /// Start DMA from ring. Caller must keep ring allocated and exclusively
    /// owned by this DMA stream until `try_finish_stop` returns `true`.
    ///
    /// # Safety
    /// Ring must be initialized, aligned to its byte size, and remain exclusively
    /// allocated to DMA until abort completes. WORDS must fit DMA ring-size bits.
    #[no_panic]
    pub unsafe fn start<const WORDS: usize>(&mut self, ring: *const [u32; WORDS]) {
        const {
            assert!(WORDS.is_power_of_two());
            assert!(WORDS <= (1 << 15) / core::mem::size_of::<u32>());
        }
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
            w.set_count(WORDS as u32);
        });
        regs.ctrl_trig().write(|w| {
            w.set_treq_sel(self.sm.tx_treq());
            w.set_data_size(pac::dma::vals::DataSize::SIZE_WORD);
            w.set_incr_read(true);
            w.set_incr_write(false);
            // RP DMA disables chaining by pointing CHAIN_TO back at this
            // channel. Its reset value is zero, which would make DMA_CH5
            // trigger DMA_CH0 if this transfer completes.
            w.set_chain_to(self.dma_number);
            w.set_ring_size((WORDS * 4).trailing_zeros() as u8);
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

    #[no_panic]
    pub fn read_position(&self, ring_base: usize, ring_len: usize) -> usize {
        compiler_fence(Ordering::Acquire);
        let address = self.dma.regs().read_addr().read() as usize;
        (address.wrapping_sub(ring_base) & (ring_len * 4 - 1)) / 4
    }

    /// Disable PIO and request DMA abort once. This does not wait for DMA.
    /// Caller must then retry `try_finish_stop`, yielding between checks,
    /// before reusing the ring or starting another stream.
    ///
    /// - Clearing the DMA channel's `EN` bit only *pauses* an in-progress
    ///   transfer, per the RP2350 datasheet's `CTRL_TRIG.EN` field
    ///   description — but this channel runs in `ENDLESS` mode, which by
    ///   design never completes on its own, so `BUSY` never clears from
    ///   that alone (confirmed on hardware: a `BUSY` spin-wait placed right
    ///   after clearing `EN` reliably exhausted its full budget and gave up
    ///   every time). Actually stopping an `ENDLESS` transfer requires
    ///   writing this channel's bit in the DMA-wide `CHAN_ABORT` register —
    ///   the same mechanism `embassy_rp::dma::Transfer::drop()` uses to
    ///   cancel a transfer early. Deliberately mirrors that reference
    ///   sequence exactly (`chan_abort()` then poll `busy`, nothing else,
    ///   no separate `EN` clear beforehand) rather than combining it with
    ///   an `EN`-clear step of our own, since only the exact reference
    ///   sequence is confirmed safe on this hardware. Per `CHAN_ABORT`'s
    ///   register doc: writing the bit aborts whatever's in progress, and
    ///   the bit (and `BUSY`) stay high until in-flight transfers have
    ///   flushed through the address/data FIFOs — polling `BUSY` after the
    ///   abort write is safe and necessary; restarting the channel before
    ///   it clears is unsafe.
    /// - Toggling the PIO state machine's enable bit alone does not reset
    ///   it — the SDK's own docs for `pio_sm_set_enabled` are explicit:
    ///   "if now enabled they continue exactly from where they left off."
    ///   Without an explicit restart, the next `start()` would resume
    ///   mid-instruction with a stale bit-shift counter and leftover FIFO
    ///   contents from the *previous* track. `clear_fifos` + `restart`
    ///   put it back in a clean state instead.
    #[no_panic]
    pub fn begin_stop(&mut self) {
        self.sm.set_enable(false);

        pac::DMA
            .chan_abort()
            .modify(|m| m.set_chan_abort(1 << self.dma_number));
    }

    /// Check abort completion once, then reset PIO only after DMA is idle.
    /// Must follow `begin_stop`. False leaves DMA ownership of the ring intact;
    /// yield before retrying. Never restart or clear the ring while waiting.
    #[must_use]
    #[no_panic]
    pub fn try_finish_stop(&mut self) -> bool {
        if self.dma.regs().ctrl_trig().read().busy() {
            return false;
        }

        self.sm.clear_fifos();
        self.sm.restart();

        // `restart()` (SM_RESTART) only resets the shift counters — per
        // embassy_rp's own implementation it does not touch the program
        // counter or X/Y. This program's PC was frozen wherever it
        // happened to be mid `left_data`/`right_data` bit-shift loop when
        // `set_enable(false)` above landed (timing-dependent, not at an
        // instruction boundary that means anything), with X at whatever
        // count it had reached. Left alone, the next `start()` resumes
        // from that same stale mid-loop position instead of the program's
        // entry point — garbled/misaligned bit timing for the first
        // stretch of the next track, until it happens to cycle back into
        // alignment on its own. Forcing PC back to instruction 0 (this
        // program's own first instruction, `mov x, y side 0b01`) also
        // reloads X fresh from Y — Y itself is never written after
        // construction, so this alone is a full reset, no separate
        // register poke needed.
        //
        // SAFETY: the state machine was disabled by `begin_stop` and its
        // FIFOs are already cleared, so forcing the PC to
        // the program's entry point can't corrupt anything currently in
        // flight. Raw instruction encoding (this program uses
        // `.side_set 2`, non-optional): opcode 0b000 (JMP), side-set
        // 0b01, delay 0b000, condition 0b000 (always), address 0b00000.
        unsafe {
            self.sm.exec_instr(0x0800);
        }

        true
    }
}
