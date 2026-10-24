/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Per-instruction peripheral clocking: LCD scheduling, serial, RTC and timers.


use crate::core::*;




impl<H: Host> Gb<H> {
    /// Copies one aligned CGB DMA block; CPU stall clocks remain unmodelled.
    #[inline(never)]
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    pub(crate) fn copy_cgb_dma_block(&mut self) {
        for offset in (0..16u16).step_by(4) {
            let value = self.read32((self.cgb.dma_source & 0xfff0).wrapping_add(offset));
            let destination = 0x8000 | ((self.cgb.dma_dest & 0xfff0).wrapping_add(offset) & 0x1fff);
            self.write32(destination, value);
        }
        self.cgb.dma_source = (self.cgb.dma_source & 0xfff0).wrapping_add(16);
        self.cgb.dma_dest = (self.cgb.dma_dest & 0xfff0).wrapping_add(16);
        self.cgb.dma_size -= 1;
        if self.cgb.dma_size == 0 || self.cgb.dma_dest == 0 {
            self.cgb.dma_size = 0;
            self.cgb.dma_active = 1;
        }
    }

    /// `run_frame`'s per-instruction step: a quiet instruction only moves
    /// its cycles from the budget to `quiet_pending`. Odd cycle counts take
    /// the eager path, so in double speed every deferred chunk is even and
    /// the halved LCD and wave clocks sum exactly.
    #[inline(always)]
    pub(crate) fn advance_batched(&mut self, inst_cycles: u32) {
        if inst_cycles & 1 == 0 && inst_cycles < self.counter.quiet_cycles {
            self.counter.quiet_cycles -= inst_cycles;
            self.counter.quiet_pending += inst_cycles;
            self.counter.cpu_bus_timing = 0;
        } else {
            self.advance_peripherals(inst_cycles);
        }
    }

    /// Applies deferred quiet cycles, exactly as the per-instruction quiet
    /// path would have. No event lies inside the deferred span, so the wave
    /// channel state, LCD and RTC enables and speed are those at its start.
    #[inline(always)]
    pub(crate) fn flush_quiet(&mut self) {
        let cycles = self.counter.quiet_pending;
        if cycles != 0 {
            self.counter.quiet_pending = 0;
            self.advance_quiet_counters(cycles);
        }
    }

    #[inline(always)]
    pub fn advance_peripherals(&mut self, inst_cycles: u32) {
        self.flush_quiet();
        self.host.profile_enter(ProfileZone::Peripherals);
        // One-cycle steps add a whole LCD dot even in double speed, which the
        // cycle budget does not account for; they take the full path.
        if inst_cycles < self.counter.quiet_cycles && inst_cycles > 1 {
            self.advance_quiet(inst_cycles);
        } else {
            self.advance_event(inst_cycles);
        }
        self.host.profile_exit();
    }

    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    fn advance_event(&mut self, inst_cycles: u32) {
        self.advance_peripherals_body(inst_cycles);
        self.counter.quiet_cycles = self.quiet_cycles();
    }

    /// What the full path does for an instruction that reaches no event:
    /// counters move, nothing else changes.
    #[inline(always)]
    fn advance_quiet(&mut self, cycles: u32) {
        self.counter.quiet_cycles -= cycles;
        self.counter.cpu_bus_timing = 0;
        self.advance_quiet_counters(cycles);
    }

    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    fn advance_quiet_counters(&mut self, cycles: u32) {
        let divider = u32::from(self.div()) << 8 | self.counter.div_count;
        self.advance_divider(cycles);
        // The budget stops before frame-sequencer clocks, so only the wave
        // timer and its read window can move here.
        let wave = &self.apu.chans[2];
        if wave.enabled != 0 && wave.powered != 0 || wave.wave.read_window != 0 {
            self.host.profile_enter(ProfileZone::Apu);
            self.advance_apu(cycles, divider);
            self.host.profile_exit();
        }
        if self.mbc == Mbc::Mbc3 && self.rtc_real[RTC_DAY_HIGH] & 0x40 == 0 {
            self.counter.rtc_count += cycles;
        }
        // A pending transfer only counts between its start and its end (the
        // budget stops before both).
        if self.sc() & SERIAL_SC_TX_START != 0 {
            self.counter.serial_count += cycles;
        }
        if self.lcdc() & LCDC_ENABLE == 0 {
            self.counter.lcd_off_count += cycles;
        } else {
            self.counter.lcd_count += cycles >> self.cgb.double_speed;
        }
    }

