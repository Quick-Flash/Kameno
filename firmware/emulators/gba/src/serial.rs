/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The link port. Another GBA is reached through messages that the host
//! carries, in order and without loss.
//!
//! Only multi-player mode has a partner. Its transfers swap 16 bits between
//! the units at a moment the parent chooses, and games count on both units'
//! clocks going alike. So the units say how far they are, and
//! - the child runs up to where the parent was last. It hears of a transfer
//!   before it gets there, and then takes part at the exact cycle.
//! - the parent stops at the end of a transfer until the child's half is
//!   there, and otherwise when it is [`LEAD`] ahead of the child.
//!
//! Asked at the transfer, the child's half would come late: the units would
//! emulate in turns. But games write it soon after the transfer before. So
//! once that was so [`TRUST`] times in a row, the child sends it ahead, and
//! both emulate at the same time.

/// A message to the other unit: its kind, the transfer's number, 16 bits of data, and the
/// low half of the parent's clock.
pub type Message = [u8; 8];

/// The sender is in multi-player mode, or no longer.
const READY: u8 = 1;
/// The parent's half of a transfer.
const START: u8 = 2;
/// The child's half.
const REPLY: u8 = 3;
/// Only the time.
const TIME: u8 = 4;

/// How often to tell the time, in cycles: 16 times a frame.
const TELL: u64 = 17_556;
/// A frame.
const LEAD: u64 = 280_896;
const TRUST: u8 = 64;
/// Games pause longer than this between transfers: 13,000 cycles at least.
const PAUSE: u64 = 10_240;

const BUSY: u16 = 1 << 7;
const IRQ_ENABLE: u16 = 1 << 14;
/// What a line without a unit reads as.
const NOTHING: u16 = 0xffff;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// 8 or 32 bits at a time, with a clock line.
    Normal { bits: u32 },
    Multi,
    /// UART, general purpose and JOY bus.
    Other,
}

pub(crate) struct Serial {
    control: u16,
    rcnt: u16,
    /// SIOMULTI0-3; the first two are SIODATA32.
    data: [u16; 4],
    /// SIOMLT_SEND, also SIODATA8.
    send: u16,
    /// Another GBA is on the cable; whether this one is the parent.
    parent: Option<bool>,
    other_ready: bool,
    told_ready: bool,
    /// A START or REPLY to send.
    out: Option<(u8, u16)>,
    /// The last transfer's number.
    number: u8,
    /// The parent sent its half and has no answer yet.
    asked: bool,
    /// Its half.
    sent: u16,
    /// The child's halves, and for which transfers. Two, as the child may be
    /// past the end of a transfer before the parent, and send the next.
    replies: [Option<(u8, u16)>; 2],
    /// At the child, transfers to come: start, number and the parent's half.
    /// Two, as the parent may start the next one before the child came to
    /// the first, when it has the child's half ahead.
    asking: [Option<(u64, u8, u16)>; 2],
    answered: Option<[u16; 2]>,
    /// At the child: when the last transfer ended, and the shortest time
    /// from there to the next. After three quarters of that, its next half
    /// counts as settled: when that is, what it was then, and for how many
    /// transfers in a row that was right.
    ended: u64,
    shortest: u64,
    settles: u64,
    settled: Option<u16>,
    steady: u8,
    /// The parent's clock less this unit's, once the parent told it.
    offset: Option<u32>,
    told: u64,
    /// How far this unit may run.
    pub(crate) limit: u64,
    /// When the transfer ends; else `u64::MAX`.
    end: u64,
    /// The next event: `end` or a start.
    pub(crate) due: u64,
    /// Whether the clock stands still at `due`.
    waiting: bool,
}

