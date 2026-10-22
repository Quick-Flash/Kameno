/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Device transitions around the shared SM83 instruction boundary.
//!
//! The instruction vector format has no joypad/KEY1 clock environment. Its
//! opcode-fetch observations remain in the CPU step; real device execution
//! additionally consumes STOP padding and resolves its hardware state here.

#![allow(unsafe_op_in_unsafe_fn)]

use crate::core::{self, gb_s};

const RUNNING: u8 = 0;
const STOPPED: u8 = 1;
const BUTTON_HALT: u8 = 2;

// CGB-C hardware tests constrain the stopped-to-running boundary at M-cycle
// resolution: 0x20000 clocks plus one M-cycle after the DIV-reset boundary.
// See the pinned Gambatte divider/TIMA/LY cases in the G2f report.
const SPEED_SWITCH_CLOCKS: u32 = 0x20004;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Step {
    Executed,
    Advanced,
    Stopped,
}

unsafe fn pending_interrupt(gb: &mut gb_s) -> bool {
    gb.hram_io[core::IO_IF as usize].0 & gb.hram_io[core::IO_IE as usize].0 & 0x1f != 0
}

unsafe fn selected_inputs(gb: &mut gb_s) -> u8 {
    let select = gb.hram_io[core::IO_JOYP as usize].0 & 0x30;
    let physical = gb.direct.joypad;
    let mut lines = 0x0f;
    if select & 0x10 == 0 {
        lines &= physical >> 4;
    }
    if select & 0x20 == 0 {
        lines &= physical & 0x0f;
    }
    // Reads only: JOYP storage changes on CPU writes alone (as in the C core).
    lines
}

unsafe fn advance_idle(gb: &mut gb_s, limit: u32) -> u32 {
    // A bounded event slice also permits input and externally clocked devices
    // to be serviced between calls. This does not fetch or retire an opcode.
    let mut clocks = limit.min(256) as u32;
    if gb.hram_io[core::IO_LCDC as usize].0 & core::LCDC_ENABLE as u8 != 0 {
        let endpoint = match gb.hram_io[core::IO_STAT as usize].0 & 3 {
            2 => 80,
            3 => 252,
            _ => 456,
        };
        let dots = (endpoint as u32).saturating_sub(gb.counter.lcd_count);
        clocks = clocks.min((dots << gb.cgb.doubleSpeed).max(4));
    }
    gb.counter.cpu_bus_timing = 0;
    gb.counter.cpu_bus_cycles = 0;
    gb.counter.cpu_timer_cycles = 0;
    core::__gb_advance_peripherals(gb, clocks);
    clocks as u32
}

/// Advance one instruction or bounded device event.
///
/// # Safety
/// `gb` must point to a live, exclusively accessed initialized core, with valid
/// ROM/RAM/audio callbacks and state. A stopped result consumes no clock time.
pub unsafe fn step(gb: &mut gb_s) -> Step {
    if gb.counter.stop_state == STOPPED {
        if selected_inputs(gb) == 0x0f {
            return Step::Stopped;
        }
        gb.counter.stop_state = RUNNING;
        gb.hram_io[core::IO_IF as usize].0 |= core::Interrupt::Joypad.mask() as u8;
    }
    if gb.counter.stop_state == BUTTON_HALT {
        if !pending_interrupt(gb) {
            advance_idle(gb, 256);
            return Step::Advanced;
        }
        gb.counter.stop_state = RUNNING;
    }
    if gb.counter.speed_switch_remaining != 0 {
        if !pending_interrupt(gb) {
            let elapsed = advance_idle(gb, gb.counter.speed_switch_remaining);
            gb.counter.speed_switch_remaining -= elapsed;
            return Step::Advanced;
        }
        gb.counter.speed_switch_remaining = 0;
    }

    core::__gb_step_cpu_x(gb);
    if !gb.counter.stop_requested {
        return Step::Executed;
    }
    gb.counter.stop_requested = false;
    let pending = pending_interrupt(gb);
    let held = selected_inputs(gb) != 0x0f;
    if !pending {
        // The ignored padding belongs to the device STOP transition. It is
        // still read through the real mapped bus, including DMA restrictions.
        let _padding = core::__gb_read(gb, gb.cpu_reg.pc.reg);
        gb.cpu_reg.pc.reg = gb.cpu_reg.pc.reg.wrapping_add(1);
    }
    if held {
        if !pending {
            gb.counter.stop_state = BUTTON_HALT;
        }
        return Step::Executed;
    }

    core::__gb_write(gb, 0xff04, 0);
    if gb.cgb.cgbMode != 0 && gb.cgb.doubleSpeedPrep != 0 {
        gb.cgb.doubleSpeed ^= 1;
        gb.cgb.doubleSpeedPrep = 0;
        if !pending {
            gb.counter.speed_switch_remaining = SPEED_SWITCH_CLOCKS;
        }
    } else {
        gb.counter.stop_state = STOPPED;
    }
    Step::Executed
}
