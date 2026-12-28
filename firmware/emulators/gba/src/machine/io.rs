/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::*;

impl<R: AsRef<[u32]>, I: Words<IWRAM_WORDS>> SystemBus<R, I> {
    pub(super) fn read_io(&mut self, address: Addr) -> u16 {
        match address & 0x3fe {
            0x000 => self.video.regs.dispcnt.read(),
            0x004 => {
                self.read_line_state();
                self.video.dispstat.read()
            }
            0x006 => {
                self.read_line_state();
                self.video.regs.vcount as u16
            }
            0x008..=0x00e => self.video.regs.bgcnt[((address & 0x3fe) as usize - 8) / 2].read(),
            0x0ba | 0x0c6 | 0x0d2 | 0x0de => {
                self.dma[((address & 0x3fe) as usize - 0xba) / 12].control()
            }
            0x048 => self.video.regs.win0.flags.bits() | (self.video.regs.win1.flags.bits() << 8),
            0x04a => {
                self.video.regs.winout_flags.bits() | (self.video.regs.winobj_flags.bits() << 8)
            }
            0x050 => self.video.regs.bldcnt.read(),
            0x060..=0x0a6 => {
                self.catch_up_audio();
                self.audio.read(address & !1)
            }
            0x052 => self.video.regs.bldalpha.read(),
            offset @ 0x100..=0x10e => {
                let index = ((offset - 0x100) / 4) as usize;
                let now = self.now();
                if offset & 2 != 0 {
                    self.effects = self.effects.wrapping_add(1);
                    return self.timers[index].control();
                }
                if now >= self.next_overflow {
                    self.advance_timers();
                }
                // No timer overflows before `next_overflow`: work the
                // counter out without advancing them (games poll it).
                let since = now - self.timers_at;
                let value = self.timers[index].counter_after(since);
                // A loop polling the counter is idle until it changes: the
                // same value read again bounds the skip instead of ending it.
                let read = (index as u32) << 16 | u32::from(value);
                match self.timers[index].cycles_until_change(since) {
                    Some(cycles) if read == self.last_timer_read => {
                        self.skip_limit = self.skip_limit.min(now + cycles);
                    }
                    _ => self.effects = self.effects.wrapping_add(1),
                }
                self.last_timer_read = read;
                value
            }
            offset @ (0x120..=0x12a | 0x134) => self.serial.read(offset),
            0x130 => self.keyinput,
            0x132 => self.key_control,
            0x200 => self.enabled_irq,
            0x202 => self.irq_flags,
            0x204 => self.wait_control,
            0x208 => u16::from(self.irq_master),
            0x300 => self.post_boot,
            _ => 0,
        }
    }

    /// The value of an aligned `LoadKind::U16` or `Word` read (`kind`) of an
    /// interrupt register, the buttons or the line counter, and whether it is a word;
    /// `None` for anything else, or if time has to be caught up first.
    #[cfg(feature = "jit")]
    #[inline(always)]
    pub(crate) fn quick_io(&self, addr: Addr, kind: u32) -> Option<(u32, bool)> {
        match (addr, kind) {
            // Polled by wait loops (Advance Wars: 1500 times a frame).
            (0x0400_0130, 2) => Some((u32::from(self.keyinput), false)),
            (0x0400_0200, 2) => Some((u32::from(self.enabled_irq), false)),
            (0x0400_0202, 2) => Some((u32::from(self.irq_flags), false)),
            (0x0400_0208, 2) => Some((u32::from(self.irq_master), false)),
            (0x0400_0200, 4) => Some((u32::from(self.enabled_irq) | u32::from(self.irq_flags) << 16, true)),
            (0x0400_0006, 2) if self.line_end_at == u64::MAX => Some((self.video.regs.vcount & 0xffff, false)),
            _ => None,
        }
    }

    /// An interrupt is raised and enabled: the CPU takes it as soon as its
    /// status register allows.
    pub(super) fn irq_waiting(&self) -> bool {
        self.irq_master && self.enabled_irq & self.irq_flags != 0
    }