impl Serial {
    pub(crate) const fn new() -> Self {
        Self {
            control: 0,
            rcnt: 0,
            data: [0; 4],
            send: 0,
            parent: None,
            other_ready: false,
            told_ready: false,
            out: None,
            number: 0,
            asked: false,
            sent: 0,
            replies: [None; 2],
            asking: [None; 2],
            answered: None,
            ended: 0,
            shortest: u64::MAX,
            settles: u64::MAX,
            settled: None,
            steady: 0,
            offset: None,
            told: 0,
            limit: u64::MAX,
            end: u64::MAX,
            due: u64::MAX,
            waiting: false,
        }
    }

    fn mode(&self) -> Mode {
        match (self.rcnt >> 15, self.control >> 12 & 3) {
            (0, 0) => Mode::Normal { bits: 8 },
            (0, 1) => Mode::Normal { bits: 32 },
            (0, 2) => Mode::Multi,
            _ => Mode::Other,
        }
    }

    /// The host has something to do before emulation goes on.
    pub(crate) fn connected(&self) -> bool {
        self.parent.is_some()
    }

    pub(crate) fn needs_host(&self) -> bool {
        self.waiting || self.out.is_some() || self.ready_changed()
    }

    fn ready_changed(&self) -> bool {
        self.parent.is_some() && self.told_ready != (self.mode() == Mode::Multi)
    }

    pub(crate) fn connect(&mut self, parent: Option<bool>) {
        if self.parent == parent {
            return;
        }
        self.parent = parent;
        (self.other_ready, self.told_ready) = (false, false);
        (self.offset, self.limit) = (parent.filter(|&parent| parent).map(|_| 0), u64::MAX);
        (self.out, self.asking, self.settled) = (None, [None; 2], None);
        (self.settles, self.steady) = (u64::MAX, 0);
        // Nobody will answer.
        self.replies = [self.asked.then_some((self.number, NOTHING)), None];
        self.update_due();
    }

    fn update_due(&mut self) {
        self.due = self.asking[0].map_or(u64::MAX, |(at, ..)| at).min(self.end).min(self.settles);
    }

    pub(crate) fn take_message(&mut self, now: u64) -> Option<Message> {
        let (kind, data) = if self.ready_changed() {
            self.told_ready = !self.told_ready;
            // The parent forgets what was sent ahead.
            (self.settled, self.steady) = (None, 0);
            (READY, u16::from(self.told_ready))
        } else if let Some(out) = self.out.take() {
            out
        } else if self.offset.is_some()
            && (now >= self.told + TELL || now != self.told && (self.waiting || now >= self.limit))
        {
            (TIME, 0)
        } else {
            return None;
        };
        self.told = now;
        let [low, high] = data.to_le_bytes();
        let [t0, t1, t2, t3] = (now as u32).wrapping_add(self.offset.unwrap_or(0)).to_le_bytes();
        Some([kind, self.number, low, high, t0, t1, t2, t3])
    }

    pub(crate) fn receive(&mut self, [kind, number, low, high, t0, t1, t2, t3]: Message, now: u64) {
        let Some(parent) = self.parent else { return };
        let data = u16::from_le_bytes([low, high]);
        let time = u32::from_le_bytes([t0, t1, t2, t3]);
        // The clocks go together from the parent's first message on.
        let offset = *self.offset.get_or_insert(time.wrapping_sub(now as u32));
        let ahead = time.wrapping_sub(offset).wrapping_sub(now as u32) as i32;
        let at = now.saturating_add_signed(i64::from(ahead));
        let limit = match kind {
            _ if parent => at + LEAD,
            // The next one does not follow at once. Should it, it is late
            // by less than this.
            START if self.steady >= TRUST => at + self.transfer_cycles() + self.settling().min(PAUSE),
            _ => at,
        };
        // The parent's clock does not go back.
        self.limit = if self.limit == u64::MAX { limit } else { self.limit.max(limit) };
        match kind {
            READY => {
                self.other_ready = data != 0;
                if !self.asked {
                    self.replies = [None; 2];
                }
            }
            START if !parent => {
                let free = usize::from(self.asking[0].is_some());
                self.asking[free] = Some((at, number, data));
                self.update_due();
            }
            REPLY => {
                if self.replies[1].is_some() {
                    self.replies.swap(0, 1);
                }
                self.replies[usize::from(self.replies[0].is_some())] = Some((number, data));
            }
            _ => {}
        }
    }

