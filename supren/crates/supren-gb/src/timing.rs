/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Timers, OAM DMA and CPU-bus clocking.

#![allow(unsafe_op_in_unsafe_fn)]

use crate::core::*;

pub(crate) unsafe fn __gb_timer_signal(gb: &mut gb_s, tac: u8) -> bool {
    if tac & IO_TAC_ENABLE_MASK as u8 == 0 {
        return false;
    }
    let divider =
        (gb.div() as u16) << 8 | gb.counter.div_count as u16;
    let bit = match tac & IO_TAC_RATE_MASK as u8 {
        0 => 9,
        1 => 3,
        2 => 5,
        _ => 7,
    };
    divider & (1 << bit) != 0
}

pub(crate) unsafe fn __gb_timer_cycles_until_edge(gb: &mut gb_s) -> u32 {
    let tac = gb.tac();
    let period = [1024, 16, 64, 256][(tac & IO_TAC_RATE_MASK as u8) as usize];
    let divider = (gb.div() as u32) * 256 + gb.counter.div_count;
    period - divider % period
}

pub(crate) unsafe fn __gb_halt_cycles_until_event(gb: &mut gb_s) -> u32 {
    let mut cycles = INT_FAST16_MAX as u32;
    if gb.sc() & SERIAL_SC_TX_START as u8 != 0 {
        cycles =
            cycles.min((SERIAL_CYCLES as u32).wrapping_sub(gb.counter.serial_count));
    }
    if gb.tac() & IO_TAC_ENABLE_MASK as u8 != 0 {
        cycles = cycles.min(__gb_timer_cycles_until_edge(gb));
    }
    if gb.lcdc() & LCDC_ENABLE as u8 != 0 {
        // lcd_count measures dots since line start, so these are absolute
        // boundaries rather than the individual mode durations (172/204).
        let end = match gb.stat() & STAT_MODE as u8 {
            mode if mode == IO_STAT_MODE_OAM_SCAN as u8 => LCD_MODE2_OAM_SCAN_END,
            mode if mode == IO_STAT_MODE_LCD_DRAW as u8 => LCD_MODE3_LCD_DRAW_END,
            _ => LCD_LINE_CYCLES,
        } as u32;
        let remaining = end.saturating_sub(gb.counter.lcd_count);
        cycles = cycles.min(remaining << gb.cgb.doubleSpeed);
    }
    if cycles == 0 { 4 } else { cycles }
}

pub(crate) unsafe fn __gb_increment_tima(gb: &mut gb_s) {
    if gb.counter.tima_reload_delay != 0 {
        return;
    }
    gb.set_tima(gb.tima().wrapping_add(1));
    if gb.tima() == 0 {
        gb.counter.tima_reload_delay = 4;
    }
}

pub(crate) unsafe fn __gb_tick_timer(gb: &mut gb_s, cycles: u32) {
    let tac = gb.tac();
    for _ in 0..cycles {
        gb.counter.tima_reload_cycle = 0;
        if gb.counter.tima_reload_delay != 0 {
            gb.counter.tima_reload_delay -= 1;
            if gb.counter.tima_reload_delay == 0 {
                gb.set_tima(gb.tma());
                gb.set_interrupt_flag(gb.interrupt_flag() | (Interrupt::Timer.mask() as u8));
                gb.counter.tima_reload_cycle = 1;
            }
        }

        let old_signal = __gb_timer_signal(gb, tac);
        gb.counter.div_count += 1;
        if gb.counter.div_count == DIV_CYCLES as u32 {
            gb.counter.div_count = 0;
            gb.set_div(gb.div().wrapping_add(1));
        }
        if old_signal && !__gb_timer_signal(gb, tac) {
            __gb_increment_tima(gb);
        }
    }
}

pub(crate) unsafe fn __gb_oam_dma_byte(gb: &mut gb_s) {
    gb.counter.oam_dma_cycle += 1;
    if gb.counter.oam_dma_cycle == 4 {
        gb.counter.oam_dma_cycle = 0;
        gb.counter.oam_dma_bus_read = 1;
        let source = (gb.counter.oam_dma_source as u16) << 8;
        let value = __gb_read(
            gb,
            source.wrapping_add(gb.counter.oam_dma_index as u16),
        );
        gb.counter.oam_dma_bus_read = 0;
        gb.oam[gb.counter.oam_dma_index as usize] = value;
        gb.counter.oam_dma_index += 1;
        if gb.counter.oam_dma_index == OAM_SIZE as u32 {
            gb.counter.oam_dma_active = 0;
        }
    }
}

pub(crate) unsafe fn __gb_tick_oam_dma(gb: &mut gb_s, cycles: u32) {
    for _ in 0..cycles {
        if gb.counter.oam_dma_restart_delay != 0 {
            __gb_oam_dma_byte(gb);
            gb.counter.oam_dma_restart_delay -= 1;
            if gb.counter.oam_dma_restart_delay == 0 {
                gb.counter.oam_dma_source = gb.counter.oam_dma_pending_source;
                gb.counter.oam_dma_index = 0;
                gb.counter.oam_dma_cycle = 0;
            }
        } else if gb.counter.oam_dma_delay != 0 {
            gb.counter.oam_dma_delay -= 1;
            if gb.counter.oam_dma_delay == 0 {
                gb.counter.oam_dma_source = gb.counter.oam_dma_pending_source;
                gb.counter.oam_dma_index = 0;
                gb.counter.oam_dma_cycle = 0;
                gb.counter.oam_dma_active = 1;
            }
        } else if gb.counter.oam_dma_active != 0 {
            __gb_oam_dma_byte(gb);
        }
    }
}

pub(crate) unsafe fn __gb_tick_cpu_bus(gb: &mut gb_s, cycles: u32) {
    if gb.counter.cpu_bus_timing != 0 && gb.counter.oam_dma_bus_read == 0 {
        __gb_tick_oam_dma(gb, cycles);
        gb.counter.cpu_bus_cycles += cycles;
    }
}

pub(crate) unsafe fn __gb_catch_up_cpu_timer(gb: &mut gb_s, cycles: u32) {
    if gb.counter.cpu_bus_timing == 0 {
        return;
    }
    let remaining = cycles.saturating_sub(gb.counter.cpu_timer_cycles);
    __gb_tick_timer(gb, remaining);
    gb.counter.cpu_timer_cycles += remaining;
}
