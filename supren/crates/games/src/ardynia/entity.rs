/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Core `Entity` struct, its self-contained (no per-type dispatch)
//! methods, and the `EntityKind`/`ENTITY_TEMPLATES` static data every
//! entity type is built from — verbatim port of `src/entity.h`,
//! `src/entity.cpp`, `src/direction.h`, `src/mirrorMode.h`, `src/util.h`/
//! `src/util.cpp`, and `src/entityTemplates.h`'s `entityProperties[]`
//! table.
//!
//! `Entity::render`/`update`/`onCollide` (the generic wrapper around each
//! type's `updatePtr`/`collideOtherEntityPtr` function pointer) are
//! deliberately **not** ported here — they only make sense once the
//! match-based per-type dispatch exists (port phase 5), so they land
//! there instead. Everything in this file works standalone.
//!
//! ardynia:src/entity.h ardynia:src/entity.cpp ardynia:src/direction.h
//! ardynia:src/mirrorMode.h ardynia:src/util.h ardynia:src/util.cpp
//! ardynia:src/entityTemplates.h

use super::entity_types::{self, EntityType};
use supren_no_panic::no_panic;

/// Arduboy's native screen size — ardynia:src/direction.h (WIDTH/HEIGHT
/// come from Arduboy2, not a project header, but every room/entity
/// bound check in this port needs them).
pub const WIDTH: i16 = 128;
pub const HEIGHT: i16 = 64;

/// ardynia:src/direction.h
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(i8)]
pub enum Direction {
    Left = 0,
    Right = 1,
    Up = 2,
    Down = 3,
}

/// Bit masks, not a plain enum — an entity can be mirrored both ways at
/// once (`rotate_via_mirror`). ardynia:src/mirrorMode.h
pub type MirrorMode = u8;
pub const MIRROR_HORIZONTAL: MirrorMode = 1;
pub const MIRROR_VERTICAL: MirrorMode = 2;

/// ardynia:src/util.h ardynia:src/util.cpp
pub mod util {
    use super::{HEIGHT, WIDTH};
    use supren_no_panic::no_panic;

    /// ardynia:src/util.cpp:4 Util::clamp
    ///
    /// C++ signature is `clamp(int8_t val, int8_t minVal, int8_t
    /// maxVal) -> uint8_t` — callers that pass a wider (`i16`) value
    /// get it implicitly narrowed to `i8` first (two's-complement
    /// truncation), same as `val as i8` here.
    #[no_panic]
    pub fn clamp(val: i8, min_val: i8, max_val: i8) -> u8 {
        val.max(min_val).min(max_val) as u8
    }

    /// ardynia:src/util.cpp:8 Util::isOffScreen
    #[no_panic]
    pub fn is_off_screen(x: i16, y: i8, margin: u8) -> bool {
        x < 0 || y < 0 || x + margin as i16 >= WIDTH - 16 || y as i16 + margin as i16 >= HEIGHT
    }
}

// ── Entity type templates ────────────────────────────────────────────

/// Which of the 25 "fully participating" entity types this is — mirrors
/// `entityTypes.h`'s numbering exactly (`Sword = 0` .. `Torch = 24`) so
/// `self as usize` indexes `ENTITY_TEMPLATES` directly, the same way the
/// original indexes `entityProperties`/`entityPointers`. `ITEM_DROP`/
/// `PLAYER`/`UNSET` (253/254/255 in `entity_types`) are deliberately not
/// variants here — they're not real entity types, just sentinel values
/// `Entity::kind` (a raw `EntityType`/`u8`, not this enum) can also take.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum EntityKind {
    Sword = 0,
    Boomerang = 1,
    Bomb = 2,
    Chest = 3,
    Heart = 4,
    Key = 5,
    Blob = 6,
    Bat = 7,
    Skeleton = 8,
    Spike = 9,
    Snake = 10,
    GiantBat = 11,
    BlobMother = 12,
    Nemesis = 13,
    Teleporter = 14,
    Lock = 15,
    BossLock = 16,
    Projectile = 17,
    Explosion = 18,
    SecretWall = 19,
    TriggerDoor = 20,
    Switch = 21,
    Pot = 22,
    SunkenBridge = 23,
    Torch = 24,
}

