/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#[derive(Clone, Copy, Default)]
pub(crate) struct Timer {
    reload: u16,
    counter: u16,
    control: u16,
    /// Accumulated master cycles toward the next prescaler tick.
    phase: u64,
}

impl Timer {
    /// The prescaler as a shift (1, 64, 256 or 1024 cycles a tick): a
    /// 64-bit divide is a call into the ROM on the 32-bit target.
    fn prescaler_shift(&self) -> u32 {
        [0, 6, 8, 10][usize::from(self.control & 3)]
    }

    pub(crate) fn enabled(&self) -> bool {
        self.control & 0x80 != 0
    }

    fn cascades(&self) -> bool {
        self.control & 4 != 0
    }

    pub(crate) fn irq_enabled(&self) -> bool {
        self.control & 0x40 != 0
    }

    #[cfg(test)]
    pub(crate) fn counter(&self) -> u16 {
        self.counter
    }

    pub(crate) fn control(&self) -> u16 {
        self.control
    }

    pub(crate) fn set_reload(&mut self, value: u16) {
        self.reload = value;
    }

    pub(crate) fn set_control(&mut self, index: usize, value: u16) {
        let previously_enabled = self.enabled();
        let previous_clock = self.control & 7;
        self.control = value & if index == 0 { 0xc3 } else { 0xc7 };
        if !previously_enabled && self.enabled() {
            self.counter = self.reload;
        }
        if !previously_enabled || self.control & 7 != previous_clock {
            self.phase = 0;
        }
    }

    /// Whether this timer counts the previous timer's overflows.
    pub(crate) fn counts_overflows(&self) -> bool {
        self.enabled() && self.cascades()
    }

    /// Counts left until this timer overflows, at least 1.
    pub(crate) fn ticks_until_overflow(&self) -> u64 {
        0x1_0000 - u64::from(self.counter)
    }

    /// Cycles from one overflow to the next.
    pub(crate) fn period(&self) -> u64 {
        (0x1_0000 - u64::from(self.reload)) << self.prescaler_shift()
    }

    pub(crate) fn cycles_until_overflow(&self) -> Option<u64> {
        (self.enabled() && !self.cascades())
            .then(|| ((0x1_0000 - u64::from(self.counter)) << self.prescaler_shift()) - self.phase)
    }

    /// The counter `cycles` from now, if no timer overflows before then.
    pub(crate) fn counter_after(&self, cycles: u64) -> u16 {
        if !self.enabled() || self.cascades() {
            return self.counter;
        }
        self.counter.wrapping_add(((self.phase + cycles) >> self.prescaler_shift()) as u16)
    }

    /// Cycles from `cycles` from now until the counter next changes, if it
    /// counts cycles.
    pub(crate) fn cycles_until_change(&self, cycles: u64) -> Option<u64> {
        if !self.enabled() || self.cascades() {
            return None;
        }
        let shift = self.prescaler_shift();
        Some((1 << shift) - ((self.phase + cycles) & ((1 << shift) - 1)))
    }

    /// Advance by master cycles in which no timer overflows.
    pub(crate) fn count(&mut self, cycles: u64) {
        if self.enabled() && !self.cascades() {
            let shift = self.prescaler_shift();
            let total = self.phase + cycles;
            self.phase = total & ((1 << shift) - 1);
            self.counter = self.counter.wrapping_add((total >> shift) as u16);
        }
    }

    /// Advance by host-independent master cycles and preceding timer overflows.
    pub(crate) fn advance(&mut self, cycles: u64, preceding_overflows: u64) -> u64 {
        if !self.enabled() {
            return 0;
        }
        let ticks = if self.cascades() {
            preceding_overflows
        } else {
            let shift = self.prescaler_shift();
            let total = self.phase + cycles;
            self.phase = total & ((1 << shift) - 1);
            total >> shift
        };
        let first = 0x1_0000 - u64::from(self.counter);
        if ticks < first {
            self.counter = self.counter.wrapping_add(ticks as u16);
            return 0;
        }
        let remaining = ticks - first;
        let period = 0x1_0000 - u64::from(self.reload);
        // Usually called before a second overflow: no divide then.
        if remaining < period {
            self.counter = self.reload + remaining as u16;
            return 1;
        }
        self.counter = self.reload + (remaining % period) as u16;
        1 + remaining / period
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counter_after_matches_advancing() {
        for control in [0x80, 0x81, 0x82, 0x83] {
            let mut timer = Timer::default();
            timer.set_reload(0x1234);
            timer.set_control(0, control);
            assert_eq!(timer.advance(1000, 0), 0);
            for cycles in [0, 1, 63, 64, 255, 1023, 1024, 5000] {
                let mut advanced = timer;
                if advanced.advance(cycles, 0) == 0 {
                    assert_eq!(timer.counter_after(cycles), advanced.counter(), "control {control:#x}, {cycles} cycles");
                }
            }
        }
    }

    #[test]
    fn overflow_reloads_and_clocks_a_cascaded_timer() {
        let mut first = Timer::default();
        first.set_reload(0xfffe);
        first.set_control(0, 0xc1);
        assert_eq!(first.cycles_until_overflow(), Some(128));
        assert_eq!(first.advance(127, 0), 0);
        assert_eq!(first.counter(), 0xffff);
        assert_eq!(first.cycles_until_overflow(), Some(1));

        let mut second = Timer::default();
        second.set_reload(0xffff);
        second.set_control(1, 0x84);
        assert_eq!(second.cycles_until_overflow(), None);
        assert_eq!(second.advance(1, first.advance(1, 0)), 1);
        assert_eq!(first.counter(), 0xfffe);
        assert_eq!(second.counter(), 0xffff);
    }
}