    /// Cycles until the next timer edge, APU frame-sequencer clock, LCD mode
    /// or line change, LCD-off frame, RTC second, or serial transfer start
    /// or end; zero while halted, or while TIMA reload or OAM DMA needs
    /// per-instruction work.
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    fn quiet_cycles(&self) -> u32 {
        let c = &self.counter;
        if self.flags.gb_halt
            || c.tima_reload_delay != 0
            || c.oam_dma_restart_delay != 0
            || c.oam_dma_delay != 0
            || c.oam_dma_active != 0
        {
            return 0;
        }
        // A transfer starts (`serial_tx`) on the full path at count 0 and
        // ends at its period, as in `advance_peripherals_body`. Games that
        // wait for a link partner leave one pending with the external clock.
        let serial = if self.sc() & SERIAL_SC_TX_START != 0 {
            let period = if self.sc() & 0x3 != 0 { SERIAL_CYCLES_32KB } else { SERIAL_CYCLES_1KB };
            if c.serial_count == 0 {
                return 0;
            }
            period.saturating_sub(c.serial_count)
        } else {
            u32::MAX
        };
        let now = u32::from(self.div()) << 8 | c.div_count;
        let mut quiet = match crate::timing::timer_edge_period(self.tac()) {
            Some(period) => period - (now & (period - 1)),
            None => u32::MAX,
        }
        .min(serial);
        if self.apu.audio_mem[0x16] & 0x80 != 0 {
            let period = 8192 << self.cgb.double_speed;
            quiet = quiet.min(period - (now & (period - 1)));
        }
        if self.lcdc() & LCDC_ENABLE == 0 {
            quiet = quiet.min(LCD_FRAME_CYCLES.saturating_sub(c.lcd_off_count));
        } else {
            let end = match self.stat() & STAT_MODE {
                mode if mode == IO_STAT_MODE_OAM_SCAN => LCD_MODE2_OAM_SCAN_END,
                mode if mode == IO_STAT_MODE_LCD_DRAW => LCD_MODE3_LCD_DRAW_END,
                _ => LCD_LINE_CYCLES,
            };
            quiet = quiet.min(end.saturating_sub(c.lcd_count) << self.cgb.double_speed);
        }
        if self.mbc == Mbc::Mbc3 && self.rtc_real[RTC_DAY_HIGH] & 0x40 == 0 {
            quiet = quiet.min(DMG_CLOCK_FREQ.saturating_sub(c.rtc_count));
        }
        quiet
    }