    /// Write IE (0x200), IF (0x202) or IME (0x208).
    #[inline(always)]
    pub(super) fn read_save(&mut self, addr: Addr) -> u8 {
        // Games only poll a busy flash chip: pass the wait at once, up to
        // the next event, instead of running the polling loop.
        let now = self.now();
        let ready = self.save.busy_until().min(self.next_event());
        if ready > now {
            self.ticks += (ready - now) as u32;
            // More time than an idle loop's iteration takes went by.
            self.effects = self.effects.wrapping_add(1);
        }
        self.save.read(addr as u16, self.now())
    }

    pub(crate) fn write_irq_register(&mut self, offset: u32, value: u16) {
        match offset {
            0x200 => self.enabled_irq = value & INTERRUPTS,
            0x202 => self.irq_flags &= !value,
            0x208 => self.irq_master = value & 1 != 0,
            _ => {}
        }
    }

    pub(super) fn write_io(&mut self, address: Addr, value: u16) {
        let offset = address & 0x3fe;
        // Writes that can start DMA, change bus timing or halt end the batch
        // (timers below, if their next event moves closer). Graphics and
        // sound registers cannot, and `run_batch` looks for interrupts itself.
        if matches!(offset, 0x0b0..=0x0de | 0x132 | 0x204 | 0x300) {
            self.batch_break = true;
        }
        match offset {
            0x000 => self.video.write_dispcnt(value),
            0x004 => {
                self.catch_up_line_end(self.now());
                self.video.dispstat.write(value);
                // A new VCOUNT match may make the put-off line end raise
                // an interrupt: then it is an event again.
                if self.line_end_at != u64::MAX && !self.video.line_end_quiet() {
                    self.next_video = core::mem::replace(&mut self.line_end_at, u64::MAX);
                    self.batch_break = true;
                }
            }
            0x008..=0x054 => self.video.regs.write(offset, value),
            0x060..=0x0a6 => {
                self.catch_up_audio();
                self.audio.write(address & !1, value);
                // A FIFO or routing change can bring a refill request
                // closer.
                let next_timer = self.next_timer;
                self.update_next_timer();
                if self.next_timer < next_timer {
                    self.batch_break = true;
                }
            }
            0x0b0..=0x0de => {
                let reg = offset - 0x0b0;
                let channel = (reg / 12) as usize;
                // Overflows until now request what was fed until now.
                let sound = matches!(channel, 1 | 2);
                if sound {
                    self.count_timers();
                }
                self.dma[channel].write(channel, reg % 12, value);
                if sound {
                    self.update_next_timer();
                }
                self.refresh_dma_channel(channel);
            }
            0x100..=0x10e => {
                let index = ((offset - 0x100) / 4) as usize;
                if offset & 2 == 0 && !self.timers[index].enabled() {
                    self.timers[index].set_reload(value);
                    return;
                }
                // Off and staying off: flash routines do this for every byte.
                if offset & 2 != 0 && !self.timers[index].enabled() && value & 0x80 == 0 {
                    self.timers[index].set_control(index, value);
                    return;
                }
                let next_timer = self.next_timer;
                self.count_timers();
                if offset & 2 == 0 {
                    self.timers[index].set_reload(value);
                } else {
                    self.timers[index].set_control(index, value);
                }
                self.update_next_timer();
                if self.next_timer < next_timer || self.dma_active != 0 {
                    self.batch_break = true;
                }
            }
            0x120..=0x12a | 0x134 => {
                // A partner hears of a change at once.
                if self.serial.write(offset, value, self.now()) || self.serial.needs_host() {
                    self.batch_break = true;
                }
            }
            0x132 => {
                self.key_control = value & 0xc3ff;
                self.update_key_irq();
            }
            0x200 | 0x202 | 0x208 => self.write_irq_register(offset, value),
            0x204 => {
                self.wait_control = value & 0x5fff;
                let timing = access_timing(self.wait_control);
                // Translated blocks carry costs for the old wait states.
                #[cfg(feature = "jit")]
                if crate::jit::code_timing(&timing) != crate::jit::code_timing(&self.timing) {
                    self.code.flush_all();
                }
                self.timing = timing;
            }
            0x300 => {
                self.post_boot |= value & 1;
                self.halted = true;
            }
            _ => {}
        }
    }

}