impl EntityKind {
    /// `entityType & ENTITY_MASK` decode — `None` for a raw byte outside
    /// the 25 real entity types (e.g. `UNSET`/`PLAYER`/`ITEM_DROP`, or a
    /// corrupt value).
    #[no_panic]
    pub fn from_raw(raw: EntityType) -> Option<EntityKind> {
        use EntityKind::*;
        Some(match raw & entity_types::ENTITY_MASK {
            0 => Sword,
            1 => Boomerang,
            2 => Bomb,
            3 => Chest,
            4 => Heart,
            5 => Key,
            6 => Blob,
            7 => Bat,
            8 => Skeleton,
            9 => Spike,
            10 => Snake,
            11 => GiantBat,
            12 => BlobMother,
            13 => Nemesis,
            14 => Teleporter,
            15 => Lock,
            16 => BossLock,
            17 => Projectile,
            18 => Explosion,
            19 => SecretWall,
            20 => TriggerDoor,
            21 => Switch,
            22 => Pot,
            23 => SunkenBridge,
            24 => Torch,
            _ => return None,
        })
    }

    #[no_panic]
    pub fn template(self) -> &'static EntityTemplate {
        &ENTITY_TEMPLATES[self as usize]
    }
}

/// One entity type's static template — the *effective* (post-`loadEntity`
/// unpack) width/height/health/damage, not the raw packed
/// `entityProperties[]` bytes (packing was an AVR-flash-space trick with
/// no meaning once unpacked). See `SUNKEN_BRIDGE`'s entry below for the
/// one place that distinction actually matters.
#[derive(Clone, Copy)]
pub struct EntityTemplate {
    pub width: u8,
    pub height: u8,
    pub health: i8,
    pub damage: i8,
    pub duration: u8,
    pub needs_mask: bool,
    /// `None` for types the original never renders directly (doors,
    /// bridges — handled by tile/room state instead).
    pub tiles: Option<&'static [u8]>,
}

#[no_panic]
const fn t(
    width: u8,
    height: u8,
    health: i8,
    damage: i8,
    duration: u8,
    needs_mask: bool,
    tiles: Option<&'static [u8]>,
) -> EntityTemplate {
    EntityTemplate {
        width,
        height,
        health,
        damage,
        duration,
        needs_mask,
        tiles,
    }
}

