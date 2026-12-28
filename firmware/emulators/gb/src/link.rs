/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Game Boy link cable over a message transport.
//!
//! A master (internal clock) transfer sends `[MASTER, byte]` and stays open
//! until the partner answers `[REPLY, its SB]`. The partner holds the
//! master's byte until its machine takes it, so both sides always see the
//! same exchange: one byte each way.
//!
//! - A waiting slave transfer takes it and answers with the SB it shifts out.
//!   Answering earlier would let a fast master send its next byte before the
//!   slave took the last; a partner emulating in bursts would lose bytes.
//! - A master start on the partner's side while the byte is held is the one
//!   exchange both games meant: the partner had just armed as slave (as
//!   Pokémon does every frame while connecting, then switches to master).
//!   Its transfer ends with the held byte, and the master gets the SB the
//!   partner armed with. Answering each side separately would let one side
//!   connect while the other never does.
//! - Pokémon starts its transfer afresh every few lines while connecting,
//!   without waiting for the end. Only one master byte is under way at a
//!   time; its answer ends the transfer that is open by then.
//! - If both sides' master bytes are under way at once, they are one exchange
//!   too: the leader's counts. The other side takes it and answers, and the
//!   leader drops the byte it gets.
//! - Games allow a number of frames for an exchange, however slow the link:
//!   Pokémon hangs if the two sides drift apart. So the host runs a machine
//!   only while it is [`ready`](Link::ready): not while its master byte is
//!   under way, nor more than `AHEAD` frames ahead of the partner.
//! - Bytes must not reach a machine closer together than they left the other
//!   one: Pokémon Crystal takes one a frame and loses the second of two,
//!   which strands one player at the counter. So a master byte tells how long
//!   its machine ran since the last exchange, and the partner's machine runs
//!   as long before it takes the byte.
//! - A byte no transfer takes within `IDLE_LOOKS` is answered from a mirror
//!   of SB and dropped, as a real slave raises no interrupt then; games
//!   (Tetris's title) rely on that answer.
//!
//! The machine side ([`Endpoint`], in the cartridge host) and the transport
//! share only the atomics here, so they may run on different cores. From
//! Supren.

use core::sync::atomic::Ordering::SeqCst;
use core::sync::atomic::{AtomicBool, AtomicU8, AtomicU16, AtomicU32};

use crate::core::GbSerialRxRet;

/// Message tags: the low two bits of the first byte of each two-byte message.
/// The other bits of a `MASTER` are the time since the last exchange, in runs.
pub const MASTER: u8 = 1;
pub const REPLY: u8 = 2;
/// Not a byte: how many frames the partner has run (modulo 256).
pub const FRAME: u8 = 3;

/// A master gives up on its partner after this many frames (one second).
const TIMEOUT_FRAMES: u32 = 60;
/// A partner master's byte no transfer takes while the host looks at the link
/// this many times, about a frame, is answered from the SB mirror and dropped.
/// Pokémon can keep interrupts off for some ms between two transfers, with
/// the last byte still in SB: a sooner answer looks like one of its own.
const IDLE_LOOKS: u32 = 17;
/// Runs of a machine since its last exchange count up to this many, about
/// two frames.
const MAX_GAP: u32 = 34;
/// How many frames a machine may be ahead of its partner.
const AHEAD: i8 = 2;
/// Slot value meaning empty; a full slot holds `FULL | byte`.
const EMPTY: u16 = 0;
const FULL: u16 = 0x100;
/// A master byte's slot holds its gap above that.
const GAP_SHIFT: u32 = 9;

