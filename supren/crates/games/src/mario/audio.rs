/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Source-packed audio writes. Music and effects share mutable PICO-8 RAM.

use supren_no_panic::no_panic;

use super::data;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Track { id: u8, hurried: bool },
    Sound { id: u8, slot: u8 },
    StopMusic,
}

impl Command {
    #[no_panic]
    pub(super) fn pack(self) -> u8 {
        match self {
            Self::Sound { id, slot } => {
                debug_assert!((1..=18).contains(&id) && slot < 4);
                (id.wrapping_sub(1) << 2) | slot
            }
            Self::Track { id, hurried } => {
                debug_assert!((1..=11).contains(&id));
                0x80 | (u8::from(hurried) << 4) | id
            }
            Self::StopMusic => 0xff,
        }
    }

    #[no_panic]
    pub(super) fn unpack(code: u8) -> Self {
        if code == 0xff {
            Self::StopMusic
        } else if code & 0x80 != 0 {
            debug_assert!(code & 0x60 == 0 && (1..=11).contains(&(code & 15)));
            Self::Track {
                id: code & 15,
                hurried: code & 16 != 0,
            }
        } else {
            debug_assert!(code < 18 * 4);
            Self::Sound {
                id: (code >> 2) + 1,
                slot: code & 3,
            }
        }
    }
}

// Source writes patterns through byte 75, music sounds 0..31 (including
// hurry-speed pokes), and effect sounds 60..63. Everything else stays in ROM.
const PATTERN_BYTES: usize = 76;
const MUSIC_BYTES: usize = 32 * 68;
const EFFECT_BYTES: usize = 4 * 68;
const _: () = {
    let mut track = 0;
    while track < 11 {
        let first = track * 2;
        assert!(data::AUDIO_OFFSETS[first + 1] - data::AUDIO_OFFSETS[first] <= MUSIC_BYTES);
        assert!(data::AUDIO_OFFSETS[first + 2] - data::AUDIO_OFFSETS[first + 1] <= PATTERN_BYTES);
        track += 1;
    }
};

pub struct AudioMemory {
    patterns: [u8; PATTERN_BYTES],
    music: [u8; MUSIC_BYTES],
    effects: [u8; EFFECT_BYTES],
}

impl Default for AudioMemory {
    #[no_panic]
    fn default() -> Self {
        Self::new()
    }
}

impl AudioMemory {
    /// Destination must be aligned, writable, and exclusively owned.
    #[no_panic]
    pub(super) unsafe fn init_in_place(destination: *mut Self) {
        // All fields are byte arrays. Copy their complete original ROM ranges
        // before any reference to AudioMemory is formed.
        unsafe {
            core::ptr::copy_nonoverlapping(
                data::AUDIO_INITIAL.as_ptr(),
                core::ptr::addr_of_mut!((*destination).patterns).cast::<u8>(),
                PATTERN_BYTES,
            );
            core::ptr::copy_nonoverlapping(
                data::AUDIO_INITIAL.as_ptr().add(0x100),
                core::ptr::addr_of_mut!((*destination).music).cast::<u8>(),
                MUSIC_BYTES,
            );
            core::ptr::copy_nonoverlapping(
                data::AUDIO_INITIAL.as_ptr().add(0x100 + 60 * 68),
                core::ptr::addr_of_mut!((*destination).effects).cast::<u8>(),
                EFFECT_BYTES,
            );
        }
    }

    #[no_panic]
    pub fn new() -> Self {
        let mut memory = Self {
            patterns: [0; PATTERN_BYTES],
            music: [0; MUSIC_BYTES],
            effects: [0; EFFECT_BYTES],
        };
        memory.reset();
        memory
    }

    #[no_panic]
    pub(super) fn reset(&mut self) {
        copy_prefix(&mut self.patterns, initial(..PATTERN_BYTES));
        copy_prefix(&mut self.music, initial(0x100..0x100 + MUSIC_BYTES));
        copy_prefix(&mut self.effects, initial(0x100 + 60 * 68..));
    }

    #[no_panic]
    pub fn apply(&mut self, command: Command) {
        match command {
            Command::Track { id, hurried } => {
                let first = usize::from(id.wrapping_sub(1)) * 2;
                copy_prefix(&mut self.music, payload(first));
                copy_prefix(&mut self.patterns, payload(first + 1));
                if hurried && id < 6 {
                    // Source pokes all 32 speed bytes, including untouched tail.
                    for sound in self.music.as_chunks_mut::<68>().0 {
                        let speed = &mut sound[65];
                        *speed = ((u32::from(*speed) * 43713) >> 16) as u8;
                    }
                }
            }
            Command::Sound { id, slot } => {
                if let Some(effect) = self
                    .effects
                    .as_chunks_mut::<68>()
                    .0
                    .get_mut(usize::from(slot))
                {
                    copy_prefix(effect, payload(22 + usize::from(id.wrapping_sub(1))));
                }
            }
            Command::StopMusic => {}
        }
    }