/// ardynia:src/entityTemplates.h:49 entityProperties (unpacked) +
/// ardynia:src/entityTemplates.h:201 entityPointers (tiles column only —
/// `updatePtr`/`collideOtherEntityPtr` become match dispatch in phase 5).
pub const ENTITY_TEMPLATES: [EntityTemplate; entity_types::NUM_ENTITIES as usize] = [
    // 0 Sword
    t(
        16,
        16,
        0,
        1,
        20,
        true,
        Some(&super::sprites::SWORD_PLUS_MASK),
    ),
    // 1 Boomerang
    t(
        8,
        8,
        0,
        0,
        20,
        true,
        Some(&super::sprites::BOOMERANG_PLUS_MASK),
    ),
    // 2 Bomb
    t(8, 8, 0, 0, 150, true, Some(&super::sprites::BOMB_PLUS_MASK)),
    // 3 Chest
    t(14, 8, 0, 0, 20, false, Some(&super::sprites::CHEST_TILES)),
    // 4 Heart
    t(
        7,
        8,
        0,
        0,
        180,
        true,
        Some(&super::sprites::HEART_PLUS_MASK),
    ),
    // 5 Key
    t(3, 8, 0, 0, 0, true, Some(&super::sprites::KEY_PLUS_MASK)),
    // 6 Blob
    t(8, 8, 2, 1, 0, true, Some(&super::sprites::BLOB_PLUS_MASK)),
    // 7 Bat
    t(8, 8, 1, 1, 0, true, Some(&super::sprites::BAT_PLUS_MASK)),
    // 8 Skeleton
    t(
        16,
        16,
        2,
        1,
        0,
        true,
        Some(&super::sprites::SKELETON_PLUS_MASK),
    ),
    // 9 Spike
    t(8, 8, 0, 1, 11, false, Some(&super::sprites::SPIKE_TILES)),
    // 10 Snake
    t(
        13,
        8,
        1,
        1,
        11,
        true,
        Some(&super::sprites::SNAKE_PLUS_MASK),
    ),
    // 11 GiantBat
    t(
        16,
        16,
        8,
        1,
        10,
        true,
        Some(&super::sprites::GIANT_BAT_PLUS_MASK),
    ),
    // 12 BlobMother
    t(
        15,
        16,
        6,
        1,
        10,
        true,
        Some(&super::sprites::BLOB_MOTHER_PLUS_MASK),
    ),
    // 13 Nemesis — reuses the player's own sprite sheet (see entity.cpp's
    // `render`: it's drawn with an extra offset to compensate).
    t(
        8,
        8,
        15,
        0,
        30,
        true,
        Some(&super::sprites::PLAYER_PLUS_MASK),
    ),
    // 14 Teleporter — invisible, tile-rendered.
    t(16, 4, 0, 0, 0, false, None),
    // 15 Lock
    t(16, 16, 1, 0, 0, false, Some(&super::sprites::LOCK_TILES)),
    // 16 BossLock
    t(
        16,
        16,
        1,
        0,
        0,
        false,
        Some(&super::sprites::BOSS_LOCK_TILES),
    ),
    // 17 Projectile
    t(
        8,
        8,
        0,
        2,
        20,
        false,
        Some(&super::sprites::PROJECTILE_TILES),
    ),
    // 18 Explosion
    t(
        16,
        16,
        0,
        1,
        20,
        false,
        Some(&super::sprites::EXPLOSION_TILES),
    ),
    // 19 SecretWall
    t(
        16,
        16,
        1,
        0,
        0,
        false,
        Some(&super::sprites::SECRET_WALL_TILES),
    ),
    // 20 TriggerDoor — invisible, tile-rendered.
    t(16, 8, 0, 0, 20, false, None),
    // 21 Switch
    t(8, 8, 0, 0, 0, false, Some(&super::sprites::SWITCH_TILES)),
    // 22 Pot
    t(8, 8, 0, 0, 0, false, Some(&super::sprites::POT_TILES)),
    // 23 SunkenBridge — source packs `widthAndHeight(0, 0)`, which
    // *underflows* in `loadEntity`'s unpack (`(0-1)&0xF + 1 == 16`), so
    // the real loaded size is 16×16, not 0×0. Never rendered/collided
    // either way (no tiles, no update/collide fn) — it's a pure
    // room-type flag carrier — but this is the exact kind of C++
    // wraparound quirk the port's fidelity rules exist to catch, so the
    // *effective* value is recorded here rather than the literal 0.
    t(16, 16, 0, 0, 0, false, None),
    // 24 Torch
    t(8, 8, 1, 0, 0, false, Some(&super::sprites::TORCH_TILES)),
];

// ── Entity ────────────────────────────────────────────────────────────

/// ardynia:src/entity.cpp:11
const BOUNCE_AMOUNT: i8 = 16;

/// Raw entity state — mirrors `entity.h`'s `Entity` class fields, minus
/// `updatePtr`/`collideOtherEntityPtr` (phase 5's match dispatch
/// replaces them).
///
/// `tiles` *is* kept as a per-instance field (not just derived from
/// `EntityKind::template()`) — `SecretWall`/`TriggerDoor` mutate it at
/// runtime (nulling it out when destroyed, switching between vertical/
/// horizontal door art), which a template-only lookup can't represent.
/// `Game::load_entity` seeds it from the template, same as the
/// original's `loadEntity()`.
///
/// `kind` stays a raw `EntityType` (`u8`), not `EntityKind` — the
/// original's `entity.type` also holds `UNSET` (255, "this slot is
/// free") and other sentinels outside the 25-variant range, and later
/// phases need to preserve that exact free-slot-scanning pattern
/// (`spawnNewEntity` et al.) rather than switching to `Option<Entity>`.
#[derive(Clone, Copy)]
pub struct Entity {
    pub kind: EntityType,
    pub x: i16,
    pub y: i8,
    pub prev_x: i16,
    pub prev_y: i8,
    pub vx: i8,
    pub vy: i8,
    pub width: u8,
    pub height: u8,
    pub dir: Direction,
    pub tiles: Option<&'static [u8]>,
    pub health: i8,
    pub damage: i8,
    pub duration: u8,
    pub current_frame: u8,
    pub mirror: MirrorMode,
    pub took_damage_count: u8,
    pub stun_count: u8,
    pub death_count: u8,
    pub needs_mask: bool,
}

