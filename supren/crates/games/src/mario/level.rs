/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! `dc` level decoder, preserving fractional block metadata.

use super::data;
use supren_no_panic::no_panic;

/// Bounds verified across 38 composed maps and five backgrounds.
pub const MAX_COLUMNS: usize = 480;
pub const ROWS: usize = 14;
pub const MAX_SPAWN_POINTS: usize = 37;
const REMAP: [usize; 8] = [21, 45, 83, 9, 24, 25, 28, 15];
const TRAITS: [[usize; 6]; 16] = [
    [1, 1, 2, 1, 3, 3],
    [7, 1, 2, 1, 3, 3],
    [1, 7, 2, 1, 3, 3],
    [7, 7, 2, 1, 3, 3],
    [7, 7, 1, 1, 2, 2],
    [7, 1, 1, 1, 5, 6],
    [1, 7, 1, 1, 5, 6],
    [7, 7, 1, 1, 5, 6],
    [0; 6],
    [7, 1, 1, 2, 4, 4],
    [1, 7, 1, 2, 4, 4],
    [7, 7, 1, 2, 4, 4],
    [0; 6],
    [7, 1, 1, 1, 5, 6],
    [1, 7, 1, 1, 5, 6],
    [7, 7, 1, 1, 5, 6],
];

/// `sprite + block_kind / 16`, packed without losing fractional data.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tile(u16);

