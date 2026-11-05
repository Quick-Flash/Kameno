/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Timers, OAM DMA and CPU-bus clocking.

use crate::core::*;

impl<H: Host> Gb<H> {
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    pub(crate) fn timer_signal(&mut self, tac: u8) -> bool {
        if tac & IO_TAC_ENABLE_MASK == 0 {
            return false;
        }
        let divider = u16::from(self.io.timer.div) << 8 | self.counter.div_count as u16;
        let bit = match tac & IO_TAC_RATE_MASK {
            0 => 9,
            1 => 3,
            2 => 5,
            _ => 7,
        };
        divider & (1 << bit) != 0
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    pub(crate) fn timer_cycles_until_edge(&mut self) -> u32 {
        let tac = self.io.timer.tac;
        let period = [1024, 16, 64, 256][usize::from(tac & IO_TAC_RATE_MASK)];
        let divider = u32::from(self.io.timer.div) * 256 + self.counter.div_count;
        period - divider % period
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    pub(crate) fn halt_cycles_until_event(&mut self) -> u32 {
        self.flush_quiet();
        let mut cycles = INT_FAST16_MAX;
        if self.io.serial.sc & SERIAL_SC_TX_START != 0 {
            cycles = cycles.min(SERIAL_CYCLES.wrapping_sub(self.counter.serial_count));
        }
        if self.io.timer.tac & IO_TAC_ENABLE_MASK != 0 {
            cycles = cycles.min(self.timer_cycles_until_edge());
        }
        if self.io.lcd.lcdc & LCDC_ENABLE != 0 {
            // lcd_count measures dots since line start, so these are absolute
            // boundaries rather than the individual mode durations (172/204).
            let end = match self.io.lcd.stat & STAT_MODE {
                mode if mode == IO_STAT_MODE_OAM_SCAN => LCD_MODE2_OAM_SCAN_END,
                mode if mode == IO_STAT_MODE_LCD_DRAW => LCD_MODE3_LCD_DRAW_END,
                _ => LCD_LINE_CYCLES,
            };
            let remaining = end.saturating_sub(self.counter.lcd_count);
            cycles = cycles.min(remaining << self.cgb.double_speed);
        }
        if cycles == 0 { 4 } else { cycles }
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    pub(crate) fn increment_tima(&mut self) {
        if self.counter.tima_reload_delay != 0 {
            return;
        }
        self.io.timer.tima = self.io.timer.tima.wrapping_add(1);
        if self.io.timer.tima == 0 {
            self.counter.tima_reload_delay = 4;
        }
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    pub(crate) fn tick_timer(&mut self, cycles: u32) {
        self.host.profile_enter(ProfileZone::Timer);
        let tac = self.io.timer.tac;
        let divider = u32::from(self.io.timer.div) * 256 + self.counter.div_count;
        // Between events the timer only counts. Jump to one cycle before the
        // next TIMA falling edge and run that cycle (and every TIMA reload
        // delay cycle) exactly; the result equals stepping every cycle.
        let mut remaining = cycles;
        while remaining > 0 {
            if self.counter.tima_reload_delay != 0 {
                self.tick_timer_cycle(tac);
                remaining -= 1;
                continue;
            }
            let quiet = match timer_edge_period(tac) {
                Some(period) => {
                    let now = u32::from(self.io.timer.div) << 8 | self.counter.div_count;
                    let until_edge = period - (now & (period - 1));
                    until_edge - 1
                }
                None => u32::MAX,
            };
            if quiet >= remaining {
                self.advance_divider(remaining);
                break;
            }
            self.advance_divider(quiet);
            self.tick_timer_cycle(tac);
            remaining -= quiet + 1;
        }
        self.host.profile_exit();
        self.host.profile_enter(ProfileZone::Apu);
        self.advance_apu(cycles, divider);
        self.host.profile_exit();
    }

    /// One timer cycle: TIMA reload delay, DIV count, TIMA falling edge.
    #[inline(always)]
    fn tick_timer_cycle(&mut self, tac: u8) {
        self.counter.tima_reload_cycle = 0;
        if self.counter.tima_reload_delay != 0 {
            self.counter.tima_reload_delay -= 1;
            if self.counter.tima_reload_delay == 0 {
                self.io.timer.tima = self.io.timer.tma;
                self.io.interrupt.flag = self.io.interrupt.flag | (Interrupt::Timer.mask());
                self.counter.tima_reload_cycle = 1;
            }
        }

        let old_signal = self.timer_signal(tac);
        self.counter.div_count += 1;
        if self.counter.div_count == DIV_CYCLES {
            self.counter.div_count = 0;
            self.io.timer.div = self.io.timer.div.wrapping_add(1);
        }
        if old_signal && !self.timer_signal(tac) {
            self.increment_tima();
        }
    }

    /// Advances DIV by `cycles` with no TIMA edge or reload in between.
    #[inline(always)]
    pub(crate) fn advance_divider(&mut self, cycles: u32) {
        if cycles == 0 {
            return;
        }
        let total =
            (u32::from(self.io.timer.div) << 8 | self.counter.div_count).wrapping_add(cycles);
        self.counter.div_count = total & 0xff;
        self.io.timer.div = (total >> 8) as u8;
        self.counter.tima_reload_cycle = 0;
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    pub(crate) fn advance_apu(&mut self, cycles: u32, divider: u32) {
        if self.apu.audio_mem[0x16] & 0x80 == 0 {
            return;
        }
        // APU state has no effect on TIMA. Advance it after the timer loop,
        // splitting at frame-sequencer edges so length clocks stop wave time.
        let speed = self.cgb.double_speed;
        let period = 8192 << speed;
        let mut until_frame = period - (divider & (period - 1));
        let mut phase = if speed != 0 { divider & 1 } else { 0 };
        let mut remaining = cycles;
        while remaining >= until_frame {
            crate::apu::advance_wave(&mut self.apu, (until_frame + phase) >> speed);
            crate::apu::clock_frame_sequencer(&mut self.apu);
            remaining -= until_frame;
            until_frame = period;
            phase = 0;
        }
        crate::apu::advance_wave(&mut self.apu, (remaining + phase) >> speed);
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    pub(crate) fn oam_dma_byte(&mut self) {
        self.counter.oam_dma_cycle += 1;
        if self.counter.oam_dma_cycle == 4 {
            self.counter.oam_dma_cycle = 0;
            self.counter.oam_dma_bus_read = 1;
            let source = u16::from(self.counter.oam_dma_source) << 8;
            let value = self.read(source.wrapping_add(self.counter.oam_dma_index as u16));
            self.counter.oam_dma_bus_read = 0;
            self.oam[self.counter.oam_dma_index as usize] = value;
            self.counter.oam_dma_index += 1;
            if self.counter.oam_dma_index == OAM_SIZE {
                self.counter.oam_dma_active = false;
            }
        }
    }
    #[inline(always)]
    pub(crate) fn tick_oam_dma(&mut self, cycles: u32) {
        // Idle DMA changes nothing per cycle; skip the loop entirely.
        if self.counter.oam_dma_restart_delay != 0
            || self.counter.oam_dma_delay != 0
            || self.counter.oam_dma_active
        {
            self.tick_busy_oam_dma(cycles);
        }
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    fn tick_busy_oam_dma(&mut self, cycles: u32) {
        self.host.profile_enter(ProfileZone::OamDma);
        for _ in 0..cycles {
            if self.counter.oam_dma_restart_delay != 0 {
                self.oam_dma_byte();
                self.counter.oam_dma_restart_delay -= 1;
                if self.counter.oam_dma_restart_delay == 0 {
                    self.counter.oam_dma_source = self.counter.oam_dma_pending_source;
                    self.counter.oam_dma_index = 0;
                    self.counter.oam_dma_cycle = 0;
                }
            } else if self.counter.oam_dma_delay != 0 {
                self.counter.oam_dma_delay -= 1;
                if self.counter.oam_dma_delay == 0 {
                    self.counter.oam_dma_source = self.counter.oam_dma_pending_source;
                    self.counter.oam_dma_index = 0;
                    self.counter.oam_dma_cycle = 0;
                    self.counter.oam_dma_active = true;
                }
            } else if self.counter.oam_dma_active {
                self.oam_dma_byte();
            }
        }
        self.host.profile_exit();
    }
    #[inline(always)]
    pub(crate) fn tick_cpu_bus(&mut self, cycles: u32) {
        // A positive quiet budget proves OAM DMA idle and not reading (see
        // `quiet_cycles`; only an FF46 write starts it, and that zeroes the
        // budget), so there is nothing to tick.
        if self.counter.quiet_cycles != 0 {
            if self.counter.cpu_bus_timing != 0 {
                self.counter.cpu_bus_cycles += cycles;
            }
            return;
        }
        if self.counter.cpu_bus_timing != 0 && self.counter.oam_dma_bus_read == 0 {
            self.tick_oam_dma(cycles);
            self.counter.cpu_bus_cycles += cycles;
        }
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    pub(crate) fn catch_up_cpu_timer(&mut self, cycles: u32) {
        self.flush_quiet();
        if self.counter.cpu_bus_timing == 0 {
            return;
        }
        self.counter.quiet_cycles = 0;
        let remaining = cycles.saturating_sub(self.counter.cpu_timer_cycles);
        self.tick_timer(remaining);
        self.counter.cpu_timer_cycles += remaining;
    }
}

/// Divider cycles between TIMA falling edges for `tac`, or `None` when the
/// timer is off. The selected divider bit falls once per `2^(bit+1)` cycles.
#[inline(always)]
pub(crate) fn timer_edge_period(tac: u8) -> Option<u32> {
    if tac & IO_TAC_ENABLE_MASK == 0 {
        return None;
    }
    let bit = match tac & IO_TAC_RATE_MASK {
        0 => 9,
        1 => 3,
        2 => 5,
        _ => 7,
    };
    Some(1 << (bit + 1))
}