/// One link port's shared state: the machine side ([`Endpoint`]) and the
/// transport meet here.
pub struct Link {
    /// The transport has a partner.
    connected: AtomicBool,
    /// SB, and whether a slave transfer is waiting (SC bit 7 set, external
    /// clock), as the machine last left them.
    sb: AtomicU8,
    slave_waiting: AtomicBool,
    /// Which side's master byte counts if both are under way.
    leads: AtomicBool,
    /// This side's master byte is under way: the partner has not answered.
    asked: AtomicBool,
    /// The SB this side's next answer gives if it starts a master transfer
    /// itself: `FULL |` the SB of the last slave arming, or empty if it did
    /// not arm since the last exchange.
    armed_sb: AtomicU16,
    /// Runs of the machine since the last exchange.
    runs: AtomicU32,
    /// Looks since the held partner byte was due.
    held_looks: AtomicU32,
    /// Messages to send: this side's master byte and its reply to the partner.
    out_master: AtomicU16,
    out_reply: AtomicU16,
    /// The partner's reply to this side's master byte.
    in_reply: AtomicU16,
    /// The partner master's byte, until this side's slave transfer takes it.
    in_master: AtomicU16,
    /// Frames the machine has run (`frame`), for the master timeout.
    frames: AtomicU32,
    /// Frames each side has run since they met, and ours to send.
    ours: AtomicU8,
    theirs: AtomicU8,
    out_frame: AtomicU16,
    /// Messages received, partner master bytes dropped (no slave transfer
    /// waiting), and partner bytes a slave transfer took: diagnostics.
    received: AtomicU32,
    dropped: AtomicU32,
    taken: AtomicU32,
    /// Called when a message is ready to send.
    wake: fn(),
}

impl Link {
    /// `wake` makes the transport call `take_outgoing` soon.
    pub const fn new(wake: fn()) -> Self {
        Self {
            connected: AtomicBool::new(false),
            sb: AtomicU8::new(0xff),
            slave_waiting: AtomicBool::new(false),
            leads: AtomicBool::new(false),
            asked: AtomicBool::new(false),
            armed_sb: AtomicU16::new(EMPTY),
            runs: AtomicU32::new(0),
            held_looks: AtomicU32::new(0),
            out_master: AtomicU16::new(EMPTY),
            out_reply: AtomicU16::new(EMPTY),
            in_reply: AtomicU16::new(EMPTY),
            in_master: AtomicU16::new(EMPTY),
            frames: AtomicU32::new(0),
            ours: AtomicU8::new(0),
            theirs: AtomicU8::new(0),
            out_frame: AtomicU16::new(EMPTY),
            received: AtomicU32::new(0),
            dropped: AtomicU32::new(0),
            taken: AtomicU32::new(0),
            wake,
        }
    }

    /// Whether the link carries bytes: the transport has a partner.
    pub fn connected(&self) -> bool {
        self.connected.load(SeqCst)
    }

    /// The transport gained a partner (`leads`: true on one of the two
    /// sides) or lost it: `None`. That drops every message in flight; a
    /// waiting master then times out to "no partner".
    pub fn set_connected(&self, leads: Option<bool>) {
        self.connected.store(leads.is_some(), SeqCst);
        self.leads.store(leads == Some(true), SeqCst);
        self.asked.store(false, SeqCst);
        self.ours.store(0, SeqCst);
        self.theirs.store(0, SeqCst);
        for slot in [
            &self.out_frame,
            &self.out_master,
            &self.out_reply,
            &self.in_reply,
            &self.in_master,
            &self.armed_sb,
        ] {
            slot.store(EMPTY, SeqCst);
        }
    }

    /// The next message to send, replies first.
    pub fn take_outgoing(&self) -> Option<[u8; 2]> {
        for (slot, tag) in [(&self.out_reply, REPLY), (&self.out_master, MASTER), (&self.out_frame, FRAME)] {
            let value = slot.swap(EMPTY, SeqCst);
            if value & FULL != 0 {
                return Some([tag | ((value >> GAP_SHIFT) << 2) as u8, value as u8]);
            }
        }
        None
    }

    /// A message from the partner. A master byte is held for this side's
    /// machine (see the module notes).
    pub fn receive(&self, message: [u8; 2]) {
        let [tag, byte] = message;
        self.received.fetch_add(1, SeqCst);
        match tag & 3 {
            MASTER => {
                if self.asked.load(SeqCst) {
                    if !self.leads.load(SeqCst) {
                        self.exchange(FULL | u16::from(byte), self.sb.load(SeqCst));
                    }
                    return;
                }
                self.held_looks.store(0, SeqCst);
                let gap = u16::from(tag >> 2) << GAP_SHIFT;
                let before = self.in_master.swap(gap | FULL | u16::from(byte), SeqCst);
                if before & FULL != 0 {
                    self.dropped.fetch_add(1, SeqCst);
                }
            }
            REPLY => {
                self.in_reply.store(FULL | u16::from(byte), SeqCst);
                self.runs.store(0, SeqCst);
                self.asked.store(false, SeqCst);
            }
            FRAME => self.theirs.store(byte, SeqCst),
            _ => {}
        }
    }

