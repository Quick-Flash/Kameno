/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Finds the other frame for a game link, and carries its messages over
//! datagrams that may be lost, repeated or late: in order, once each.
//!
//! A frame without a partner calls out to everyone. Two that hear each other
//! pair up; others stay out. A few payloads may be under way; without an
//! acknowledgement, they are sent again from the first one missing.
//!
//! No I/O here: the owner sends what [`Pairing::poll`] returns and hands
//! what arrives to [`Pairing::receive`]. Times are in microseconds.

#![no_std]

/// Most bytes of a payload.
pub const PAYLOAD: usize = 32;
/// Most payloads under way.
const WINDOW: u8 = 4;
const HEADER: usize = 17;
/// Longest datagram.
pub const DATAGRAM: usize = HEADER + PAYLOAD;

const MAGIC: [u8; 4] = *b"KLK1";
/// Between two calls for a partner.
const CALL_US: u64 = 300_000;
/// Without an acknowledgement, a payload is sent again after this.
const RESEND_US: u64 = 25_000;
/// An acknowledgement waits this long for a payload to go with.
const ACK_US: u64 = 300;
/// A frame with nothing to say shows that it is there.
const ALIVE_US: u64 = 200_000;
/// A partner not heard for this long is gone, unless
/// [`Pairing::set_patience`] says otherwise.
const GONE_US: u64 = 2_000_000;
/// The header's last byte: the sender leaves.
const LEAVING: u8 = 1;

/// Where to send a datagram.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum To<A> {
    Everyone,
    Partner(A),
}

struct Partner<A> {
    id: u32,
    address: A,
    /// It named us as its partner, too.
    mutual: bool,
    heard: u64,
    /// Number of the last payload delivered from it.
    received: u8,
    /// Since when it is owed an acknowledgement.
    ack_since: Option<u64>,
    /// Numbers of our last payload, of the last one acknowledged, and of the
    /// last one sent since we last started again.
    last: u8,
    acked: u8,
    sent: u8,
    /// Payloads after `acked`, by number.
    waiting: [([u8; PAYLOAD], usize); WINDOW as usize],
    /// When to start again was last put off.
    progress: u64,
    /// Since when a payload waits for its acknowledgement, if any does.
    acked_at: u64,
}

impl<A> Partner<A> {
    fn under_way(&self) -> u8 {
        self.last.wrapping_sub(self.acked)
    }
}

/// One frame's side of a link; `A` is an address of the transport's.
pub struct Pairing<A> {
    /// What is linked: only equal ones pair up.
    kind: u8,
    /// Names this side until it loses its partner. Never 0.
    id: u32,
    partner: Option<Partner<A>>,
    last_sent: Option<u64>,
    patience: u64,
}

impl<A: Copy + PartialEq> Pairing<A> {
    /// `id`: any number the other frame is unlikely to pick.
    pub fn new(kind: u8, id: u32) -> Self {
        Self { kind, id: id.max(1), partner: None, last_sent: None, patience: GONE_US }
    }

    /// How long a silent partner is kept.
    pub fn set_patience(&mut self, us: u64) {
        self.patience = us;
    }

    /// The partner's address, and for how long it is silent, or does not
    /// acknowledge: then it may be this side that is not heard.
    pub fn silence(&self, now: u64) -> Option<(A, u64)> {
        self.partner.as_ref().map(|p| {
            let since = if p.under_way() > 0 { p.acked_at.min(p.heard) } else { p.heard };
            (p.address, now.saturating_sub(since))
        })
    }

    /// The datagram that tells the partner not to wait for this side.
    pub fn farewell(&self, out: &mut [u8; DATAGRAM]) -> Option<(To<A>, usize)> {
        let partner = self.partner.as_ref()?;
        self.header(partner.id, 0, 0, 0, LEAVING, out);
        Some((To::Partner(partner.address), HEADER))
    }

    fn header(&self, to: u32, number: u8, ack: u8, len: u8, leaving: u8, out: &mut [u8; DATAGRAM]) {
        let [m0, m1, m2, m3] = MAGIC;
        let [f0, f1, f2, f3] = self.id.to_le_bytes();
        let [t0, t1, t2, t3] = to.to_le_bytes();
        out[..HEADER].copy_from_slice(&[m0, m1, m2, m3, self.kind, f0, f1, f2, f3, t0, t1, t2, t3, number, ack, len, leaving]);
    }