impl Default for Entity {
    /// ardynia:entity.h:62 Entity()
    #[no_panic]
    fn default() -> Self {
        Entity {
            kind: entity_types::UNSET,
            x: 0,
            y: 0,
            prev_x: 0,
            prev_y: 0,
            vx: 0,
            vy: 0,
            width: 0,
            height: 0,
            tiles: None,
            dir: Direction::Down,
            health: 0,
            damage: 0,
            duration: 0,
            current_frame: 0,
            mirror: 0,
            took_damage_count: 0,
            stun_count: 0,
            death_count: 0,
            needs_mask: true,
        }
    }
}

impl Entity {
    /// ardynia:entity.h:12 determineDirection
    #[no_panic]
    fn determine_direction(px: i16, py: i8, x: i16, y: i8, prev_dir: Direction) -> Direction {
        if px == x && py == y {
            return prev_dir;
        }
        if px == x {
            if py > y {
                Direction::Up
            } else {
                Direction::Down
            }
        } else if px > x {
            Direction::Left
        } else {
            Direction::Right
        }
    }

    /// Move the entity to a new location. `reset_prev` clears
    /// `prev_x`/`prev_y` to the new location too, needed when the
    /// entity is moving to an entirely new location (e.g.
    /// overworld→dungeon) rather than stepping from where it was.
    ///
    /// ardynia:entity.h:92 moveTo
    #[no_panic]
    pub fn move_to(&mut self, new_x: i16, new_y: i8, reset_prev: bool) {
        if reset_prev {
            self.prev_x = new_x;
            self.prev_y = new_y;
        } else if self.prev_x != self.x || self.prev_y != self.y {
            self.prev_x = self.x;
            self.prev_y = self.y;
        }

        self.x = new_x;
        self.y = new_y;

        self.dir = Self::determine_direction(self.prev_x, self.prev_y, self.x, self.y, self.dir);
    }

    /// ardynia:entity.h:107 stayInside
    ///
    /// `max_x - width`/`max_y - height` use `i16` arithmetic (matching
    /// C++'s implicit int promotion for `uint8_t - uint8_t`) rather than
    /// `u8` subtraction, which would panic on overflow if `width`/
    /// `height` ever exceeds `max_x`/`max_y`.
    #[no_panic]
    pub fn stay_inside(&mut self, min_x: u8, max_x: u8, min_y: u8, max_y: u8) {
        self.x = util::clamp(
            self.x as i8,
            min_x as i8,
            (max_x as i16 - self.width as i16) as i8,
        ) as i16;
        self.y = util::clamp(
            self.y,
            min_y as i8,
            (max_y as i16 - self.height as i16) as i8,
        ) as i8;
    }

    /// ardynia:entity.h:112 isOffScreen
    #[no_panic]
    pub fn is_off_screen(&self) -> bool {
        self.x < 0 || self.y < 0 || self.x >= WIDTH - 16 || self.y as i16 >= HEIGHT
    }

    /// ardynia:entity.h:116 undoMove
    #[no_panic]
    pub fn undo_move(&mut self) {
        self.x = self.prev_x;
        self.y = self.prev_y;
    }

    /// ardynia:entity.cpp:43 overlaps
    #[no_panic]
    pub fn overlaps(&self, other: &Entity) -> bool {
        !(other.x >= self.x + self.width as i16
            || other.x + other.width as i16 <= self.x
            || other.y as i16 >= self.y as i16 + self.height as i16
            || other.y as i16 + other.height as i16 <= self.y as i16)
    }