    #[inline(always)]
    fn advance_peripherals_body(&mut self, mut inst_cycles: u32) {
        loop {
            self.counter.cpu_bus_timing = 0;
            let timer_cycles = inst_cycles.saturating_sub(self.counter.cpu_timer_cycles);
            self.tick_timer(timer_cycles);
            let dma_cycles = inst_cycles.saturating_sub(self.counter.cpu_bus_cycles);
            self.tick_oam_dma(dma_cycles);
            if self.mbc == Mbc::Mbc3
                && self.rtc_real[RTC_DAY_HIGH] & 0x40
                    == 0
            {
                self.counter.rtc_count = self.counter.rtc_count
                    .wrapping_add(inst_cycles);
                while self.counter.rtc_count >= 4194304
                {
                    self.counter.rtc_count = self.counter.rtc_count.wrapping_sub(RTC_CYCLES);
                    if (self.rtc_real[RTC_SEC] == 63)
                        as i32
                        != 0
                    {
                        self.rtc_real[RTC_SEC] = 0;
                    } else {
                        self.rtc_real[RTC_SEC] = self.rtc_real[RTC_SEC].wrapping_add(1);
                        if self.rtc_real[RTC_SEC] != 60 {
                            continue;
                        }
                        self.rtc_real[RTC_SEC] = 0;
                        if self.rtc_real[RTC_MIN] == 63 {
                            self.rtc_real[RTC_MIN] = 0;
                        } else {
                            self.rtc_real[RTC_MIN] = self.rtc_real[RTC_MIN].wrapping_add(1);
                            if self.rtc_real[RTC_MIN] != 60
                            {
                                continue;
                            }
                            self.rtc_real[RTC_MIN] = 0;
                            if self.rtc_real[RTC_HOUR] == 31
                            {
                                self.rtc_real[RTC_HOUR] = 0;
                            } else {
                                self.rtc_real[RTC_HOUR] = self.rtc_real[RTC_HOUR].wrapping_add(1);
                                if self.rtc_real[RTC_HOUR]
                                    != 24
                                {
                                    continue;
                                }
                                self.rtc_real[RTC_HOUR] = 0;
                                self.rtc_real[RTC_DAY_LOW] = self.rtc_real[RTC_DAY_LOW].wrapping_add(1);
                                if self.rtc_real[RTC_DAY_LOW]
                                    != 0
                                {
                                    continue;
                                }
                                if self.rtc_real[RTC_DAY_HIGH]
                                    & 1
                                    != 0
                                {
                                    self.rtc_real[RTC_DAY_HIGH] = self.rtc_real[RTC_DAY_HIGH] | 0x80;
                                }
                                self.rtc_real[RTC_DAY_HIGH] = self.rtc_real[RTC_DAY_HIGH] ^ 1;
                            }
                        }
                    }
                }
            }
            if self.sc() & SERIAL_SC_TX_START != 0 {
                let mut serial_cycles_0: u32 = SERIAL_CYCLES_1KB;
                if self.counter.serial_count == 0 {
                    let byte = self.sb();
                    self.host.serial_tx(byte);
                }
                if self.sc() & 0x3 != 0
                {
                    serial_cycles_0 = SERIAL_CYCLES_32KB;
                }
                self.counter.serial_count = self.counter.serial_count.wrapping_add(inst_cycles);
                if self.counter.serial_count >= serial_cycles_0 {
                    let mut rx: u8 = 0;
                    if self.host.serial_rx(&mut rx)
                            == GbSerialRxRet::Success
                    {
                        self.set_sb(rx);
                        self.set_sc(self.sc()
                                & 0x1);
                        self.set_interrupt_flag(self.interrupt_flag() | Interrupt::Serial.mask());
                    } else if self.sc() & SERIAL_SC_CLOCK_SRC
                        != 0
                    {
                        self.set_sb(0xff);
                        self.set_sc(self.sc()
                                & 0x1);
                        self.set_interrupt_flag(self.interrupt_flag() | Interrupt::Serial.mask());
                    }
                    self.counter.serial_count = 0;
                }
            }

            if self.lcdc() & LCDC_ENABLE == 0 {
                self.counter.lcd_off_count = self.counter.lcd_off_count
                    .wrapping_add(inst_cycles);
                if self.counter.lcd_off_count >= LCD_FRAME_CYCLES {
                    self.counter.lcd_off_count = (*self)
                        .counter
                        .lcd_off_count
                        .wrapping_sub(LCD_FRAME_CYCLES);
                    self.flags.gb_frame = true;
                }
            } else {
                if inst_cycles > 1 {
                    self.counter.lcd_count = (*self)
                        .counter
                        .lcd_count
                        .wrapping_add(inst_cycles >> i32::from(self.cgb.double_speed));
                } else {
                    self.counter.lcd_count = self.counter.lcd_count.wrapping_add(inst_cycles);
                }
                if self.counter.lcd_count >= LCD_LINE_CYCLES {
                    self.counter.lcd_count = (*self)
                        .counter
                        .lcd_count
                        .wrapping_sub(LCD_LINE_CYCLES);
                    self.set_ly(self.ly() + 1);
                    if self.ly() == LCD_VERT_LINES {
                        self.set_ly(0);
                    }
                    if self.ly()
                        == self.lyc()
                    {
                        self.set_stat(self.stat() | STAT_LYC_COINC);
                        if self.stat() & STAT_LYC_INTR != 0 {
                            self.set_interrupt_flag(self.interrupt_flag() | Interrupt::LcdStat.mask());
                        }
                    } else {
                        self.set_stat(self.stat()
                                & 0xfb);
                    }
                    if self.ly() == LCD_HEIGHT {
                        self.set_stat(self.stat() & !STAT_MODE
                                | IO_STAT_MODE_VBLANK);
                        self.flags.gb_frame = true;
                        self.set_interrupt_flag(self.interrupt_flag() | Interrupt::VBlank.mask());
                        self.flags.lcd_blank = false;
                        if self.stat() & STAT_MODE_1_INTR != 0
                        {
                            self.set_interrupt_flag(self.interrupt_flag() | Interrupt::LcdStat.mask());
                        }
                        if self.direct.frame_skip {
                            (*self)
                                .display
                                .frame_skip_count = !self.display.frame_skip_count;
                        }
                        if self.direct.interlace
                            && (!self.direct.frame_skip
                                || self.display.frame_skip_count)
                        {
                            (*self)
                                .display
                                .interlace_count = !self.display.interlace_count;
                        }
                    } else if (self.ly()) < LCD_HEIGHT {
                        if self.ly()
                            == 0
                        {
                            self.display.window_y = self.wy();
                            self.display.window_clear = 0;
                        }
                        self.set_stat(self.stat() & !STAT_MODE
                                | IO_STAT_MODE_OAM_SCAN);
                        if self.cgb.cgb_mode != 0
                            && self.cgb.dma_active == 0
                            && self.cgb.dma_mode != 0
                        {
                            self.copy_cgb_dma_block();
                        }
                        if self.stat() & STAT_MODE_2_INTR != 0
                        {
                            self.set_interrupt_flag(self.interrupt_flag() | Interrupt::LcdStat.mask());
                        }
                    }
                } else if self.stat() & STAT_MODE
                    == IO_STAT_MODE_LCD_DRAW
                    && self.counter.lcd_count >= LCD_MODE3_LCD_DRAW_END
                {
                    self.set_stat(self.stat() & !STAT_MODE
                            | IO_STAT_MODE_HBLANK);
                    if self.stat() & STAT_MODE_0_INTR != 0 {
                        self.set_interrupt_flag(self.interrupt_flag() | Interrupt::LcdStat.mask());
                    }
                } else if self.stat() & STAT_MODE
                    == IO_STAT_MODE_OAM_SCAN
                    && self.counter.lcd_count >= LCD_MODE2_OAM_SCAN_END
                {
                    self.set_stat(self.stat() & !STAT_MODE
                            | IO_STAT_MODE_LCD_DRAW);
                    if !self.flags.lcd_blank {
                        self.draw_line();
                    }
                }
            }
            #[cfg(test)]
            if crate::sm83_test_bus::active() {
                break;
            }
            // A halted CPU with nothing to wake it returns at each frame end
            // (LCD on or off), so the frame loop never spins forever.
            if !(self.flags.gb_halt
                && self.interrupt_flag()
                    & self.interrupt_enable()
                    == 0)
                || self.flags.gb_frame
            {
                break;
            }
            inst_cycles = self.halt_cycles_until_event();
        }
    }
}