impl Tile {
    #[no_panic]
    pub(super) const fn new(sprite: u8, block_kind: u8) -> Self {
        Self(sprite as u16 * 16 + block_kind as u16)
    }
    #[no_panic]
    pub const fn sprite(self) -> u8 {
        (self.0 / 16) as u8
    }
    #[no_panic]
    pub const fn block_kind(self) -> u8 {
        (self.0 % 16) as u8
    }
    #[no_panic]
    fn encode(self) -> Result<u8, DecodeError> {
        data::TILE_VALUES
            .binary_search(&self.0)
            .map(|index| index as u8)
            .map_err(|_| DecodeError::InvalidLookup)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpawnPoint {
    pub pattern: u16,
    pub x: u16,
    pub y: u16,
    pub xv: u16,
    pub yv: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecodeError {
    InvalidMap,
    TruncatedRecord,
    InvalidDefinition,
    InvalidLookup,
    TooManyColumns,
    TooManySpawnPoints,
}

pub struct Level {
    // Byte codes index immutable source tile values in flash. Tile view keeps
    // sprite and fractional block kind exact through every runtime mutation.
    tiles: [[u8; MAX_COLUMNS]; ROWS],
    pub spawn_points: heapless::Vec<SpawnPoint, MAX_SPAWN_POINTS>,
    pub kind: u8,
    pub background: u8,
    pub width_tiles: u16,
}

impl Default for Level {
    #[no_panic]
    fn default() -> Self {
        Self::new()
    }
}

impl Level {
    /// # Safety
    /// Destination must be aligned, writable, and exclusively owned.
    #[no_panic]
    pub(super) unsafe fn init_in_place(destination: *mut Self) {
        unsafe {
            core::ptr::addr_of_mut!((*destination).tiles).write_bytes(0, 1);
            core::ptr::addr_of_mut!((*destination).spawn_points).write(heapless::Vec::new());
            core::ptr::addr_of_mut!((*destination).kind).write(0);
            core::ptr::addr_of_mut!((*destination).background).write(0);
            core::ptr::addr_of_mut!((*destination).width_tiles).write(0);
        }
    }

    #[no_panic]
    pub const fn new() -> Self {
        Self {
            tiles: [[0; MAX_COLUMNS]; ROWS],
            spawn_points: heapless::Vec::new(),
            kind: 0,
            background: 0,
            width_tiles: 0,
        }
    }

    #[no_panic]
    pub fn tile(&self, column: i32, row: i32) -> Tile {
        if column < 0 || row < 0 {
            return Tile(0);
        }
        self.tiles
            .get(row as usize)
            .and_then(|tiles| tiles.get(column as usize))
            .copied()
            .map_or(Tile(0), |code| {
                Tile(crate::vec_ext::entry(&data::TILE_VALUES, usize::from(code)))
            })
    }

    #[no_panic]
    pub(super) fn set_tile(&mut self, column: i32, row: i32, tile: Tile) {
        if column >= 0
            && row >= 0
            && let Some(destination) = self
                .tiles
                .get_mut(row as usize)
                .and_then(|tiles| tiles.get_mut(column as usize))
        {
            if let Ok(code) = tile.encode() {
                *destination = code;
            }
        }
    }

    /// Repeat background before foreground, matching `nl`.
    #[no_panic]
    pub fn load(&mut self, map: u8) -> Result<(), DecodeError> {
        if map == 0 {
            return Err(DecodeError::InvalidMap);
        }
        let background = *data::BACKGROUND_MAPS
            .get(usize::from(map) - 1)
            .ok_or(DecodeError::InvalidMap)?;
        self.tiles.fill([0; MAX_COLUMNS]);
        self.spawn_points.clear();
        self.decode_map(background, 8)?;
        self.decode_map(map, 0)
    }

    #[no_panic]
    fn decode_map(&mut self, map: u8, repeat: usize) -> Result<(), DecodeError> {
        let index = usize::from(map);
        if index == 0 || index >= data::LEVEL_OFFSETS.len() {
            return Err(DecodeError::InvalidMap);
        }
        let mut reader = Nibbles {
            cursor: data::LEVEL_OFFSETS[index - 1],
            limit: data::LEVEL_OFFSETS[index],
        };
        self.kind = reader.read(1)? as u8;
        self.background = reader.read(1)? as u8;
        self.width_tiles = (reader.read(2)? * 16 + 16) as u16;
        let mut screen = 0;
        while reader.cursor < reader.limit - 1 {
            let mut object = reader.read(2)?;
            let (mut x, mut y) = if object >= 128 {
                let x = object % 16;
                let y = reader.read(1)?;
                object = *REMAP
                    .get(object / 16 - 8)
                    .ok_or(DecodeError::InvalidDefinition)?;
                (x, y)
            } else {
                (reader.read(1)?, reader.read(1)?)
            };
            if y > 12 {
                screen += y - 12;
                y = reader.read(1)?;
            }
            x += screen * 16;
            let definition = data::OBJECT_DEFINITIONS
                .get(object * 4 + 3..object * 4 + 7)
                .ok_or(DecodeError::InvalidDefinition)?;
            let sx = usize::from(definition[0]);
            let sy = usize::from(definition[1]);
            let dw = usize::from(definition[2] / 16) + 1;
            let dh = usize::from(definition[2] % 16) + 1;
            let kind = usize::from(definition[3] / 16);
            let traits = *TRAITS.get(kind).ok_or(DecodeError::InvalidDefinition)?;
            if traits[0] == 0 {
                return Err(DecodeError::InvalidDefinition);
            }
            let mut params = [0; 6];
            for (output, selector) in params.iter_mut().zip(traits) {
                let extra = reader.read(selector / 7)?;
                *output = [
                    0,
                    1,
                    256,
                    usize::from(data::OBJECT_DEFINITIONS[1]),
                    dw,
                    dh,
                    extra,
                ]
                .get(selector.wrapping_sub(1))
                .copied()
                .ok_or(DecodeError::InvalidDefinition)?;
            }
            let [xv, yv, border_start, border_end, pxsize, pysize] = params;
            if pxsize == 0 || pysize == 0 {
                return Err(DecodeError::InvalidDefinition);
            }
            let tw = (dw + xv).max(xv * 16 * (kind / 13)) - 1;
            let th = (dh + yv).max(yv * usize::from(data::OBJECT_DEFINITIONS[0]) * (kind / 13)) - 1;
            let metadata = if (65..=74).contains(&object) {
                object - 64
            } else {
                0
            };
            if (75..=122).contains(&object) {
                self.spawn_points
                    .push(SpawnPoint {
                        pattern: (object - 74) as u16,
                        x: (x * 8) as u16,
                        y: (y * 8) as u16,
                        xv: xv as u16,
                        yv: yv as u16,
                    })
                    .map_err(|_| DecodeError::TooManySpawnPoints)?;
            }
            for repetition in 0..=repeat {
                for column in 0..=tw {
                    for row in 0..=th {
                        let px = (column as isize - dw as isize)
                            .checked_rem_euclid(pxsize as isize)
                            .ok_or(DecodeError::InvalidDefinition)?
                            as usize;
                        let py = (row as isize - dh as isize)
                            .checked_rem_euclid(pysize as isize)
                            .ok_or(DecodeError::InvalidDefinition)?
                            as usize;
                        let tx = sx
                            + if column >= dw {
                                border_start * dw
                                    + px
                                    + border_end
                                        * (column
                                            .checked_div(tw)
                                            .ok_or(DecodeError::InvalidDefinition)?
                                            * (pxsize - px)
                                            + dw)
                            } else {
                                column
                            };
                        let ty = sy
                            + if row >= dh {
                                border_start * dh
                                    + py
                                    + border_end
                                        * (row
                                            .checked_div(th)
                                            .ok_or(DecodeError::InvalidDefinition)?
                                            * (pysize - py)
                                            + dh)
                            } else {
                                row
                            };
                        if tx >= 109 || ty >= ROWS {
                            return Err(DecodeError::InvalidLookup);
                        }
                        let tile = data::LOOKUP_TILES[ty * 109 + tx];
                        if crate::vec_ext::entry(data::SPRITE_FLAGS, usize::from(tile)) < 128
                            && y + row < ROWS
                        {
                            let destination = self.tiles[y + row]
                                .get_mut(x + column + repetition * 48)
                                .ok_or(DecodeError::TooManyColumns)?;
                            *destination = Tile(u16::from(tile) * 16 + metadata as u16).encode()?;
                        }
                    }
                }
            }
        }
        Ok(())
    }
}

struct Nibbles {
    cursor: usize,
    limit: usize,
}

impl Nibbles {
    #[no_panic]
    fn read(&mut self, count: usize) -> Result<usize, DecodeError> {
        if self.cursor + count > self.limit {
            return Err(DecodeError::TruncatedRecord);
        }
        let mut result = 0;
        for _ in 0..count {
            result = result * 16
                + usize::from(
                    *data::LEVEL_NIBBLES
                        .get(self.cursor.wrapping_sub(1))
                        .ok_or(DecodeError::TruncatedRecord)?,
                );
            self.cursor += 1;
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tile_codes_preserve_metadata_and_reject_unknown_values() {
        assert_eq!(data::TILE_VALUES[0], 0);
        assert!(data::TILE_VALUES.len() <= 256);
        for (index, &value) in data::TILE_VALUES.iter().enumerate() {
            let tile = Tile(value);
            assert_eq!(usize::from(tile.encode().unwrap()), index);
            assert_eq!(Tile::new(tile.sprite(), tile.block_kind()), tile);
        }
        assert_eq!(Tile::new(255, 15).encode(), Err(DecodeError::InvalidLookup));
    }

    fn fingerprints(level: &Level) -> (u64, u64) {
        fn add(hash: &mut u64, value: u16) {
            for byte in value.to_le_bytes() {
                *hash = (*hash ^ u64::from(byte)).wrapping_mul(0x100000001b3);
            }
        }
        let mut tiles = 0xcbf29ce484222325;
        for row in &level.tiles {
            for tile in row {
                add(&mut tiles, data::TILE_VALUES[usize::from(*tile)]);
            }
        }
        let mut spawns = 0xcbf29ce484222325;
        for spawn in &level.spawn_points {
            for value in [spawn.pattern, spawn.x, spawn.y, spawn.xv, spawn.yv] {
                add(&mut spawns, value);
            }
        }
        (tiles, spawns)
    }

    #[test]
    fn every_map_matches_lua_verified_reference() {
        for (index, expected) in data::MAP_REFERENCES.iter().enumerate() {
            let mut level = Level::new();
            level.decode_map((index + 1) as u8, 0).unwrap();
            assert_eq!(fingerprints(&level), *expected, "map {}", index + 1);
        }
    }

    #[test]
    fn every_composed_map_matches_lua_verified_reference() {
        let mut level = Level::new();
        for (index, expected) in data::COMPOSED_REFERENCES.iter().enumerate() {
            level.load((index + 1) as u8).unwrap();
            assert_eq!(
                fingerprints(&level),
                *expected,
                "composed map {}",
                index + 1
            );
        }
    }

    #[test]
    fn invalid_map_and_outside_tiles_are_explicit() {
        let mut level = Level::new();
        for map in [0, 39, 255] {
            assert_eq!(level.load(map), Err(DecodeError::InvalidMap));
        }
        assert_eq!(level.tile(-1, 0), Tile(0));
        assert_eq!(level.tile(480, 0), Tile(0));
        assert_eq!(level.tile(0, 14), Tile(0));
        level.load(1).unwrap();
        assert_eq!(level.width_tiles, 240);
        assert_eq!(level.spawn_points.len(), 14);
        assert!(
            level
                .tiles
                .iter()
                .flatten()
                .any(|tile| data::TILE_VALUES[usize::from(*tile)] % 16 != 0)
        );
    }
}