    /// ardynia:entity.cpp:52 bounceBack
    #[no_panic]
    pub fn bounce_back(&mut self, bounce_away_from_a: &Entity, bounce_away_from_b: &Entity) {
        let acx = bounce_away_from_a.x as i8 + (bounce_away_from_a.width / 2) as i8;
        let acy = bounce_away_from_a.y + (bounce_away_from_a.height / 2) as i8;
        let bcx = bounce_away_from_b.x as i8 + (bounce_away_from_b.width / 2) as i8;
        let bcy = bounce_away_from_b.y + (bounce_away_from_b.height / 2) as i8;

        let diff_x = acx.wrapping_sub(bcx);
        let diff_y = acy.wrapping_sub(bcy);

        let mut bounce_x_amount: i8 = 0;
        let mut bounce_y_amount: i8 = 0;

        if diff_x.abs() > diff_y.abs() {
            bounce_x_amount = if diff_x > 0 {
                BOUNCE_AMOUNT
            } else {
                -BOUNCE_AMOUNT
            };
        } else {
            bounce_y_amount = if diff_y > 0 {
                BOUNCE_AMOUNT
            } else {
                -BOUNCE_AMOUNT
            };
        }

        let cur_dir = self.dir;
        let new_x = util::clamp(
            (self.x as i8).wrapping_add(bounce_x_amount),
            0,
            (WIDTH - 17 - self.width as i16) as i8,
        ) as i16;
        let new_y = util::clamp(
            self.y.wrapping_add(bounce_y_amount),
            0,
            (HEIGHT - self.height as i16 - 1) as i8,
        ) as i8;
        self.move_to(new_x, new_y, false);
        self.dir = cur_dir;
    }

    /// Fakes a spin animation via mirror-flipping (no dedicated spin
    /// art) — used by `Boomerang`. ardynia:entity.cpp:75 rotateViaMirror
    #[no_panic]
    pub fn rotate_via_mirror(&mut self, frame: u8) {
        self.mirror = if frame > 49 {
            MIRROR_HORIZONTAL | MIRROR_VERTICAL
        } else if frame > 39 {
            MIRROR_HORIZONTAL
        } else if frame > 29 {
            0
        } else if frame > 19 {
            MIRROR_HORIZONTAL | MIRROR_VERTICAL
        } else if frame > 9 {
            MIRROR_HORIZONTAL
        } else {
            0
        };
    }

    /// ardynia:entity.cpp:19 moveTowardsOtherEntity
    #[no_panic]
    pub fn move_towards_other_entity(&mut self, other: &Entity, amount: u8) {
        let ox = other.x;
        let oy = other.y;

        let mut nx = self.x;
        let mut ny = self.y;

        if nx - ox > 0 {
            nx -= amount as i16;
            self.mirror = 0;
        } else if nx - ox < 0 {
            nx += amount as i16;
            self.mirror = MIRROR_HORIZONTAL;
        }

        if ny - oy > 0 {
            ny -= amount as i8;
        } else if ny - oy < 0 {
            ny += amount as i8;
        }

        self.move_to(nx, ny, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entity_kind_from_raw_masks_misc_bits() {
        let raw = entity_types::misc_and_entity_type(5, entity_types::BLOB);
        assert_eq!(EntityKind::from_raw(raw), Some(EntityKind::Blob));
    }

    #[test]
    fn entity_kind_from_raw_rejects_sentinels() {
        assert_eq!(EntityKind::from_raw(entity_types::UNSET), None);
        assert_eq!(EntityKind::from_raw(entity_types::PLAYER), None);
    }

    #[test]
    fn sunken_bridge_template_has_underflowed_size() {
        assert_eq!(EntityKind::SunkenBridge.template().width, 16);
        assert_eq!(EntityKind::SunkenBridge.template().height, 16);
    }

    #[test]
    fn default_entity_is_unset() {
        assert_eq!(Entity::default().kind, entity_types::UNSET);
    }

    #[test]
    fn move_to_tracks_direction() {
        let mut e = Entity {
            x: 10,
            y: 10,
            ..Entity::default()
        };
        e.move_to(10, 5, false);
        assert_eq!(e.dir, Direction::Up);
        e.move_to(20, 5, false);
        assert_eq!(e.dir, Direction::Right);
    }

    #[test]
    fn overlaps_detects_rectangle_intersection() {
        let a = Entity {
            x: 0,
            y: 0,
            width: 8,
            height: 8,
            ..Entity::default()
        };
        let b = Entity {
            x: 4,
            y: 4,
            width: 8,
            height: 8,
            ..Entity::default()
        };
        let c = Entity {
            x: 20,
            y: 20,
            width: 8,
            height: 8,
            ..Entity::default()
        };
        assert!(a.overlaps(&b));
        assert!(!a.overlaps(&c));
    }
}