    pub(crate) fn read(&self, offset: u32) -> u16 {
        match offset {
            0x120..=0x126 => self.data[(offset as usize - 0x120) / 2],
            0x128 => match self.mode() {
                Mode::Multi => {
                    // SI is low only at the parent's end of the cable, SD
                    // high when every unit is ready.
                    let lines = match self.parent {
                        Some(parent) => {
                            u16::from(!parent) << 2 | u16::from(self.other_ready) << 3 | u16::from(!parent) << 4
                        }
                        None => 0xc,
                    };
                    self.control & 0x7f83 | lines
                }
                Mode::Normal { .. } => self.control | 4,
                Mode::Other => self.control,
            },
            0x12a => self.send,
            _ => self.rcnt,
        }
    }

    /// Returns whether `due` changed.
    pub(crate) fn write(&mut self, offset: u32, value: u16, now: u64) -> bool {
        match offset {
            0x120..=0x126 => self.data[(offset as usize - 0x120) / 2] = value,
            0x128 => return self.write_control(value, now),
            0x12a => self.send = value,
            _ => self.rcnt = value & 0xc1ff,
        }
        false
    }

    fn write_control(&mut self, value: u16, now: u64) -> bool {
        let busy = self.end != u64::MAX;
        self.control = value & 0x7fff & !BUSY;
        if busy && (self.asked || self.answered.is_some() || value & BUSY != 0) {
            // It goes on; the other unit takes part in it.
            self.control |= BUSY;
            return false;
        }
        if value & BUSY == 0 {
            self.end = u64::MAX;
            self.update_due();
            return false;
        }
        let cycles = match self.mode() {
            // The parent alone starts transfers.
            Mode::Multi if self.parent == Some(true) => {
                self.data = [NOTHING; 4];
                self.sent = self.send;
                self.asked = self.other_ready;
                if self.asked {
                    self.number = self.number.wrapping_add(1);
                    self.out = Some((START, self.send));
                }
                self.transfer_cycles()
            }
            Mode::Multi => return false,
            // With another unit's clock it never ends.
            Mode::Normal { bits } if value & 1 != 0 => u64::from(bits) * if value & 2 == 0 { 64 } else { 8 },
            Mode::Normal { .. } | Mode::Other => {
                self.control |= BUSY;
                return false;
            }
        };
        self.control |= BUSY;
        self.end = now + cycles;
        self.update_due();
        true
    }

    /// A multi-player transfer between two units: 18 bits each, and gaps.
    fn transfer_cycles(&self) -> u64 {
        [63_427, 16_241, 10_998, 5_755][usize::from(self.control & 3)]
    }

    /// From the end of a transfer until the child's next half counts as
    /// settled.
    fn settling(&self) -> u64 {
        self.shortest / 4 * 3
    }