    /// Pattern `index`'s four channel bytes (all zero past the ROM).
    #[no_panic]
    pub fn pattern(&self, index: u8) -> &[u8; 4] {
        let index = usize::from(index);
        self.patterns
            .as_chunks::<4>()
            .0
            .get(index)
            .or_else(|| initial(..).as_chunks::<4>().0.get(index))
            .unwrap_or(&[0; 4])
    }

    /// Sound `index`'s 68-byte record (all zero past the ROM).
    #[no_panic]
    pub fn sound(&self, index: u8) -> &[u8; RECORD] {
        let slot = usize::from(index);
        let ram = match index {
            0..=31 => self.music.as_chunks::<RECORD>().0.get(slot),
            60..=63 => self.effects.as_chunks::<RECORD>().0.get(slot - 60),
            _ => None,
        };
        ram.or_else(|| initial(0x100 + slot * RECORD..).first_chunk::<RECORD>())
            .unwrap_or(&[0; RECORD])
    }
}

/// Bytes in one sound record.
pub(super) const RECORD: usize = 68;

/// Part of the ROM image; empty when `range` is outside it.
#[no_panic]
fn initial<R: core::slice::SliceIndex<[u8], Output = [u8]>>(range: R) -> &'static [u8] {
    data::AUDIO_INITIAL.get(range).unwrap_or_default()
}

/// Copies as many leading bytes as both sides have.
#[inline(always)]
#[no_panic]
fn copy_prefix(destination: &mut [u8], source: &[u8]) {
    let len = destination.len().min(source.len());
    destination[..len].copy_from_slice(&source[..len]);
}

#[no_panic]
fn payload(index: usize) -> &'static [u8] {
    match (
        data::AUDIO_OFFSETS.get(index),
        data::AUDIO_OFFSETS.get(index + 1),
    ) {
        (Some(&start), Some(&end)) => data::AUDIO_PAYLOADS.get(start..end).unwrap_or_default(),
        _ => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn byte_codes_preserve_every_source_command_without_collisions() {
        let mut used = [false; 256];
        let mut check = |command: Command| {
            let code = command.pack();
            assert!(!used[usize::from(code)]);
            used[usize::from(code)] = true;
            assert_eq!(Command::unpack(code), command);
        };
        for id in 1..=18 {
            for slot in 0..4 {
                check(Command::Sound { id, slot });
            }
        }
        for id in 1..=11 {
            for hurried in [false, true] {
                check(Command::Track { id, hurried });
            }
        }
        check(Command::StopMusic);
        assert_eq!(used.into_iter().filter(|used| *used).count(), 95);
    }

    #[test]
    fn packed_audio_ram_writes_match_original_lua() {
        let mut reference = include_str!("data/audio_reference.csv")
            .lines()
            .filter(|line| !line.starts_with('#'));
        let mut memory = AudioMemory::new();
        let mut cases = 0;
        while let Some(line) = reference.next() {
            let fields: heapless::Vec<u32, 9> = line
                .split(',')
                .skip(1)
                .map(|v| v.parse().unwrap())
                .collect();
            assert_eq!(fields[0], cases);
            if cases < 6424 && cases % 73 == 0 || cases == 6424 {
                memory = AudioMemory::new();
            }
            let command = if fields[1] == 0 {
                Command::Track {
                    id: fields[2] as u8,
                    hurried: fields[4] <= 24000,
                }
            } else {
                Command::Sound {
                    id: fields[2] as u8,
                    slot: fields[3] as u8,
                }
            };
            if fields[5] == 0 {
                memory.apply(command);
            }
            let hash = (0..0x1200).fold(2166136261u32, |hash, offset| {
                let byte = if offset < 0x100 {
                    memory.pattern((offset / 4) as u8)[offset % 4]
                } else {
                    let sound = offset - 0x100;
                    memory.sound((sound / 68) as u8)[sound % 68]
                };
                (hash ^ u32::from(byte)).wrapping_mul(16777619)
            });
            assert_eq!(hash, fields[6], "case {cases}, {command:?}");
            assert_eq!(fields[7], u32::from(fields[5] == 0));
            if fields[5] == 0 {
                let event = reference.next().unwrap();
                if let Command::Sound { slot, .. } = command {
                    let mut expected = heapless::String::<8>::new();
                    core::fmt::Write::write_fmt(&mut expected, format_args!("S,{}", 60 + slot))
                        .unwrap();
                    assert_eq!(event, expected.as_str());
                } else {
                    assert_eq!(event, "M,0");
                }
            }
            cases += 1;
        }
        assert_eq!(cases, 6435);
    }
}