    /// Both sides are masters: this one takes the partner's byte, and the
    /// partner gets the SB this side last armed with (or `byte`, if it did
    /// not arm).
    fn exchange(&self, held: u16, byte: u8) {
        let armed = self.armed_sb.swap(EMPTY, SeqCst);
        let answer = if armed & FULL != 0 { armed } else { FULL | u16::from(byte) };
        self.out_master.store(EMPTY, SeqCst);
        self.out_reply.store(answer, SeqCst);
        self.in_reply.store(held, SeqCst);
        self.runs.store(0, SeqCst);
        self.asked.store(false, SeqCst);
        self.taken.fetch_add(1, SeqCst);
        (self.wake)();
    }

    /// Messages received, master bytes dropped and taken so far.
    pub fn counts(&self) -> [u32; 3] {
        [&self.received, &self.dropped, &self.taken].map(|c| c.load(SeqCst))
    }

    /// A frame of the machine ended.
    pub fn frame(&self) {
        self.frames.fetch_add(1, SeqCst);
        if self.connected() {
            let ours = self.ours.fetch_add(1, SeqCst).wrapping_add(1);
            self.out_frame.store(FULL | u16::from(ours), SeqCst);
            (self.wake)();
        }
    }

    /// Whether the machine may run on. The host looks before each slice, of
    /// about 1 ms.
    pub fn ready(&self) -> bool {
        if !self.connected() {
            return true;
        }
        let held = self.in_master.load(SeqCst);
        if held & FULL != 0 {
            // The partner waits for this byte's answer.
            self.runs.fetch_add(1, SeqCst);
            if self.due(held) && self.held_looks.fetch_add(1, SeqCst) >= IDLE_LOOKS && self.in_master.swap(EMPTY, SeqCst) & FULL != 0 {
                let sb = self.sb.load(SeqCst);
                self.out_reply.store(FULL | u16::from(sb), SeqCst);
                self.dropped.fetch_add(1, SeqCst);
                (self.wake)();
            }
            return true;
        }
        let ahead = self.ours.load(SeqCst).wrapping_sub(self.theirs.load(SeqCst)) as i8;
        let ready = !self.asked.load(SeqCst) && ahead < AHEAD;
        self.runs.fetch_add(ready.into(), SeqCst);
        ready
    }

    /// Whether the machine has run as long since the last exchange as the
    /// partner's had when it sent the byte in `held`.
    fn due(&self, held: u16) -> bool {
        self.runs.load(SeqCst) >= u32::from(held >> GAP_SHIFT)
    }
}

/// The machine's end of a link port, kept by the cartridge host.
#[derive(Clone, Copy)]
pub struct Endpoint {
    link: &'static Link,
    /// Frame this side's master transfer started; `None` when none is open.
    master_since: Option<u32>,
}

impl Endpoint {
    pub const fn on(link: &'static Link) -> Self {
        Self {
            link,
            master_since: None,
        }
    }

    /// A master transfer of `byte` starts.
    pub fn tx(&mut self, byte: u8) {
        let link = self.link;
        if !link.connected() {
            return;
        }
        self.master_since = Some(link.frames.load(SeqCst));
        let held = link.in_master.swap(EMPTY, SeqCst);
        if held & FULL != 0 {
            link.exchange(held, byte);
        } else if !link.asked.swap(true, SeqCst) {
            link.in_reply.store(EMPTY, SeqCst);
            let gap = link.runs.load(SeqCst).min(MAX_GAP) as u16;
            link.out_master.store(gap << GAP_SHIFT | FULL | u16::from(byte), SeqCst);
            (link.wake)();
        }
    }

