/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Per-instruction peripheral clocking: LCD scheduling, serial, RTC and timers.

#![allow(unsafe_op_in_unsafe_fn)]

use crate::core::*;
use crate::lcd::*;
use crate::timing::*;
use crate::bus::*;

pub unsafe fn __gb_advance_peripherals(gb: &mut gb_s, mut inst_cycles: u32) {
    loop {
        gb.counter.cpu_bus_timing = 0;
        let timer_cycles = inst_cycles.saturating_sub(gb.counter.cpu_timer_cycles);
        __gb_tick_timer(gb, timer_cycles);
        let dma_cycles = inst_cycles.saturating_sub(gb.counter.cpu_bus_cycles);
        __gb_tick_oam_dma(gb, dma_cycles);
        if gb.mbc == Mbc::Mbc3
            && gb.rtc_real.reg.high as i32 & 0x40
                == 0
        {
            gb.counter.rtc_count = (gb.counter.rtc_count as u32)
                .wrapping_add(inst_cycles as u32)
                as u32 as u32;
            while gb.counter.rtc_count >= 4194304
            {
                gb.counter.rtc_count = gb.counter.rtc_count.wrapping_sub(RTC_CYCLES);
                if (gb.rtc_real.reg.sec as i32 == 63)
                    as i32 as i32
                    != 0
                {
                    gb.rtc_real.reg.sec = 0;
                } else {
                    gb.rtc_real.reg.sec = gb.rtc_real.reg.sec.wrapping_add(1);
                    if gb.rtc_real.reg.sec as i32 != 60 {
                        continue;
                    }
                    gb.rtc_real.reg.sec = 0;
                    if gb.rtc_real.reg.min as i32 == 63 {
                        gb.rtc_real.reg.min = 0;
                    } else {
                        gb.rtc_real.reg.min = gb.rtc_real.reg.min.wrapping_add(1);
                        if gb.rtc_real.reg.min as i32 != 60
                        {
                            continue;
                        }
                        gb.rtc_real.reg.min = 0;
                        if gb.rtc_real.reg.hour as i32 == 31
                        {
                            gb.rtc_real.reg.hour = 0;
                        } else {
                            gb.rtc_real.reg.hour = gb.rtc_real.reg.hour.wrapping_add(1);
                            if gb.rtc_real.reg.hour as i32
                                != 24
                            {
                                continue;
                            }
                            gb.rtc_real.reg.hour = 0;
                            gb.rtc_real.reg.yday = gb.rtc_real.reg.yday.wrapping_add(1);
                            if gb.rtc_real.reg.yday as i32
                                != 0
                            {
                                continue;
                            }
                            if gb.rtc_real.reg.high as i32
                                & 1
                                != 0
                            {
                                gb.rtc_real.reg.high = (gb.rtc_real.reg.high
                                    as i32
                                    | 0x80)
                                    as u8;
                            }
                            gb.rtc_real.reg.high = (gb.rtc_real.reg.high
                                as i32
                                ^ 1)
                                as u8;
                        }
                    }
                }
            }
        }
        if gb.sc() & SERIAL_SC_TX_START != 0 {
            let mut serial_cycles_0: u32 = SERIAL_CYCLES_1KB as u32;
            if gb.counter.serial_count == 0 && gb.gb_serial_tx.is_some() {
                gb.gb_serial_tx.expect("non-null function pointer")(
                    gb,
                    gb.sb(),
                );
            }
            if gb.sc() & 0x3 != 0
            {
                serial_cycles_0 = SERIAL_CYCLES_32KB as u32;
            }
            gb.counter.serial_count = gb.counter.serial_count.wrapping_add(inst_cycles);
            if gb.counter.serial_count >= serial_cycles_0 as u32 {
                let mut rx: u8 = 0;
                if gb.gb_serial_rx.is_some()
                    && gb.gb_serial_rx.expect("non-null function pointer")(gb, &mut rx)
                        as u32
                        == GB_SERIAL_RX_SUCCESS as i32 as u32
                {
                    gb.set_sb(rx);
                    gb.set_sc((gb.sc()
                            & 0x1));
                    gb.set_interrupt_flag((gb.interrupt_flag() | Interrupt::Serial.mask()));
                } else if gb.sc() & SERIAL_SC_CLOCK_SRC
                    != 0
                {
                    gb.set_sb(0xff);
                    gb.set_sc((gb.sc()
                            & 0x1));
                    gb.set_interrupt_flag((gb.interrupt_flag() | Interrupt::Serial.mask()));
                }
                gb.counter.serial_count = 0;
            }
        }

        if gb.lcdc() & LCDC_ENABLE == 0 {
            gb.counter.lcd_off_count = (gb.counter.lcd_off_count as u32)
                .wrapping_add(inst_cycles as u32)
                as u32 as u32;
            if gb.counter.lcd_off_count >= LCD_FRAME_CYCLES as u32 {
                gb.counter.lcd_off_count = (*gb)
                    .counter
                    .lcd_off_count
                    .wrapping_sub(LCD_FRAME_CYCLES as u32);
                gb.flags.gb_frame = (true_0 != 0) as bool;
            }
        } else {
            if inst_cycles > 1 {
                gb.counter.lcd_count = (*gb)
                    .counter
                    .lcd_count
                    .wrapping_add(inst_cycles >> gb.cgb.doubleSpeed as i32);
            } else {
                gb.counter.lcd_count = gb.counter.lcd_count.wrapping_add(inst_cycles);
            }
            if gb.counter.lcd_count >= LCD_LINE_CYCLES as u32 {
                gb.counter.lcd_count = (*gb)
                    .counter
                    .lcd_count
                    .wrapping_sub(LCD_LINE_CYCLES as u32);
                gb.set_ly((gb.ly() + 1));
                if gb.ly() == LCD_VERT_LINES {
                    gb.set_ly(0);
                }
                if gb.ly()
                    == gb.lyc()
                {
                    gb.set_stat((gb.stat() | STAT_LYC_COINC));
                    if gb.stat() & STAT_LYC_INTR != 0 {
                        gb.set_interrupt_flag((gb.interrupt_flag() | Interrupt::LcdStat.mask()));
                    }
                } else {
                    gb.set_stat((gb.stat()
                            & 0xfb));
                }
                if gb.ly() == LCD_HEIGHT {
                    gb.set_stat((gb.stat() & !STAT_MODE
                            | IO_STAT_MODE_VBLANK));
                    gb.flags.gb_frame = (true_0 != 0) as bool;
                    gb.set_interrupt_flag((gb.interrupt_flag() | Interrupt::VBlank.mask()));
                    gb.flags.lcd_blank = (false_0 != 0) as bool;
                    if gb.stat() & STAT_MODE_1_INTR != 0
                    {
                        gb.set_interrupt_flag((gb.interrupt_flag() | Interrupt::LcdStat.mask()));
                    }
                    if gb.direct.frame_skip() {
                        (*gb)
                            .display
                            .set_frame_skip_count(!gb.display.frame_skip_count() as bool);
                    }
                    if gb.direct.interlace()
                        && (!gb.direct.frame_skip()
                            || gb.display.frame_skip_count())
                    {
                        (*gb)
                            .display
                            .set_interlace_count(!gb.display.interlace_count() as bool);
                    }
                    if gb.flags.gb_halt
                        && gb.interrupt_enable() == 0
                    {
                        break;
                    }
                } else if (gb.ly()) < LCD_HEIGHT {
                    if gb.ly()
                        == 0
                    {
                        gb.display.WY = gb.wy();
                        gb.display.window_clear = 0;
                    }
                    gb.set_stat((gb.stat() & !STAT_MODE
                            | IO_STAT_MODE_OAM_SCAN));
                    if gb.cgb.cgbMode != 0
                        && gb.cgb.dmaActive == 0
                        && gb.cgb.dmaMode != 0
                    {
                        let mut i: u8 = 0;
                        while (i as i32) < 0x10 {
                            let mut val_4: u32 = __gb_read32(
                                gb,
                                ((gb.cgb.dmaSource as i32
                                    & 0xfff0)
                                    + i as i32)
                                    as u16,
                            );
                            __gb_write32(
                                gb,
                                ((gb.cgb.dmaDest as i32
                                    & 0x1ff0
                                    | 0x8000)
                                    + i as i32)
                                    as u16,
                                val_4,
                            );
                            i = (i as i32 + 4) as u8;
                        }
                        gb.cgb.dmaSource = (gb.cgb.dmaSource as i32
                            + 0x10)
                            as u16;
                        gb.cgb.dmaDest = (gb.cgb.dmaDest as i32
                            + 0x10)
                            as u16;
                        gb.cgb.dmaSize = gb.cgb.dmaSize.wrapping_sub(1);
                        if gb.cgb.dmaSize == 0 {
                            gb.cgb.dmaActive = 1;
                        }
                    }
                    if gb.stat() & STAT_MODE_2_INTR != 0
                    {
                        gb.set_interrupt_flag((gb.interrupt_flag() | Interrupt::LcdStat.mask()));
                    }
                }
            } else if gb.stat() & STAT_MODE
                == IO_STAT_MODE_LCD_DRAW
                && gb.counter.lcd_count >= LCD_MODE3_LCD_DRAW_END as u32
            {
                gb.set_stat((gb.stat() & !STAT_MODE
                        | IO_STAT_MODE_HBLANK));
                if gb.stat() & STAT_MODE_0_INTR != 0 {
                    gb.set_interrupt_flag(gb.interrupt_flag() | Interrupt::LcdStat.mask());
                }
            } else if gb.stat() & STAT_MODE
                == IO_STAT_MODE_OAM_SCAN
                && gb.counter.lcd_count >= LCD_MODE2_OAM_SCAN_END as u32
            {
                gb.set_stat((gb.stat() & !STAT_MODE
                        | IO_STAT_MODE_LCD_DRAW));
                if !gb.flags.lcd_blank {
                    __gb_draw_line(gb);
                }
            }
        }
        #[cfg(test)]
        if crate::sm83_test_bus::active() {
            break;
        }
        if !(gb.flags.gb_halt
            && gb.interrupt_flag()
                & gb.interrupt_enable()
                == 0)
        {
            break;
        }
        inst_cycles = __gb_halt_cycles_until_event(gb);
    }
}
