/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Device transitions around the shared SM83 instruction boundary.
//!
//! The instruction vector format has no joypad/KEY1 clock environment. Its
//! opcode-fetch observations remain in the CPU step; real device execution
//! additionally consumes STOP padding and resolves its hardware state here.


use crate::core::{self, Gb, Host};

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







/// Advance one instruction or bounded device event.
///
/// # Safety
/// `gb` must point to a live, exclusively accessed initialized core, with valid
/// ROM/RAM/audio callbacks and state. A stopped result consumes no clock time.



impl<H: Host> Gb<H> {
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    fn pending_interrupt(&mut self) -> bool {
        self.hram_io[core::IO_IF].0 & self.hram_io[core::IO_IE].0 & 0x1f != 0
    }
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    fn selected_inputs(&mut self) -> u8 {
        let select = self.hram_io[core::IO_JOYP].0 & 0x30;
        let physical = self.direct.joypad;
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
    #[inline(never)]
    fn advance_idle(&mut self, limit: u32) -> u32 {
        self.flush_quiet();
        // A bounded event slice also permits input and externally clocked devices
        // to be serviced between calls. This does not fetch or retire an opcode.
        let mut clocks = limit.min(256);
        if self.hram_io[core::IO_LCDC].0 & core::LCDC_ENABLE != 0 {
            let endpoint = match self.hram_io[core::IO_STAT].0 & 3 {
                2 => 80,
                3 => 252,
                _ => 456,
            };
            let dots = (endpoint as u32).saturating_sub(self.counter.lcd_count);
            clocks = clocks.min((dots << self.cgb.double_speed).max(4));
        }
        self.counter.cpu_bus_timing = 0;
        self.counter.cpu_bus_cycles = 0;
        self.counter.cpu_timer_cycles = 0;
        self.advance_peripherals(clocks);
        clocks
    }
    #[inline(always)]
    pub fn step(&mut self) -> Step {
        self.step_with::<false>()
    }
    /// One step. With `BATCH`, quiet instructions leave their cycles in
    /// `quiet_pending`; the caller must `flush_quiet` before returning to code
    /// that reads the peripheral counters.
    #[inline(always)]
    pub(crate) fn step_with<const BATCH: bool>(&mut self) -> Step {
        if let Some(step) = self.step_stopped() {
            return step;
        }
        self.step_cpu::<BATCH>();
        if !self.counter.stop_requested {
            return Step::Executed;
        }
        self.finish_stop()
    }
    /// STOP, button-halt and speed-switch idling, which run instead of an
    /// instruction. `None` once the CPU runs instructions again. Only
    /// `finish_stop` enters these states.
    #[inline(always)]
    pub(crate) fn step_stopped(&mut self) -> Option<Step> {
        if self.counter.stop_state == STOPPED {
            if self.selected_inputs() == 0x0f {
                return Some(Step::Stopped);
            }
            self.counter.stop_state = RUNNING;
            self.hram_io[core::IO_IF].0 |= core::Interrupt::Joypad.mask();
        }
        if self.counter.stop_state == BUTTON_HALT {
            if !self.pending_interrupt() {
                self.advance_idle(256);
                return Some(Step::Advanced);
            }
            self.counter.stop_state = RUNNING;
        }
        if self.counter.speed_switch_remaining != 0 {
            if !self.pending_interrupt() {
                let elapsed = self.advance_idle(self.counter.speed_switch_remaining);
                self.counter.speed_switch_remaining -= elapsed;
                return Some(Step::Advanced);
            }
            self.counter.speed_switch_remaining = 0;
        }
        None
    }
    /// Device side of a STOP the CPU just requested.
    #[inline(never)]
    #[cfg_attr(target_os = "none", unsafe(link_section = ".gb_ramfunc"))]
    pub(crate) fn finish_stop(&mut self) -> Step {
        self.counter.stop_requested = false;
        let pending = self.pending_interrupt();
        let held = self.selected_inputs() != 0x0f;
        if !pending {
            // The ignored padding belongs to the device STOP transition. It is
            // still read through the real mapped bus, including DMA restrictions.
            let _padding = self.read(self.cpu_reg.pc);
            self.cpu_reg.pc = self.cpu_reg.pc.wrapping_add(1);
        }
        if held {
            if !pending {
                self.counter.stop_state = BUTTON_HALT;
            }
            return Step::Executed;
        }

        self.write(0xff04, 0);
        if self.cgb.cgb_mode != 0 && self.cgb.double_speed_prep != 0 {
            self.cgb.double_speed ^= 1;
            self.cgb.double_speed_prep = 0;
            if !pending {
                self.counter.speed_switch_remaining = SPEED_SWITCH_CLOCKS;
            }
        } else {
            self.counter.stop_state = STOPPED;
        }
        Step::Executed
    }
}