    /// The byte that ends a transfer, if it has arrived.
    pub fn rx(&mut self, byte: &mut u8) -> GbSerialRxRet {
        let link = self.link;
        if !link.connected() {
            self.master_since = None;
            return GbSerialRxRet::NoConnection;
        }
        let (slot, master) = match self.master_since {
            Some(since) => {
                if link.frames.load(SeqCst).wrapping_sub(since) > TIMEOUT_FRAMES {
                    self.master_since = None;
                    return GbSerialRxRet::NoConnection;
                }
                (&link.in_reply, true)
            }
            None => (&link.in_master, false),
        };
        let value = slot.load(SeqCst);
        if value & FULL == 0 || !(master || link.due(value)) {
            return if master {
                GbSerialRxRet::Pending
            } else {
                GbSerialRxRet::NoConnection
            };
        }
        slot.store(EMPTY, SeqCst);
        if !master {
            // The partner's master transfer ends with this side's SB.
            link.taken.fetch_add(1, SeqCst);
            link.runs.store(0, SeqCst);
            link.out_reply
                .store(FULL | u16::from(link.sb.load(SeqCst)), SeqCst);
            (link.wake)();
        }
        link.armed_sb.store(EMPTY, SeqCst);
        self.master_since = None;
        *byte = value as u8;
        GbSerialRxRet::Success
    }

