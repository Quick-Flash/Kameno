/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Per-entity-type `update`/`onCollide` behaviors — verbatim port of
//! `src/entities/*.cpp`, one module per type (mirroring the source
//! layout). See each module's own doc comment for its specific
//! behavior; see `super::game`'s doc comment for why these need a
//! `Game`/`ArdyniaSaveData` context parameter the original didn't
//! (no safe mutable-global equivalent in Rust).
//!
//! All 20 types are ported. Not yet done (see the port plan): the
//! match-based dispatch (`Entity::update`/`onCollide`'s original
//! per-type function-pointer indirection, `entityTemplates.h`'s
//! `entityPointers[]`) tying all of these together, and the generic
//! `Entity::update`/`onCollide` wrapper (stun-count gating, death-poof
//! triggering, the `ITEM_DROP` dice roll). Both need `Game::
//! detectEntityCollisions` (port phase 6) to actually exist first —
//! that's what determines which two entities (and from which array,
//! room `entities[]` or the player's own two slots) ever get passed to
//! `onCollide` together in the first place, which several of these
//! functions' exact signatures (anything taking `&mut Game` alongside
//! a `me`/`other` that may alias into it) will need to be reconciled
//! against once it's written — `Switch::on_collide` and
//! `Nemesis::update`'s sword sub-dispatch already hit this and were
//! adjusted (index-based / fully-detached parameters) as a preview of
//! what that reconciliation looks like.
//!
//! ardynia:src/entities/

pub mod bat;
pub mod blob;
pub mod blob_mother;
pub mod bomb;
pub mod boomerang;
pub mod chest;
pub mod common_enemy;
pub mod explosion;
pub mod lock;
pub mod nemesis;
pub mod pot;
pub mod projectile;
pub mod secret_wall;
pub mod skeleton;
pub mod snake;
pub mod spike;
pub mod switch;
pub mod sword;
pub mod torch;
pub mod trigger_door;