    /// Without the partner. A new name, so that the other side starts
    /// afresh, too.
    fn part(&mut self) {
        self.partner = None;
        self.id = self.id.wrapping_mul(0x9E37_79B1).wrapping_add(1).max(1);
    }

    /// Both sides chose each other.
    pub fn connected(&self) -> bool {
        self.partner.as_ref().is_some_and(|p| p.mutual)
    }

    /// One side of a connected pair leads, for games that need it.
    pub fn leads(&self) -> bool {
        self.partner.as_ref().is_some_and(|p| self.id > p.id)
    }

    /// Take a datagram; returns the payload if it is a new one.
    pub fn receive<'d>(&mut self, now: u64, from: A, datagram: &'d [u8]) -> Option<&'d [u8]> {
        let (header, rest) = datagram.split_first_chunk::<HEADER>()?;
        let [m0, m1, m2, m3, kind, f0, f1, f2, f3, t0, t1, t2, t3, number, ack, len, leaving] = *header;
        let sender = u32::from_le_bytes([f0, f1, f2, f3]);
        let to = u32::from_le_bytes([t0, t1, t2, t3]);
        // A broadcast may come back to its sender.
        if [m0, m1, m2, m3] != MAGIC || kind != self.kind || sender == self.id || sender == 0 {
            return None;
        }
        if leaving == LEAVING {
            if to == self.id && self.partner.as_ref().is_some_and(|p| p.id == sender) {
                self.part();
            }
            return None;
        }
        // It started again and does not know this side any more.
        if to == 0 && self.partner.as_ref().is_some_and(|p| p.mutual && p.address == from && p.id != sender) {
            self.part();
        }
        if self.partner.is_none() && (to == 0 || to == self.id) {
            self.partner = Some(Partner {
                id: sender,
                address: from,
                mutual: false,
                heard: now,
                received: 0,
                ack_since: None,
                last: 0,
                acked: 0,
                sent: 0,
                waiting: [([0; PAYLOAD], 0); WINDOW as usize],
                progress: now,
                acked_at: now,
            });
            // Answer at once.
            self.last_sent = None;
        }
        let partner = self.partner.as_mut().filter(|p| p.id == sender)?;
        if to != self.id {
            if to != 0 {
                // It took another partner.
                self.partner = None;
            }
            return None;
        }
        partner.heard = now;
        partner.address = from;
        partner.mutual = true;
        let newly = ack.wrapping_sub(partner.acked);
        if newly != 0 && newly <= partner.under_way() {
            if partner.sent.wrapping_sub(partner.acked) < newly {
                partner.sent = ack;
            }
            partner.acked = ack;
            partner.progress = now;
            partner.acked_at = now;
        }
        let payload = rest.get(..usize::from(len)).filter(|p| !p.is_empty())?;
        // Old ones too: their acknowledgement was lost.
        partner.ack_since.get_or_insert(now);
        if number != partner.received.wrapping_add(1) {
            return None;
        }
        partner.received = number;
        Some(payload)
    }

    /// The next datagram to send, written to `out`: where to, and its length.
    /// `fill` writes the next payload, if there is one, and returns its
    /// length. Call until it returns `None`.
    pub fn poll(&mut self, now: u64, fill: impl FnOnce(&mut [u8; PAYLOAD]) -> usize, out: &mut [u8; DATAGRAM]) -> Option<(To<A>, usize)> {
        if self.partner.as_ref().is_some_and(|p| now.saturating_sub(p.heard) > self.patience) {
            self.part();
        }
        let mut payload = None;
        if let Some(partner) = self.partner.as_mut().filter(|p| p.mutual) {
            if partner.under_way() == 0 {
                partner.progress = now;
                partner.acked_at = now;
            } else if now >= partner.progress + RESEND_US {
                partner.progress = now;
                partner.sent = partner.acked;
            }
            if partner.sent == partner.last && partner.under_way() < WINDOW {
                let next = partner.last.wrapping_add(1);
                let (bytes, len) = &mut partner.waiting[usize::from(next % WINDOW)];
                *len = fill(bytes).min(PAYLOAD);
                if *len > 0 {
                    partner.last = next;
                }
            }
            if partner.sent != partner.last {
                partner.sent = partner.sent.wrapping_add(1);
                payload = Some(partner.waiting[usize::from(partner.sent % WINDOW)]);
            }
        }
        if payload.is_none() && self.due_at().is_some_and(|due| now < due) {
            return None;
        }
        self.last_sent = Some(now);
        let (mut to, mut target) = (0, To::Everyone);
        let (mut number, mut ack, mut len) = (0, 0, 0);
        if let Some(partner) = &mut self.partner {
            (to, target) = (partner.id, To::Partner(partner.address));
            (number, ack) = (partner.sent, partner.received);
            partner.ack_since = None;
            if let Some((bytes, used)) = payload {
                len = used;
                out[HEADER..].copy_from_slice(&bytes);
            }
        }
        self.header(to, number, ack, len as u8, 0, out);
        Some((target, HEADER + len))
    }

    /// When [`poll`](Self::poll) has something to send even without a new
    /// payload; `None`: now.
    pub fn due_at(&self) -> Option<u64> {
        let last = self.last_sent?;
        Some(match &self.partner {
            None => last + CALL_US,
            Some(p) => {
                let again = match p {
                    _ if !p.mutual => last + RESEND_US,
                    _ if p.under_way() > 0 => p.progress + RESEND_US,
                    _ => last + ALIVE_US,
                };
                again.min(p.ack_since.map_or(u64::MAX, |t| t + ACK_US))
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    extern crate std;
    use std::vec::Vec;

    /// Datagrams on their way: due time, sender, receiver, bytes.
    type Air = Vec<(u64, usize, usize, Vec<u8>)>;

    /// Runs `sides` until `end`, each sending the bytes 0, 1, 2, ... one per
    /// payload; every datagram takes `delay`, one in `lose` is lost, and one
    /// in five arrives twice. Returns what each received.
    fn run(sides: &mut [Pairing<usize>], start: u64, end: u64, lose: u32) -> Vec<Vec<u8>> {
        let mut air: Air = Vec::new();
        let mut random = 12345u32;
        let mut next = std::vec![0u8; sides.len()];
        let mut got = std::vec![Vec::new(); sides.len()];
        for now in (start..end).step_by(500) {
            let (due, later): (Air, Air) = air.into_iter().partition(|d| d.0 <= now);
            air = later;
            for (_, from, to, bytes) in due {
                if let Some(payload) = sides[to].receive(now, from, &bytes) {
                    got[to].extend_from_slice(payload);
                }
            }
            for from in 0..sides.len() {
                let mut out = [0; DATAGRAM];
                while let Some((to, len)) = sides[from].poll(
                    now,
                    |p| {
                        p[0] = next[from];
                        next[from] = next[from].wrapping_add(1);
                        1
                    },
                    &mut out,
                ) {
                    for receiver in 0..sides.len() {
                        if to != To::Everyone && to != To::Partner(receiver) {
                            continue;
                        }
                        random = random.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                        if lose != 0 && (random >> 16).is_multiple_of(lose) {
                            continue;
                        }
                        let delay = 2_000 + u64::from(random >> 8) % 6_000;
                        air.push((now + delay, from, receiver, out[..len].to_vec()));
                        if (random >> 20).is_multiple_of(5) {
                            air.push((now + delay + 9_000, from, receiver, out[..len].to_vec()));
                        }
                    }
                }
            }
        }
        got
    }

    fn in_order(got: &[u8]) {
        assert!(got.iter().enumerate().all(|(i, &b)| b == i as u8), "{got:?}");
    }

    #[test]
    fn delivers_once_and_in_order_over_a_bad_network() {
        for lose in [0, 10, 3] {
            let mut sides = [Pairing::new(1, 7), Pairing::new(1, 8)];
            let got = run(&mut sides, 0, 10_000_000, lose);
            assert!(sides.iter().all(Pairing::connected));
            assert_ne!(sides[0].leads(), sides[1].leads());
            for got in &got {
                in_order(got);
                assert!(got.len() > 200, "1 in {lose} lost: {}", got.len());
            }
        }
    }

    #[test]
    fn other_games_and_a_third_frame_stay_out() {
        let mut sides = [Pairing::new(1, 7), Pairing::new(2, 8)];
        run(&mut sides, 0, 2_000_000, 0);
        assert!(!sides.iter().any(Pairing::connected));

        let mut sides = [Pairing::new(1, 7), Pairing::new(1, 8), Pairing::new(1, 9)];
        run(&mut sides, 0, 4_000_000, 0);
        assert_eq!(sides.iter().filter(|s| s.connected()).count(), 2);
    }

    #[test]
    fn a_partner_that_left_is_dropped_and_found_again() {
        let mut sides = [Pairing::new(1, 7), Pairing::new(1, 8)];
        run(&mut sides, 0, 1_000_000, 0);
        let mut alone = [Pairing::new(1, 7)];
        core::mem::swap(&mut alone[0], &mut sides[0]);
        run(&mut alone, 1_000_000, 4_000_000, 0);
        assert!(!alone[0].connected());
        // The other side restarted meanwhile, under a new name.
        let [first] = alone;
        let mut sides = [first, Pairing::new(1, 99)];
        let got = run(&mut sides, 4_000_000, 6_000_000, 0);
        assert!(sides.iter().all(Pairing::connected));
        got.iter().for_each(|got| in_order(got));
    }

    #[test]
    fn a_patient_side_waits_out_a_silence() {
        let mut sides = [Pairing::new(1, 7), Pairing::new(1, 8)];
        sides.iter_mut().for_each(|side| side.set_patience(45_000_000));
        run(&mut sides, 0, 1_000_000, 0);
        for side in &mut sides {
            run(core::slice::from_mut(side), 1_000_000, 30_000_000, 0);
            assert!(side.connected());
            assert!(side.silence(30_000_000).is_some_and(|(_, us)| us > 28_000_000));
        }
        run(&mut sides, 30_000_000, 31_000_000, 0);
        assert!(sides[0].silence(31_000_000).is_some_and(|(_, us)| us < 500_000));
        // Heard, but not acknowledging: this side may be the silent one.
        let mut out = [0; DATAGRAM];
        while sides[0].poll(31_000_000, |_| 1, &mut out).is_some() {}
        let to = sides[0].id;
        let (from, acked) = sides[0].partner.as_ref().map(|p| (p.id, p.acked)).unwrap();
        let stale = Pairing::<usize> { id: from, ..Pairing::new(1, 1) };
        stale.header(to, 0, acked, 0, 0, &mut out);
        sides[0].receive(33_000_000, 1, &out[..HEADER]);
        assert!(sides[0].silence(33_000_000).is_some_and(|(_, us)| us > 1_900_000));
        // One that leaves is not waited for.
        let (_, len) = sides[0].farewell(&mut out).unwrap();
        assert_eq!(sides[1].receive(31_000_000, 0, &out[..len]), None);
        assert!(!sides[1].connected());
    }

    #[test]
    fn a_partner_that_restarted_is_not_waited_for() {
        let mut sides = [Pairing::new(1, 7), Pairing::new(1, 8)];
        sides.iter_mut().for_each(|side| side.set_patience(45_000_000));
        run(&mut sides, 0, 1_000_000, 0);
        sides[1] = Pairing::new(1, 99);
        // The restarted side is found under its new name.
        let [first, _] = &mut sides;
        let mut out = [0; DATAGRAM];
        let (_, len) = Pairing::<usize>::new(1, 99).poll(1_000_000, |_| 0, &mut out).unwrap();
        first.receive(1_000_000, 0, &out[..len]);
        assert!(first.connected(), "another address: somebody else");
        first.receive(1_000_000, 1, &out[..len]);
        assert!(!first.connected());
        run(&mut sides, 1_000_000, 2_000_000, 0);
        assert!(sides.iter().all(Pairing::connected));
    }

    #[test]
    fn rubbish_is_ignored() {
        let mut side = Pairing::new(1, 7);
        for len in 0..DATAGRAM {
            assert_eq!(side.receive(0, 0, &[0xff; DATAGRAM][..len]), None);
        }
        assert!(side.partner.is_none());
    }
}