    /// SB or SC changed.
    pub fn regs(&mut self, sb: u8, sc: u8) {
        let armed = sc & 0x81 == 0x80;
        self.link.sb.store(sb, SeqCst);
        // The SB a slave transfer shifts out is the one it armed with; a
        // later SB write while armed (Pokémon's switch to master) is not.
        if armed && !self.link.slave_waiting.swap(true, SeqCst) {
            self.link.armed_sb.store(FULL | u16::from(sb), SeqCst);
        }
        if !armed {
            self.link.slave_waiting.store(false, SeqCst);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    extern crate std;
    use std::boxed::Box;

    fn linked() -> (&'static Link, Endpoint) {
        let link = Box::leak(Box::new(Link::new(|| ())));
        link.set_connected(Some(false));
        (link, Endpoint::on(link))
    }

    #[test]
    fn master_waits_for_the_partners_reply() {
        let (link, mut ep) = linked();
        let mut rx = 0;
        ep.tx(0x42);
        assert_eq!(link.take_outgoing(), Some([MASTER, 0x42]));
        assert_eq!(ep.rx(&mut rx), GbSerialRxRet::Pending);
        link.receive([REPLY, 0x99]);
        assert_eq!(ep.rx(&mut rx), GbSerialRxRet::Success);
        assert_eq!(rx, 0x99);
        // No master open now: a stray reply is not a slave byte.
        link.receive([REPLY, 0x11]);
        assert_eq!(ep.rx(&mut rx), GbSerialRxRet::NoConnection);
    }

    #[test]
    fn master_times_out_without_a_partner_reply() {
        let (link, mut ep) = linked();
        let mut rx = 0;
        ep.tx(1);
        for _ in 0..=TIMEOUT_FRAMES {
            link.frame();
        }
        assert_eq!(ep.rx(&mut rx), GbSerialRxRet::NoConnection);
    }

    #[test]
    fn slave_answers_when_its_transfer_takes_the_byte() {
        let (link, mut ep) = linked();
        let mut rx = 0;
        // Not waiting: held, then answered from SB and dropped.
        ep.regs(0x44, 0x00);
        link.receive([MASTER, 0x76]);
        assert_eq!(link.take_outgoing(), None, "held");
        for _ in 0..=IDLE_LOOKS {
            assert!(link.ready());
        }
        assert_eq!(link.take_outgoing(), Some([REPLY, 0x44]));
        // Waiting: answered when the transfer takes it.
        ep.regs(0x55, 0x80);
        assert_eq!(ep.rx(&mut rx), GbSerialRxRet::NoConnection, "dropped");
        link.receive([MASTER, 0x77]);
        assert_eq!(link.take_outgoing(), None, "no answer before the slave takes it");
        assert_eq!(ep.rx(&mut rx), GbSerialRxRet::Success);
        assert_eq!(rx, 0x77);
        assert_eq!(link.take_outgoing(), Some([REPLY, 0x55]));
        assert_eq!(ep.rx(&mut rx), GbSerialRxRet::NoConnection, "nothing more");
    }

    #[test]
    fn a_master_start_over_a_held_byte_is_one_exchange() {
        let (link, mut ep) = linked();
        let mut rx = 0;
        // Pokémon connecting: arm as slave with 2, then switch to master
        // with 1, while the partner's master byte 1 is held.
        link.receive([MASTER, 0x01]);
        ep.regs(0x02, 0x80);
        ep.regs(0x01, 0x80);
        ep.regs(0x01, 0x81);
        ep.tx(0x01);
        assert_eq!(
            link.take_outgoing(),
            Some([REPLY, 0x02]),
            "partner gets the armed SB"
        );
        assert_eq!(link.take_outgoing(), None, "no master byte of our own");
        assert_eq!(ep.rx(&mut rx), GbSerialRxRet::Success);
        assert_eq!(rx, 0x01, "this side gets the partner's byte");
    }

    #[test]
    fn the_machines_keep_together() {
        let (link, mut ep) = linked();
        for _ in 0..AHEAD {
            assert!(link.ready());
            link.frame();
        }
        assert!(!link.ready(), "too far ahead");
        assert_eq!(link.take_outgoing(), Some([FRAME, AHEAD as u8]));
        // Even so, the partner's byte needs an answer.
        ep.regs(0x55, 0x80);
        link.receive([MASTER, 0x77]);
        assert!(link.ready());
        assert_eq!(ep.rx(&mut 0), GbSerialRxRet::Success);
        assert!(!link.ready());
        link.receive([FRAME, 1]);
        assert!(link.ready());
        ep.tx(0x42);
        assert!(!link.ready(), "waits for the answer");
        link.receive([REPLY, 0x99]);
        assert!(link.ready());
    }

    #[test]
    fn bytes_arrive_as_far_apart_as_they_left() {
        let (from, mut a) = linked();
        let (to, mut b) = linked();
        for _ in 0..5 {
            assert!(from.ready());
        }
        a.tx(0x42);
        to.receive(from.take_outgoing().unwrap());
        b.regs(0x55, 0x80);
        for _ in 0..5 {
            assert_eq!(b.rx(&mut 0), GbSerialRxRet::NoConnection, "too soon");
            assert!(to.ready());
        }
        let mut rx = 0;
        assert_eq!(b.rx(&mut rx), GbSerialRxRet::Success);
        assert_eq!(rx, 0x42);
        assert_eq!(to.take_outgoing(), Some([REPLY, 0x55]));
    }

    #[test]
    fn crossed_master_bytes_are_one_exchange() {
        let sides = [linked(), linked()];
        let [(leader, mut a), (other, mut b)] = sides;
        leader.set_connected(Some(true));
        for (link, ep) in [(leader, &mut a), (other, &mut b)] {
            ep.regs(0x02, 0x80);
            ep.regs(0x01, 0x81);
            ep.tx(0x01);
            // Started afresh: still one byte under way.
            let sent = link.take_outgoing();
            assert_eq!(sent, Some([MASTER, 0x01]));
            ep.tx(0x01);
            assert_eq!(link.take_outgoing(), None);
        }
        other.receive([MASTER, 0x01]);
        leader.receive([MASTER, 0x01]);
        assert_eq!(leader.take_outgoing(), None);
        let reply = other.take_outgoing();
        assert_eq!(reply, Some([REPLY, 0x02]));
        leader.receive(reply.unwrap());
        let (mut to_a, mut to_b) = (0, 0);
        assert_eq!(a.rx(&mut to_a), GbSerialRxRet::Success);
        assert_eq!(b.rx(&mut to_b), GbSerialRxRet::Success);
        assert_eq!([to_a, to_b], [0x02, 0x01], "one of each");
    }

    #[test]
    fn without_a_partner_nothing_is_sent() {
        let (link, mut ep) = linked();
        link.set_connected(None);
        ep.tx(3);
        assert_eq!(link.take_outgoing(), None);
        assert_eq!(ep.rx(&mut 0), GbSerialRxRet::NoConnection);
    }
}
