/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Source-packed audio writes. Music and effects share mutable PICO-8 RAM.

use super::data;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Track { id: u8, hurried: bool },
    Sound { id: u8, slot: u8 },
    StopMusic,
}

impl Command {
    pub(super) fn pack(self) -> u8 {
        match self {
            Self::Sound { id, slot } => {
                assert!((1..=18).contains(&id) && slot < 4);
                ((id - 1) << 2) | slot
            }
            Self::Track { id, hurried } => {
                assert!((1..=11).contains(&id));
                0x80 | (u8::from(hurried) << 4) | id
            }
            Self::StopMusic => 0xff,
        }
    }

    pub(super) fn unpack(code: u8) -> Self {
        if code == 0xff {
            Self::StopMusic
        } else if code & 0x80 != 0 {
            assert!(code & 0x60 == 0 && (1..=11).contains(&(code & 15)));
            Self::Track {
                id: code & 15,
                hurried: code & 16 != 0,
            }
        } else {
            assert!(code < 18 * 4);
            Self::Sound {
                id: (code >> 2) + 1,
                slot: code & 3,
            }
        }
    }
}

pub struct AudioMemory {
    bytes: [u8; 0x1200],
}

impl Default for AudioMemory {
    fn default() -> Self {
        Self::new()
    }
}

impl AudioMemory {
    pub fn new() -> Self {
        let mut bytes = [0; 0x1200];
        bytes.copy_from_slice(data::AUDIO_INITIAL);
        Self { bytes }
    }

    pub fn apply(&mut self, command: Command) {
        match command {
            Command::Track { id, hurried } => {
                let first = usize::from(id - 1) * 2;
                let sounds = payload(first);
                let patterns = payload(first + 1);
                self.bytes[0x100..0x100 + sounds.len()].copy_from_slice(sounds);
                self.bytes[..patterns.len()].copy_from_slice(patterns);
                if hurried && id < 6 {
                    // Source pokes all 32 speed bytes, including untouched tail.
                    for sound in 0..32 {
                        let speed = &mut self.bytes[0x100 + sound * 68 + 65];
                        *speed = ((u32::from(*speed) * 43713) >> 16) as u8;
                    }
                }
            }
            Command::Sound { id, slot } => {
                let start = 0x100 + usize::from(60 + slot) * 68;
                self.bytes[start..start + 68].copy_from_slice(payload(22 + usize::from(id - 1)));
            }
            Command::StopMusic => {}
        }
    }

    pub fn pattern(&self, index: u8) -> &[u8] {
        let start = usize::from(index) * 4;
        &self.bytes[start..start + 4]
    }

    pub fn sound(&self, index: u8) -> &[u8] {
        let start = 0x100 + usize::from(index) * 68;
        &self.bytes[start..start + 68]
    }
}

fn payload(index: usize) -> &'static [u8] {
    &data::AUDIO_PAYLOADS[data::AUDIO_OFFSETS[index]..data::AUDIO_OFFSETS[index + 1]]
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
            let hash = memory.bytes.iter().fold(2166136261u32, |hash, byte| {
                (hash ^ u32::from(*byte)).wrapping_mul(16777619)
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