    /// `due` is here. Returns whether to raise the interrupt.
    pub(crate) fn advance(&mut self) -> bool {
        let multi = self.mode() == Mode::Multi;
        if self.settles == self.due && self.settles != self.end && self.asking[0].is_none_or(|(at, ..)| at != self.settles) {
            self.settles = u64::MAX;
            if multi {
                self.settled = Some(self.send);
                if self.steady >= TRUST {
                    self.number = self.number.wrapping_add(1);
                    self.out = Some((REPLY, self.send));
                }
            }
            self.update_due();
            return false;
        }
        if let Some((at, number, theirs)) = self.asking[0].take_if(|(at, ..)| *at < self.end) {
            self.asking.swap(0, 1);
            self.number = number;
            self.settles = u64::MAX;
            let settled = self.settled.take();
            // What the parent has, if it was sent ahead.
            let ahead = settled.filter(|_| self.steady >= TRUST);
            let ours = ahead.unwrap_or(if multi { self.send } else { NOTHING });
            let gap = at.saturating_sub(self.ended);
            self.shortest = self.shortest.min(gap);
            match settled {
                Some(settled) if multi && settled == self.send => self.steady = self.steady.saturating_add(1),
                Some(_) => (self.steady, self.shortest) = (0, gap),
                None => {}
            }
            if ahead.is_none() {
                self.out = Some((REPLY, ours));
            }
            if multi {
                self.answered = Some([theirs, ours]);
                self.data = [NOTHING; 4];
                self.control |= BUSY;
                self.end = at + self.transfer_cycles();
            }
            self.update_due();
            return false;
        }
        if self.asked {
            let mut theirs = None;
            while theirs.is_none() && self.replies[0].is_some() {
                theirs = self.replies[0].take_if(|(number, _)| *number == self.number);
                self.replies[0] = self.replies[1].take();
            }
            self.waiting = theirs.is_none();
            let Some((_, theirs)) = theirs else { return false };
            self.asked = false;
            self.data = [self.sent, theirs, NOTHING, NOTHING];
        } else if let Some([theirs, ours]) = self.answered.take() {
            self.data = [theirs, ours, NOTHING, NOTHING];
            self.ended = self.end;
            self.settles = self.end + self.settling();
        } else if multi {
            self.data[0] = self.sent;
        } else {
            // Nobody shifts anything in.
            self.data[..2].fill(NOTHING);
            self.send = 0xff;
        }
        self.control &= !BUSY;
        self.end = u64::MAX;
        self.update_due();
        self.control & IRQ_ENABLE != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MULTI: u16 = 2 << 12 | IRQ_ENABLE | 3;

    /// Bring `from`'s messages of `now` on its clock.
    fn carry(from: &mut Serial, now: u64, to: &mut Serial, to_now: u64) {
        while let Some(message) = from.take_message(now) {
            to.receive(message, to_now);
        }
    }

    /// The child's clock is 1000 behind the parent's.
    fn pair() -> (Serial, Serial) {
        let (mut parent, mut child) = (Serial::new(), Serial::new());
        parent.connect(Some(true));
        child.connect(Some(false));
        carry(&mut parent, 100_000, &mut child, 99_000);
        assert_eq!(child.limit, 99_000);
        parent.write(0x128, MULTI, 100_000);
        carry(&mut parent, 100_000, &mut child, 99_000);
        assert_eq!(parent.read(0x128) & 0xc, 0, "the child is not ready");
        child.write(0x128, MULTI, 99_000);
        carry(&mut child, 99_000, &mut parent, 100_000);
        assert_eq!(parent.limit, 100_000 + LEAD);
        (parent, child)
    }

    #[test]
    fn a_transfer_swaps_halves() {
        let (mut parent, mut child) = pair();
        assert_eq!((parent.read(0x128) & 0x3c, child.read(0x128) & 0x3c), (8, 0x1c));
        parent.write(0x12a, 0x1234, 0);
        child.write(0x12a, 0x5678, 0);
        assert!(!child.write(0x128, MULTI | BUSY, 0), "a child starts nothing");
        assert!(parent.write(0x128, MULTI | BUSY, 110_000));
        parent.write(0x12a, 0, 0);
        assert_eq!((parent.due, parent.read(0x120)), (115_755, NOTHING));

        // No answer yet: the clock stands.
        assert!(!parent.advance());
        carry(&mut parent, 110_000, &mut child, 104_000);
        assert!(parent.needs_host() && parent.read(0x128) & BUSY != 0);
        // The child takes part at the same time, and sees it end then.
        assert_eq!((child.due, child.limit), (109_000, 109_000));
        assert!(!child.advance());
        assert_eq!((child.due, child.read(0x128) & BUSY), (114_755, BUSY));
        carry(&mut child, 109_000, &mut parent, 115_755);
        assert!(parent.advance() && child.advance());
        assert!(!parent.needs_host() && !child.needs_host());
        for unit in [&parent, &child] {
            assert_eq!([0x120, 0x122, 0x124, 0x126].map(|r| unit.read(r)), [0x1234, 0x5678, NOTHING, NOTHING]);
            assert_eq!((unit.read(0x128) & BUSY, unit.end), (0, u64::MAX));
        }
    }

    #[test]
    fn the_next_transfer_is_known_before_the_last_ends() {
        let (mut parent, mut child) = pair();
        parent.write(0x128, MULTI | BUSY, 110_000);
        carry(&mut parent, 110_000, &mut child, 104_000);
        assert!(!child.advance());
        carry(&mut child, 109_000, &mut parent, 115_755);
        assert!(parent.advance());
        parent.write(0x128, MULTI | BUSY, 116_000);
        carry(&mut parent, 116_000, &mut child, 109_001);
        assert_eq!(child.due, 114_755);
        assert!(child.advance(), "the first ends");
        assert_eq!(child.due, 115_000);
        assert!(!child.advance());
        carry(&mut child, 115_000, &mut parent, 121_755);
        assert!(parent.advance() && child.advance());
    }

    /// Transfer `value` from the child; returns whether it was there ahead,
    /// and what the parent got.
    fn transfer(parent: &mut Serial, child: &mut Serial, at: u64, value: u16, late: Option<u16>) -> (bool, u16) {
        child.write(0x12a, value, 0);
        if child.settles != u64::MAX {
            assert!(!child.advance());
        }
        carry(child, at - 10_000, parent, at);
        if let Some(late) = late {
            child.write(0x12a, late, 0);
        }
        parent.write(0x128, MULTI | BUSY, at);
        let ahead = parent.advance();
        carry(parent, at, child, at - 1_000);
        assert!(!child.advance());
        carry(child, at - 1_000, parent, at + 5_755);
        assert!(ahead || parent.advance());
        assert!(child.advance());
        assert_eq!(child.read(0x122), parent.read(0x122), "both see the same");
        (ahead, parent.read(0x122))
    }

    #[test]
    fn a_steady_child_sends_ahead() {
        let (mut parent, mut child) = pair();
        let mut at = 200_000;
        let mut next = |value, late| {
            at += 20_000;
            transfer(&mut parent, &mut child, at, value, late)
        };
        // The first has none before it.
        for value in 0..=u16::from(TRUST) {
            assert_eq!(next(value, None), (false, value));
        }
        for value in 100..400 {
            assert_eq!(next(value, None), (true, value));
        }
        // One late change, and it has to be asked again.
        assert_eq!(next(1, Some(2)), (true, 1));
        assert_eq!(next(3, Some(4)), (false, 4));
        assert_eq!(next(5, None), (false, 5));

        // It leaves after sending ahead.
        for value in 0..u16::from(TRUST) {
            next(value, None);
        }
        assert!(next(6, None).0);
        assert!(!child.advance());
        carry(&mut child, at, &mut parent, at);
        child.write(0x128, 0, 0);
        carry(&mut child, at, &mut parent, at);
        assert_eq!(parent.replies, [None; 2]);
    }

    #[test]
    fn the_parent_may_be_two_transfers_ahead() {
        let (mut parent, mut child) = pair();
        for value in 0..=u16::from(TRUST) {
            transfer(&mut parent, &mut child, 200_000 + u64::from(value) * 20_000, value, None);
        }
        let mut at = 200_000 + 20_000 * u64::from(TRUST);
        child.write(0x12a, 71, 0);
        assert!(!child.advance());
        carry(&mut child, at, &mut parent, at);
        // It ends one with the half it has, and starts the next.
        for _ in 0..2 {
            at += 20_000;
            parent.write(0x128, MULTI | BUSY, at);
            assert_eq!(parent.advance(), parent.replies[0].is_none() && !parent.waiting);
            carry(&mut parent, at, &mut child, at - 30_000);
        }
        assert!(parent.needs_host());
        assert!(!child.advance());
        assert!(child.advance());
        assert_eq!(child.read(0x122), 71);
        child.write(0x12a, 72, 0);
        assert!(!child.advance());
        carry(&mut child, at, &mut parent, at);
        assert!(!child.advance());
        assert!(parent.advance() && child.advance());
        assert_eq!((parent.read(0x122), child.read(0x122)), (72, 72));
    }

    #[test]
    fn the_child_may_end_a_transfer_first() {
        let (mut parent, mut child) = pair();
        for value in 0..=u16::from(TRUST) {
            transfer(&mut parent, &mut child, 200_000 + u64::from(value) * 20_000, value, None);
        }
        let at = 200_000 + 20_000 * (u64::from(TRUST) + 1);
        child.write(0x12a, 71, 0);
        assert!(!child.advance());
        carry(&mut child, at, &mut parent, at);
        parent.write(0x128, MULTI | BUSY, at);
        carry(&mut parent, at, &mut child, at - 1_000);
        // The child does not wait to hear that the transfer is over.
        assert!(child.limit > at + 5_755);
        assert!(!child.advance());
        assert!(child.advance());
        child.write(0x12a, 72, 0);
        assert!(!child.advance());
        carry(&mut child, at + 10_000, &mut parent, at + 100);
        assert!(parent.advance());
        assert_eq!(parent.read(0x122), 71);
        parent.write(0x128, MULTI | BUSY, at + 20_000);
        assert!(parent.advance());
        assert_eq!(parent.read(0x122), 72);
    }

    #[test]
    fn clocks_go_together() {
        let (mut parent, mut child) = pair();
        assert_eq!(parent.take_message(100_000 + TELL - 1), None);
        carry(&mut parent, 100_000 + TELL, &mut child, 99_000);
        assert_eq!(child.limit, 99_000 + TELL);
        carry(&mut child, 99_000 + TELL, &mut parent, 200_000);
        assert_eq!(parent.limit, 100_000 + TELL + LEAD);
        // The 32 bits of a message wrap.
        parent.connect(None);
        child.connect(None);
        parent.connect(Some(true));
        child.connect(Some(false));
        let wrap = 1 << 32;
        for now in [wrap - 10, wrap + TELL] {
            carry(&mut parent, now, &mut child, now + 5 * wrap - 7);
            assert_eq!(child.limit, now + 5 * wrap - 7);
        }
    }

    #[test]
    fn the_partner_leaves_during_a_transfer() {
        let (mut parent, _) = pair();
        parent.write(0x12a, 1, 0);
        parent.write(0x128, MULTI | BUSY, 110_000);
        assert!(!parent.advance());
        parent.connect(None);
        assert!(parent.advance());
        assert_eq!((parent.read(0x120), parent.read(0x122), parent.limit), (1, NOTHING, u64::MAX));
        assert!(!parent.needs_host());
        // As without a cable: a child's end, so no more transfers.
        assert!(!parent.write(0x128, MULTI | BUSY, 120_000));
    }

    #[test]
    fn a_partner_in_another_mode() {
        let (mut parent, mut child) = pair();
        parent.write(0x128, MULTI | BUSY, 110_000);
        child.write(0x128, 0, 0);
        carry(&mut parent, 110_000, &mut child, 104_000);
        assert!(!child.advance());
        assert_eq!(child.due, u64::MAX);
        carry(&mut child, 109_000, &mut parent, 115_755);
        assert!(parent.advance());
        assert_eq!((parent.read(0x122), parent.read(0x128) & 8), (NOTHING, 0));
    }

    #[test]
    fn a_normal_transfer_reaches_nobody() {
        let mut serial = Serial::new();
        assert!(serial.write(0x128, 1 << 12 | IRQ_ENABLE | BUSY | 1, 50));
        assert_eq!(serial.due, 50 + 32 * 64);
        assert!(serial.advance());
        assert_eq!((serial.read(0x120), serial.read(0x122), serial.read(0x128) & BUSY), (NOTHING, NOTHING, 0));
        assert!(!serial.needs_host() && serial.take_message(1 << 40).is_none());
    }
}
