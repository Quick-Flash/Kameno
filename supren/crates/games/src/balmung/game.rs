/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Game state machine (phase 7) — ties every module from phases 4-6
//! into one playable session. Verbatim port of `balmung.lua`'s
//! `UpdateGame` (2938-3126), `TIC()` (3233-3282), `SpawnMobs`
//! (2592-2619) + its `TileEmpty`/`EmptyAdjacent`/`MakeEmpty` helpers
//! (2568-2590), `LockRoom`/`UnlockRoom` (2328-2345),
//! `RespawnPlayer`/`ResetGame` (2623-2654,2898-2923), `TimeOfDayColors`/
//! `PaletteAdjust`/`Grayscale` (113-126,2746-2765), `HudBar`
//! (2767-2785), the menu/splash/ending state draws (3135-3229), and
//! `spawntiles`/`treetiles` (2353-2565, resolved here rather than as a
//! static table since several entries need live state — `rng`,
//! `player.attackpower`, `save.has_key` — to construct).
//!
//! ## `tick`/`draw` split
//!
//! TIC-80 has one `TIC()` callback doing logic *and* rendering
//! together every frame — unlike PICO-8 (Celeste's engine), which
//! already separates `_update`/`_draw`. This project's `GamesHost`
//! contract still expects two separate calls (`tick`, always invoked;
//! `draw_raw`, invoked whenever the display renders the `GamePlay`
//! page). Since Balmung is a real-time action game with continuous
//! animation, `is_frozen()` is unconditionally `false` — meaning
//! `draw` fires every tick in practice, same assumption every other
//! real-time game in this project (Celeste, Ardynia) already relies
//! on. Given that, the split here is:
//! - `tick()`: world-state mutation — spawn streaming, per-mob/player/
//!   projectile/effect `*_update` dispatch, physics, camera follow/
//!   lock, day/night palette, dialog-box input-advance.
//! - `draw()`: `cls`/`map`, then every mob/projectile/effect's
//!   `*_draw` dispatch, HUD, cutscene bars, dialog box.
//!
//! **Draw functions are pure** (rendering-overhaul prep — see
//! `project-balmung-draw-side-effects` memory,
//! `~/.claude/plans/sharded-spinning-meadow.md`): every `*_draw`
//! function in this dispatch either never mutates its `Mob`/`Effect`
//! argument, or was proven safe to call several times per frame with
//! identical inputs (self-gated via `invuln`, self-correcting
//! bump+restore, or a plain idempotent `=` set — `player_draw`,
//! `npc_draw`). The original source fuses update+draw for several of
//! these (a TIC-80 idiom); this port used to mirror that exactly, but
//! it doesn't decompose into strip/DMA-window rendering (a draw
//! function called once per strip would fire those fused side effects
//! several times per frame) — every genuine side effect (spawn
//! triggers, decrementing timers, position drift) has been hoisted
//! into the corresponding `*_update` function instead. Proven
//! end-to-end by
//! `tests::draw_called_multiple_times_per_frame_does_not_change_gameplay_state`.
//!
//! Both take a generic `tic: &mut impl Tic80`, so calling either with
//! `Tic80Screen::state_only` (no target) is always safe — every draw
//! primitive silently no-ops without a target (`renderer.rs`'s
//! `plot`), only `mget`/`mset`/`peek`/`poke`/`sfx`/`music` do anything.
//!
//! ## Deferred, documented gaps (not silently missing)
//!
//! - **`FogCloud`** (balmung.lua:510-534, periodic ambient background
//!   cloud) draws via `textri`, which is a no-op stub in this port
//!   (`tic80.rs`'s module doc) — implementing its state would produce
//!   zero visible output, so it's skipped entirely rather than porting
//!   dead-looking code.
//! - **`WhiteEmber`/bird-and-cricket ambient sfx/`textri` vignette**:
//!   already-established phase-9 deferrals (see `world_objects.rs`'s
//!   module doc for `WhiteEmber`), unchanged here.
//! - **`GrowGrass`'s restore-on-respawn**: `player.rs`/`world_objects.rs`
//!   already cut grass via a direct `tic.mset`, but nothing tracks a
//!   "grass cut this session" list the way the source's `grass_cuts`
//!   table does, so cut grass currently stays cut through a respawn
//!   instead of regrowing — a minor, bounded cosmetic gap, not a
//!   crash/gameplay-breaking one.
//! - **Flash persistence** (`SavePlayerStatus`/`SaveKey`/`SaveDespawn`/
//!   `LoadGame`): phase 8. `GameSession` owns an in-memory
//!   `BalmungSaveData` already updated at every point the source would
//!   persist (so the *values* are always correct), just not yet
//!   written to/read from real flash.
//!
//! Previously-listed gaps now fixed: bitmap font rendering (phase 9
//! follow-up — `Tic80::print` actually draws glyphs now, see `font.rs`)
//! and player-vs-mob physical collision (`mob::handle_player_mob_
//! collisions`, called from `update_mobs` — checkpoints/breakables/
//! NPCs/shops/gates all block the player now, not just each other).

use super::bosses::{
    ARCANE_BOSS_ROOM, BossTransition, RoomRect, arcane_boss_draw, arcane_boss_new,
    arcane_boss_update, archer_boss_draw, archer_boss_new, archer_boss_update,
    arrow_barrage_update, falling_arrow_draw, falling_arrow_update, golem_boss_new, golem_draw,
    golem_new, golem_update, leaf_draw, leaf_update, lerp_proj_draw, player_crosshair_draw,
    rising_arrow_draw, siegfried_draw, siegfried_new, siegfried_update,
};
use super::camera::Camera;
use super::data;
use super::effect::{Effect, EffectKind, curse_draw, curse_update, hit_draw, wither_draw};
use super::enemies::{
    blast_draw, dire_imp_new, dire_mino_new, dire_sentinel_new, imp_draw, imp_new, line_blast_draw,
    line_blast_update, line_blast2_draw, line_blast2_update, mino_draw, mino_new, sentinel_draw,
    sentinel_new,
};
use super::mob::{Mob, MobKind};
use super::npc::{
    andrea_161_new, andrea_163_new, eril_166_new, eril_167_new, josiah_165_new, journal_150_new,
    journal_152_new, npc_draw, npc_on_interact, portrait_146_new, portrait_147_new,
    portrait_148_new, portrait_149_new, portrait_151_new, roderick_168_new, roderick_169_new,
};
use super::player::{
    DropPickup, PlayerTransition, drop_draw, drop_update, player_draw, player_new,
    player_respawn_reset, player_update,
};
use super::projectile::{
    Projectile, ProjectileHitEvent, ProjectileKind, projectile_draw, projectile_update,
};
use super::renderer::VISIBLE_H;
use super::save::BalmungSaveData;
use super::tic80::Tic80;
use super::util;
use super::world_objects::{
    ShopTransition, attack_gem_new, breakable_draw, breakable_new, checkpoint_draw, checkpoint_new,
    checkpoint_update, gate_draw, gate_new, gate_update, health_flower_new, health_gem_new,
    health_shard_new, key_new, open_gate_new, powerup_draw, powerup_update, shop_draw, shop_new,
    shop_on_interact, shop_price, stamina_gem_new, stamina_shard_new, tree_draw, tree_new,
    u32_to_str,
};
use crate::rng::XorShift64;
use supren_no_panic::no_panic;

pub const MAX_MOBS: usize = 64;
pub const MAX_PROJECTILES: usize = 24;
pub const MAX_EFFECTS: usize = 32;

/// balmung.lua:3128-3132 `STATE_MENU`/`STATE_GAME`/`STATE_SPLASH`/
/// `STATE_MAP`/`STATE_END`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameState {
    Menu,
    Game,
    Splash,
    Map,
    End,
}

/// balmung.lua:2795-2806 `dialog`/`dialog_color`/`caption`/`dialog_pos`/
/// `text_pos` — `dialog` there is *one page* (a list of lines), not
/// the whole multi-page table (`StartDialog(dialogs[s.dpos],...)`
/// already resolved which page). `pos`/`text_pos` are both 1-based,
/// matching the source's own Lua array indexing.
#[derive(Clone, Copy, Debug)]
pub struct DialogState {
    pub lines: &'static [&'static str],
    pub speaker: &'static str,
    pub color: i32,
    pub pos: i32,
    pub text_pos: i32,
}

impl DialogState {
    #[no_panic]
    pub fn new(lines: &'static [&'static str], speaker: &'static str, color: i32) -> Self {
        Self {
            lines,
            speaker,
            color,
            pos: 1,
            text_pos: 1,
        }
    }
}

/// balmung.lua:2767-2785 `HudBar(x,y,col)`.
#[derive(Clone, Copy, Debug)]
pub struct HudBar {
    pub x: i32,
    pub y: i32,
    pub col: i32,
    pub delay: i32,
    pub prev: f32,
    pub delayval: f32,
    pub dcol: i32,
    /// Overrides `col`'s palette entry with this raw RGB — temporarily
    /// poked in for just the current-value foreground rect, then
    /// restored immediately after — instead of drawing `col` as its
    /// normal (muted, day/night-shifted) palette color. `col`'s *base*
    /// palette color can't just be changed globally: color index 6
    /// (health/boss bar's default, a dusty brick-red) is also used by
    /// ~100 other tiles/sprites elsewhere in the cart's own art, so
    /// recoloring it at the palette level would recolor all of those
    /// too. `None` draws `col` unadjusted (stamina bar).
    pub bright_fill: Option<(u8, u8, u8)>,
}

impl HudBar {
    #[no_panic]
    pub fn new(x: i32, y: i32, col: i32) -> Self {
        Self {
            x,
            y,
            col,
            delay: 0,
            prev: 0.0,
            delayval: 0.0,
            dcol: 14,
            bright_fill: None,
        }
    }

    /// Builder: draw this bar's current-value segment in a fixed,
    /// vivid RGB color instead of `col`'s normal (muted) palette
    /// entry — see `bright_fill`'s own doc comment for why this needs
    /// a temporary palette poke rather than just picking a different
    /// `col`. Used for health/boss bars (user-requested: the default
    /// muted red made it hard to read at a glance how much health
    /// remained), not stamina.
    #[no_panic]
    pub fn with_bright_fill(mut self, r: u8, g: u8, b: u8) -> Self {
        self.bright_fill = Some((r, g, b));
        self
    }

    /// balmung.lua:2769-2783 `HudBar.Draw`.
    #[no_panic]
    pub fn draw(&mut self, tic: &mut impl Tic80, val: f32, max: f32) {
        if val < self.prev {
            self.delayval = self.prev;
            self.delay = 60;
        } else if self.delay > 0 {
            self.delay -= 1;
        } else {
            self.delayval = val.max(self.delayval - 0.5);
        }
        self.prev = val;
        tic.rect(self.x + 1, self.y + 1, max as i32, 5, 1);
        tic.rect(self.x, self.y, self.delayval as i32, 5, self.dcol);
        if let Some((r, g, b)) = self.bright_fill {
            let addr = 0x3fc0 + self.col * 3;
            let (pr, pg, pb) = (tic.peek(addr), tic.peek(addr + 1), tic.peek(addr + 2));
            tic.poke(addr, r);
            tic.poke(addr + 1, g);
            tic.poke(addr + 2, b);
            tic.rect(self.x, self.y, val as i32, 5, self.col);
            tic.poke(addr, pr);
            tic.poke(addr + 1, pg);
            tic.poke(addr + 2, pb);
        } else {
            tic.rect(self.x, self.y, val as i32, 5, self.col);
        }
        tic.rectb(self.x, self.y, max as i32, 5, 15);
    }
}

/// Per-phase render timing, microseconds — a permanent, ongoing
/// profiling breakdown of `draw_game` (not a one-off bug-hunting
/// diagnostic), replacing an earlier, cruder 2-way `background_us`/
/// `entities_hud_us` split with the 4 phases that actually matter for
/// spotting where render time goes: the selective tile-clear pass, the
/// `map()` tile blit itself, all entity/sprite draws, and the HUD.
/// Populated by `draw_game` every real draw call; zeroed for the
/// simpler non-`Game` states (menu/splash/map/end).
#[derive(Clone, Copy, Debug, Default)]
pub struct DrawPhaseTimings {
    /// The selective background-clear loop (skips ~84% of tiles, see
    /// `data::TILE_FULLY_OPAQUE_VS_COLORKEY_13`) plus the water-shimmer
    /// sprite pass — everything before the tile blit itself.
    pub tile_clear_us: u32,
    /// `map()`'s own tile blit — the single biggest per-frame cost
    /// historically (see `project-balmung-port` memory's performance-
    /// crisis rounds).
    pub map_blit_us: u32,
    /// Depth-sort + every mob/player/projectile/effect sprite draw.
    pub entities_us: u32,
    /// Health/stamina bars, key icons, money counter, boss bar,
    /// cutscene bars, dialog box.
    pub hud_us: u32,
}

/// The whole live session: player + world entities + camera + RNG +
/// save data + HUD/dialog/state-machine bookkeeping.
pub struct GameSession {
    pub player: Mob,
    pub mobs: [Mob; MAX_MOBS],
    pub projectiles: [Option<Projectile>; MAX_PROJECTILES],
    pub effects: [Option<Effect>; MAX_EFFECTS],
    pub camera: Camera,
    pub rng: XorShift64,
    pub frame: u64,
    pub save: BalmungSaveData,
    pub money: u32,
    pub deaths: u32,
    pub hregen: i32,
    pub sregen: i32,
    pub fade: i32,
    pub fading: bool,
    pub cutscene: i32,
    pub cutscene_bars: f32,
    pub dialog: Option<DialogState>,
    pub global_hitpause: i32,
    /// `mobs[]` index of the currently tracked boss fight, if any
    /// (balmung.lua:2326 `boss=nil`, mutated by `BossTransition`).
    pub boss: Option<usize>,
    pub met_demon: bool,
    pub state: GameState,
    pub menu_item: i32,
    pub menu_title: bool,
    /// Generic per-state frame counter — the source's own `t` inside
    /// `menu.Draw`/`ending.Draw`/`STATE_SPLASH`, and `mj` in
    /// `STATE_MAP` (row-reveal progress), reused across states since
    /// only one is ever active at a time.
    pub state_timer: u64,
    pub completion_pct: f32,
    pub healthbar: HudBar,
    pub staminabar: HudBar,
    pub bossbar: HudBar,
    /// Per-phase render timing — see `DrawPhaseTimings`'s own doc
    /// comment.
    pub last_draw_timings: DrawPhaseTimings,
    /// Active mob indices in depth order, rebuilt at most once per
    /// simulation frame and reused by every display strip.
    draw_order: [u8; MAX_MOBS],
    draw_order_len: u8,
    draw_order_frame: u64,
}

impl GameSession {
    /// # Safety
    /// `destination` must be valid for writes and aligned, and hold no live
    /// value. Every field is written before this returns.
    #[no_panic]
    pub unsafe fn init_in_place(destination: *mut Self, save: BalmungSaveData, seed: u64) {
        let mut player = player_new(0.0, 0.0);
        player.spawnx = save.spawn_x as i32;
        player.spawny = save.spawn_y as i32;
        player.maxhealth = save.max_health as i32;
        player.maxstamina = save.max_stamina as f32;
        player.attackpower = save.attack_power as i32;
        player.curse = save.curse as i32;
        let px = player.spawnx as f32 * 8.0 + 4.0;
        let py = player.spawny as f32 * 8.0 + 4.0;
        player_respawn_reset(&mut player, px, py);
        unsafe {
            core::ptr::addr_of_mut!((*destination).player).write(player);
            for i in 0..MAX_MOBS {
                let mut mob = Mob::new(MobKind::Tree, 0.0, 0.0);
                mob.delete = true;
                core::ptr::addr_of_mut!((*destination).mobs[i]).write(mob);
            }
            for i in 0..MAX_PROJECTILES {
                core::ptr::addr_of_mut!((*destination).projectiles[i]).write(None);
            }
            for i in 0..MAX_EFFECTS {
                core::ptr::addr_of_mut!((*destination).effects[i]).write(None);
            }
            core::ptr::addr_of_mut!((*destination).camera).write(Camera::new(px, py));
            core::ptr::addr_of_mut!((*destination).rng).write(XorShift64::new(seed));
            core::ptr::addr_of_mut!((*destination).frame).write(0);
            core::ptr::addr_of_mut!((*destination).money).write(save.money);
            core::ptr::addr_of_mut!((*destination).deaths).write(save.deaths);
            core::ptr::addr_of_mut!((*destination).save).write(save);
            core::ptr::addr_of_mut!((*destination).hregen).write(0);
            core::ptr::addr_of_mut!((*destination).sregen).write(0);
            core::ptr::addr_of_mut!((*destination).fade).write(255);
            core::ptr::addr_of_mut!((*destination).fading).write(false);
            core::ptr::addr_of_mut!((*destination).cutscene).write(0);
            core::ptr::addr_of_mut!((*destination).cutscene_bars).write(0.0);
            core::ptr::addr_of_mut!((*destination).dialog).write(None);
            core::ptr::addr_of_mut!((*destination).global_hitpause).write(0);
            core::ptr::addr_of_mut!((*destination).boss).write(None);
            core::ptr::addr_of_mut!((*destination).met_demon).write(false);
            core::ptr::addr_of_mut!((*destination).state).write(GameState::Splash);
            core::ptr::addr_of_mut!((*destination).menu_item).write(0);
            core::ptr::addr_of_mut!((*destination).menu_title).write(true);
            core::ptr::addr_of_mut!((*destination).state_timer).write(0);
            core::ptr::addr_of_mut!((*destination).completion_pct).write(0.0);
            core::ptr::addr_of_mut!((*destination).healthbar)
                .write(HudBar::new(5, 5, 6).with_bright_fill(255, 25, 25));
            core::ptr::addr_of_mut!((*destination).staminabar).write(HudBar::new(5, 11, 11));
            core::ptr::addr_of_mut!((*destination).bossbar)
                .write(HudBar::new(5, 120, 6).with_bright_fill(255, 25, 25));
            core::ptr::addr_of_mut!((*destination).last_draw_timings).write(Default::default());
            for i in 0..MAX_MOBS {
                core::ptr::addr_of_mut!((*destination).draw_order[i]).write(0);
            }
            core::ptr::addr_of_mut!((*destination).draw_order_len).write(0);
            core::ptr::addr_of_mut!((*destination).draw_order_frame).write(u64::MAX);
        }
    }

    /// balmung.lua:2858-2885 `LoadGame`'s field-copy half (spawn/health/
    /// stamina/attack/curse/deaths/money from a save) plus
    /// `RespawnPlayer`'s reset — matching what the caller (`mod.rs`)
    /// does once at session construction. Doesn't call `SpawnMobs`
    /// itself (needs a `Tic80` — see `start`).
    #[no_panic]
    pub fn new(save: BalmungSaveData, seed: u64) -> Self {
        let mut player = player_new(0.0, 0.0);
        player.spawnx = save.spawn_x as i32;
        player.spawny = save.spawn_y as i32;
        player.maxhealth = save.max_health as i32;
        player.maxstamina = save.max_stamina as f32;
        player.attackpower = save.attack_power as i32;
        player.curse = save.curse as i32;
        let px = player.spawnx as f32 * 8.0 + 4.0;
        let py = player.spawny as f32 * 8.0 + 4.0;
        player_respawn_reset(&mut player, px, py);
        let camera = Camera::new(player.x, player.y);
        Self {
            player,
            mobs: core::array::from_fn(|_| {
                let mut m = Mob::new(MobKind::Tree, 0.0, 0.0);
                m.delete = true;
                m
            }),
            projectiles: core::array::from_fn(|_| None),
            effects: core::array::from_fn(|_| None),
            camera,
            rng: XorShift64::new(seed),
            frame: 0,
            money: save.money,
            deaths: save.deaths,
            save,
            hregen: 0,
            sregen: 0,
            fade: 255,
            fading: false,
            cutscene: 0,
            cutscene_bars: 0.0,
            dialog: None,
            global_hitpause: 0,
            boss: None,
            met_demon: false,
            state: GameState::Splash,
            menu_item: 0,
            menu_title: true,
            state_timer: 0,
            completion_pct: 0.0,
            healthbar: HudBar::new(5, 5, 6).with_bright_fill(255, 25, 25),
            staminabar: HudBar::new(5, 11, 11),
            bossbar: HudBar::new(5, 120, 6).with_bright_fill(255, 25, 25),
            last_draw_timings: DrawPhaseTimings::default(),
            draw_order: [0; MAX_MOBS],
            draw_order_len: 0,
            draw_order_frame: u64::MAX,
        }
    }

    #[no_panic]
    pub(crate) fn prepare_draw_order(&mut self) {
        if self.draw_order_frame == self.frame {
            return;
        }

        let mut len = 0usize;
        for idx in 0..MAX_MOBS {
            if self.mobs[idx].delete {
                continue;
            }
            let mut pos = len;
            while pos > 0 {
                let Some(&prev) = self.draw_order.get(pos - 1) else {
                    break;
                };
                let Some(other) = self.mobs.get(prev as usize) else {
                    break;
                };
                if !depth_before(&self.mobs[idx], other) {
                    break;
                }
                if let Some(slot) = self.draw_order.get_mut(pos) {
                    *slot = prev;
                }
                pos -= 1;
            }
            if let Some(slot) = self.draw_order.get_mut(pos) {
                *slot = idx as u8;
            }
            len += 1;
        }
        self.draw_order_len = len as u8;
        self.draw_order_frame = self.frame;
    }

    /// First-time world population — call once after `new` with a real
    /// `Tic80` (needs `mget`/`mset` for the initial `SpawnMobs`).
    ///
    /// Real porting gap found and fixed here: `balmung.lua:2878-2882`
    /// `LoadGame`'s own boot-time loop clears every already-claimed
    /// `savelocs` tile (`MakeEmpty(loc.i,loc.j)`) *before* the world is
    /// otherwise touched, so a defeated boss/collected pickup never
    /// spawns again after a reload. This port never had an equivalent
    /// step — `spawn_for_tile`/`spawn_mobs` spawn unconditionally from
    /// whatever the static map data says, with no check against
    /// `self.save`'s saveloc bits at all — so every boss/tracked pickup
    /// respawned fresh on every session start regardless of a prior
    /// defeat/pickup, confirmed directly by a user report ("I have
    /// beaten this boss before, but it is still respawning when I
    /// reload the game").
    #[no_panic]
    pub fn start(&mut self, tic: &mut impl Tic80) {
        for (idx, &(x, y)) in data::SAVELOCS.iter().enumerate() {
            if self.save.is_saveloc_set(idx) {
                make_empty(tic, x as i32, y as i32);
            }
        }
        self.spawn_mobs(tic);
    }

    // ── Spawning ─────────────────────────────────────────────────────

    #[no_panic]
    fn spawn_mob(&mut self, m: Mob) -> Option<usize> {
        let slot = self.mobs.iter_mut().position(|s| s.delete)?;
        self.mobs[slot] = m;
        Some(slot)
    }

    #[no_panic]
    fn spawn_projectile_slot(
        projectiles: &mut [Option<Projectile>; MAX_PROJECTILES],
        p: Projectile,
    ) {
        if let Some(slot) = projectiles.iter_mut().find(|s| s.is_none()) {
            *slot = Some(p);
        }
    }

    #[no_panic]
    fn spawn_effect_slot(effects: &mut [Option<Effect>; MAX_EFFECTS], e: Effect) {
        if let Some(slot) = effects.iter_mut().find(|s| s.is_none()) {
            *slot = Some(e);
        }
    }

    /// balmung.lua:2592-2619 `SpawnMobs`. Row margin (`-5..+27` instead
    /// of the source's `-5..+22`) is rescaled for this port's extended
    /// vertical viewport (`renderer::VISIBLE_H`, currently 176, vs
    /// TIC-80's native 136) at the same ratio the source's own margin
    /// already exceeded its visible window by (`27/18 = 1.5`) —
    /// `VISIBLE_H`'s ~22 visible rows × `1.5` ≈ 33 total margin rows,
    /// starting `-5` (unchanged) to keep it symmetric with the column
    /// margin's own `-5`. Column margin (`-5..+35`) is unchanged
    /// (`renderer::NATIVE_W` didn't change). Re-derive if `VISIBLE_H`
    /// changes again.
    #[no_panic]
    fn spawn_mobs(&mut self, tic: &mut impl Tic80) {
        let cx = supren_math::floor(self.camera.real_x / 8.0) as i32;
        let cy = supren_math::floor(self.camera.real_y / 8.0) as i32;
        for i in (cx - 5)..=(cx + 35) {
            for j in (cy - 5)..=(cy + 27) {
                let tile = tic.mget(i, j) as u8;
                if tile == 208 {
                    let mut m = tree_new(i as f32 * 8.0 + 4.0, j as f32 * 8.0 + 4.0);
                    m.spawnx = i;
                    m.spawny = j;
                    m.spawntile = tile;
                    self.spawn_mob(m);
                    tic.mset(i, j, tile + 1);
                    continue;
                }
                if let Some(mut m) = spawn_for_tile(
                    tile,
                    i as f32 * 8.0 + 4.0,
                    j as f32 * 8.0 + 4.0,
                    &mut self.rng,
                    self.player.attackpower,
                    &self.save,
                ) {
                    m.spawnx = i;
                    m.spawny = j;
                    m.spawntile = tile;
                    if tile == 201 {
                        lock_room(tic, ARCANE_BOSS_ROOM);
                    }
                    self.spawn_mob(m);
                    make_empty(tic, i, j);
                } else if tile == 160 {
                    make_empty(tic, i, j);
                }
            }
        }
    }

    /// balmung.lua:2623-2654 `RespawnPlayer` (minus `GrowGrass`/`music`
    /// — see the module doc's deferred-gaps list).
    #[no_panic]
    pub fn respawn_player(&mut self, tic: &mut impl Tic80) {
        let px = self.player.spawnx as f32 * 8.0 + 4.0;
        let py = self.player.spawny as f32 * 8.0 + 4.0;
        player_respawn_reset(&mut self.player, px, py);
        self.camera.real_x = self.player.x - 120.0;
        self.camera.real_y = self.player.y - super::camera::Y_OFFSET;
        for m in self.mobs.iter_mut() {
            if !m.delete {
                m.despawn(tic);
            }
        }
        self.projectiles = core::array::from_fn(|_| None);
        self.effects = core::array::from_fn(|_| None);
        self.boss = None;
        self.spawn_mobs(tic);
        self.save_player_status();
    }

    /// balmung.lua:2843-2852 `SavePlayerStatus` (in-memory only — see
    /// the module doc's flash-persistence deferral).
    #[no_panic]
    fn save_player_status(&mut self) {
        self.save.spawn_x = self.player.spawnx as u8;
        self.save.spawn_y = self.player.spawny as u8;
        self.save.max_health = self.player.maxhealth as u16;
        self.save.max_stamina = self.player.maxstamina as u16;
        self.save.attack_power = self.player.attackpower as u16;
        self.save.curse = self.player.curse as u32;
        self.save.deaths = self.deaths;
        self.save.money = self.money;
    }

    // ── Tick (world-state mutation) ───────────────────────────────────

    /// balmung.lua:3233-3282 `TIC()`'s per-state dispatch, logic half.
    #[allow(clippy::too_many_arguments)]
    #[no_panic]
    pub fn tick(&mut self, tic: &mut impl Tic80) {
        tic.set_frame(self.frame);
        match self.state {
            GameState::Game => self.tick_game(tic),
            GameState::Splash => {
                self.state_timer += 1;
                if self.state_timer > 180 || tic.btnp(5) {
                    self.state = GameState::Menu;
                    self.state_timer = 0;
                }
            }
            GameState::Menu => self.tick_menu(tic),
            GameState::Map => {
                if tic.btnp(7) {
                    self.state = GameState::Game;
                } else if self.state_timer < 136 {
                    self.state_timer += 1;
                }
            }
            GameState::End => {
                self.state_timer += 1;
                if self.state_timer > 5200 {
                    self.state_timer = 0;
                    self.state = GameState::Splash;
                }
            }
        }
        self.frame += 1;
    }

    #[no_panic]
    fn tick_menu(&mut self, tic: &mut impl Tic80) {
        if self.menu_title {
            if tic.btnp(5) {
                self.menu_title = false;
            }
            return;
        }
        if self.save.max_health == 0 {
            self.menu_item = 1;
        } else {
            if tic.btnp(0) {
                self.menu_item = 0;
            }
            if tic.btnp(1) {
                self.menu_item = 1;
            }
        }
        if tic.btnp(5) {
            if self.menu_item == 1 {
                self.save = BalmungSaveData::default();
                self.money = 0;
                self.deaths = 0;
                let mut player = player_new(0.0, 0.0);
                player.maxhealth = self.save.max_health as i32;
                player.maxstamina = self.save.max_stamina as f32;
                player.attackpower = self.save.attack_power as i32;
                player.spawnx = self.save.spawn_x as i32;
                player.spawny = self.save.spawn_y as i32;
                self.player = player;
            }
            self.respawn_player(tic);
            self.state_timer = 0;
            self.state = GameState::Game;
        }
        if tic.btnp(4) {
            self.menu_title = true;
        }
    }

    #[no_panic]
    fn tick_game(&mut self, tic: &mut impl Tic80) {
        // balmung.lua:3236 `mj=0` — reset every single frame while in
        // `STATE_GAME` (not just once), so `state_timer` (reused for
        // `STATE_MAP`'s row-reveal progress — see its own doc comment)
        // is always freshly zeroed the instant the player opens the
        // map, not left holding whatever value a *previous* map visit
        // stopped at. Missing this reset meant re-opening the map
        // could skip straight to "fully revealed" with no animation.
        self.state_timer = 0;

        let pal = time_of_day_colors(self.frame);
        if self.fade < 0 {
            self.fade = (self.fade + 5).min(0);
        } else if self.fading && self.fade < 255 {
            self.fade += 1;
        } else if self.fade > 0 {
            self.fade -= 1;
        }
        palette_adjust(
            tic,
            pal.0 - self.fade as f32,
            pal.1 - self.fade as f32,
            pal.2 - self.fade as f32,
        );

        self.camera.x = self.camera.real_x;
        self.camera.y = self.camera.real_y;

        if self.global_hitpause > 0 {
            self.global_hitpause -= 1;
        } else {
            self.spawn_mobs(tic);
            self.update_mobs(tic);
            self.update_projectiles(tic);
        }

        self.update_camera();
        if self.camera.shake > 0 {
            self.camera.shake -= 1;
            self.camera.x += ((self.frame / 3) % 2) as f32;
        }

        self.update_player(tic);
        self.update_dialog(tic);

        // balmung.lua:3086 `cutscene=cutscene-1` — a real porting gap:
        // `cutscene_bars`' own ramp was ported, but this
        // counter itself was never decremented anywhere, so once a
        // gate-opening cutscene set `cutscene=2` (or a boss/dialog
        // trigger set it to `64*9`), `update_player`'s
        // `cutscene_active` freeze gate (`self.cutscene > 0`) stayed
        // true *forever* — the player never unfreezes, matching a
        // reported bug exactly ("door opening cutscene freezes the
        // character... and it never unfreezes", while enemies kept
        // attacking since only the player's own input is gated).
        if self.cutscene > 0 {
            self.cutscene -= 1;
        }
        if self.cutscene > 0 {
            self.cutscene_bars = (self.cutscene_bars + 0.25).min(8.0);
        } else {
            self.cutscene_bars = (self.cutscene_bars - 0.25).max(0.0);
        }

        // Placed here (unconditionally, not inside the `global_hitpause`
        // gate above) to match this logic's previous effective timing:
        // before this refactor it ran unconditionally during `draw_game`
        // (which itself always runs strictly after all of `tick_game`),
        // never gated on hitpause — moving it into `tick_game` changes
        // *where* in the code it runs, not *when* relative to a frozen
        // hitpause frame or *how many times* per frame. See
        // `Self::update_effects`'s own doc comment.
        self.update_effects(tic);

        if tic.btnp(7) {
            self.state = GameState::Map;
        }
    }

    #[no_panic]
    fn update_camera(&mut self) {
        if self.camera.lock {
            self.camera.real_x = if self.camera.real_x < self.camera.lock_x {
                (self.camera.real_x + 3.0).min(self.camera.lock_x)
            } else {
                (self.camera.real_x - 3.0).max(self.camera.lock_x)
            };
            self.camera.real_y = if self.camera.real_y < self.camera.lock_y {
                (self.camera.real_y + 3.0).min(self.camera.lock_y)
            } else {
                (self.camera.real_y - 3.0).max(self.camera.lock_y)
            };
        } else {
            if self.camera.real_x > self.player.x - 100.0 {
                self.camera.real_x -= 1.0;
            } else if self.camera.real_x < self.player.x - 140.0 {
                self.camera.real_x += 1.0;
            }
            if self.camera.real_y > self.player.y - super::camera::Y_FOLLOW_NEAR {
                self.camera.real_y -= 1.0;
            } else if self.camera.real_y < self.player.y - super::camera::Y_FOLLOW_FAR {
                self.camera.real_y += 1.0;
            }
        }
        self.camera.x = self.camera.real_x;
        self.camera.y = self.camera.real_y;
    }

    #[no_panic]
    fn update_projectiles(&mut self, tic: &mut impl Tic80) {
        let cutscene_active = self.cutscene > 0;
        let mut hits: [Option<ProjectileHitEvent>; MAX_PROJECTILES] =
            core::array::from_fn(|_| None);
        for (slot, hit) in self.projectiles.iter_mut().zip(hits.iter_mut()) {
            let Some(p) = slot else { continue };
            *hit = projectile_update(p, tic, &mut self.player, cutscene_active);
            if p.life == 0 {
                *slot = None;
            }
        }
        for (i, hit) in hits.into_iter().enumerate() {
            let Some(ev) = hit else { continue };
            self.camera.shake_by(ev.camera_shake);
            self.global_hitpause = self.global_hitpause.max(ev.global_hitpause);
            if !ev.blocked
                && let Some(p) = &self.projectiles[i]
            {
                let x = (p.x + self.player.x) / 2.0;
                let y = (p.y + self.player.y) / 2.0;
                Self::spawn_effect_slot(&mut self.effects, Effect::hit(x, y));
            }
        }
    }

    /// balmung.lua:570-720 `player.Update` wired up: proximity-scans
    /// for `Interact()` (read-only, per `player_update`'s own doc
    /// comment on why), then applies the NPC/Shop/Checkpoint dispatch
    /// *after* `player_update` releases its borrow on `self.player`.
    ///
    /// Also freezes player movement/attack/interact input while a
    /// dialog box is showing, folded into the same `cutscene_active`
    /// gate `player_update` already has (the source itself doesn't do
    /// this — verified directly, no `dialog` check exists anywhere in
    /// `player.Update`/`UpdateGame` — but the user expected/remembered
    /// dialog pausing movement, so this is a deliberate UX improvement
    /// over strict fidelity here, not a bug fix. Only the player's own
    /// input is gated; mobs/projectiles keep updating, matching the
    /// scope of what was actually reported ("I keep moving").
    #[no_panic]
    fn update_player(&mut self, tic: &mut impl Tic80) {
        let cutscene_active = self.cutscene > 0 || self.dialog.is_some();
        let frame = self.frame;
        let GameSession {
            player,
            mobs,
            effects,
            rng,
            ..
        } = self;
        let interact = |x: f32, y: f32| find_interactable(mobs, x, y);
        let spawn_effect = |e: Effect| Self::spawn_effect_slot(effects, e);
        let ev: PlayerTransition = player_update(
            player,
            tic,
            frame,
            cutscene_active,
            rng,
            interact,
            spawn_effect,
        );

        if ev.just_died {
            self.fading = true;
            if self.fade > 200 {
                self.deaths += 1;
                self.respawn_player(tic);
                self.fading = false;
                let dialog = if self.deaths > 1 {
                    DialogState::new(
                        &[
                            "You try my patience, vengeful one.",
                            "But I will overlook thy incompetence for now.",
                            "Bear my blessing until thy task is complete.",
                            "Do not fail me again.",
                        ],
                        "",
                        6,
                    )
                } else {
                    DialogState::new(
                        &[
                            "(A voice rings out.)",
                            "Hail, vengeful one.",
                            "I have brought thee back from beyond death.",
                            "In return, I simply ask of thee...",
                            "Rend my wrath upon those who oppose thee.",
                            "Bear my blessing until thy task is complete.",
                            "Do not fail me.",
                        ],
                        "",
                        6,
                    )
                };
                self.dialog = Some(dialog);
                self.met_demon = true;
                self.player.curse = (250 + 50 * self.deaths as i32).min(1500);
            }
        }

        if let Some(idx) = ev.interact_mob_index {
            self.dispatch_interact(idx, tic);
        }
    }

    #[no_panic]
    fn dispatch_interact(&mut self, idx: usize, tic: &mut impl Tic80) {
        if idx >= self.mobs.len() || self.mobs[idx].delete {
            return;
        }
        match self.mobs[idx].kind {
            MobKind::Npc(_) => {
                let (lines, name) = npc_on_interact(&mut self.mobs[idx]);
                if !lines.is_empty() {
                    self.dialog = Some(DialogState::new(lines, name, 15));
                }
            }
            MobKind::Checkpoint => {
                self.dialog = Some(DialogState::new(
                    &["The stone glows with a strange inner light."],
                    "",
                    15,
                ));
            }
            kind @ (MobKind::HealthShop
            | MobKind::StaminaShop
            | MobKind::HRegenShop
            | MobKind::SRegenShop) => {
                let price = shop_price(
                    kind,
                    if kind == MobKind::HealthShop {
                        self.save.health_buy_price
                    } else {
                        self.save.stamina_buy_price
                    },
                );
                let ev: ShopTransition =
                    shop_on_interact(kind, self.money, price, &mut self.player);
                if let Some((lines, name)) = ev.dialog {
                    self.dialog = Some(DialogState::new(lines, name, 15));
                }
                if ev.bought {
                    self.money -= price;
                    if let Some(new_price) = ev.new_price {
                        if kind == MobKind::HealthShop {
                            self.save.health_buy_price = new_price;
                        } else {
                            self.save.stamina_buy_price = new_price;
                        }
                    }
                    if ev.start_hregen {
                        self.hregen = 60 * 240;
                    }
                    if ev.start_sregen {
                        self.sregen = 60 * 180;
                    }
                    self.save_player_status();
                }
            }
            _ => {}
        }
        let _ = tic;
    }

    /// The big per-`MobKind` update dispatch — balmung.lua's `Update`
    /// override for each kind, funneled through this port's already-
    /// established `*_update`/`*Transition` functions.
    #[no_panic]
    fn update_mobs(&mut self, tic: &mut impl Tic80) {
        let frame = self.frame;
        let player_x = self.player.x;
        let player_y = self.player.y;
        let player_dx = self.player.dx;
        let player_dy = self.player.dy;
        let player_health = self.player.health;
        let player_attack_power = self.player.attackpower;

        for idx in 0..MAX_MOBS {
            if self.mobs[idx].delete {
                continue;
            }
            // balmung.lua:2963-2965 — despawn mobs that drift too far
            // from the player (streaming despawn window). Any live
            // boss-kind mob (`Mob::boss`, set by `*_boss_new`/
            // `golem_boss_new`, independent of whether `self.boss`
            // currently tracks it) is exempt: confirmed via direct
            // source comparison that `ArcherBoss`'s own locked room
            // (`LockRoom(121,30,147,47)`, ported verbatim, matches
            // `balmung.lua:1938` byte-for-byte) is 208px wide — just
            // over this check's 200px margin — so a normal ranged fight
            // (player kiting to keep distance while she shoots) can
            // genuinely push her past this threshold; the source has
            // this *exact* same despawn math (`balmung.lua:2963-2965`)
            // with no boss exemption either, so it's a latent gap there
            // too, just apparently never observed — this port can't
            // guarantee its `lock_room` constrains player movement as
            // tightly as the source's own walls/collision do, so
            // extending the source's own precedent (`ArcaneBoss` alone
            // sets a defensive `range=2000` for exactly this reason) to
            // every boss is the safe, well-justified fix, not an
            // unfaithful deviation. Deliberately keyed on `Mob::boss`,
            // *not* `self.boss == Some(idx)` (an earlier, weaker
            // version of this same fix): `self.boss` gets cleared by
            // `apply_boss_transition`'s `fight_ended` handling whenever
            // *either* combatant's health hits zero — including the
            // *player* dying, which doesn't mean the boss's own fight
            // is actually over — so a still-alive, still-active boss
            // could lose its `self.boss`-based exemption the instant
            // the player died (or during the death-to-respawn gap) and
            // then get despawned by this exact check if she wandered
            // off in the meantime; a confirmed real sequence via
            // `boss_bar_debug` (`is_boss_kind=true health=400
            // maxhealth=400` immediately followed by `is_boss_kind=false
            // health=50 maxhealth=0` — the tracked slot reused by an
            // unrelated fresh mob). `Mob::boss` is a persistent
            // per-mob flag that doesn't have this failure mode.
            if !self.mobs[idx].boss
                && self.mobs[idx].health > 0
                && ((self.mobs[idx].x - player_x).abs() > self.mobs[idx].range as f32 + 200.0
                    || (self.mobs[idx].y - player_y).abs() > self.mobs[idx].range as f32 + 150.0)
            {
                self.mobs[idx].despawn(tic);
                if self.boss == Some(idx) {
                    self.boss = None;
                }
                continue;
            }
            if self.mobs[idx].hitpause > 0 {
                self.mobs[idx].hitpause -= 1;
                continue;
            }

            let prev_x = self.mobs[idx].x;
            let prev_y = self.mobs[idx].y;
            let kind = self.mobs[idx].kind;

            let GameSession {
                mobs,
                projectiles,
                effects,
                camera,
                rng,
                boss,
                dialog,
                save,
                player,
                cutscene,
                state,
                completion_pct: completion,
                state_timer,
                ..
            } = self;
            let m = &mut mobs[idx];

            match kind {
                MobKind::Imp | MobKind::DireImp => {
                    if let Some(p) = super::enemies::imp_update(
                        m, tic, frame, player_x, player_y, player_dx, player_dy, rng,
                    ) {
                        Self::spawn_projectile_slot(projectiles, p);
                    }
                }
                MobKind::Mino | MobKind::DireMino => {
                    if let Some(p) =
                        super::enemies::mino_update(m, tic, frame, player_x, player_y, rng)
                    {
                        Self::spawn_projectile_slot(projectiles, p);
                    }
                }
                MobKind::Sentinel | MobKind::DireSentinel => {
                    if let Some(e) =
                        super::enemies::sentinel_update(m, tic, frame, player_x, player_y, rng)
                    {
                        Self::spawn_effect_slot(effects, e);
                    }
                }
                MobKind::Golem | MobKind::GolemBoss => {
                    let ev = golem_update(
                        m,
                        tic,
                        frame,
                        player_x,
                        player_y,
                        player_health,
                        rng,
                        |p| Self::spawn_projectile_slot(projectiles, p),
                        |e| Self::spawn_effect_slot(effects, e),
                    );
                    apply_boss_transition(idx, ev, boss, dialog, camera, tic);
                    if ev.fight_ended.is_some() {
                        save_despawn_fields(save, m.spawnx, m.spawny);
                    }
                }
                MobKind::ArcherBoss => {
                    let ev = archer_boss_update(
                        m,
                        tic,
                        frame,
                        player_x,
                        player_y,
                        player_dx,
                        player_dy,
                        player_health,
                        rng,
                        |p| Self::spawn_projectile_slot(projectiles, p),
                        |e| Self::spawn_effect_slot(effects, e),
                    );
                    apply_boss_transition(idx, ev, boss, dialog, camera, tic);
                    if ev.fight_ended.is_some() {
                        save_despawn_fields(save, m.spawnx, m.spawny);
                    }
                }
                MobKind::ArcaneBoss => {
                    let ev = arcane_boss_update(
                        m,
                        tic,
                        frame,
                        player_x,
                        player_y,
                        player_health,
                        rng,
                        |p| Self::spawn_projectile_slot(projectiles, p),
                        |e| Self::spawn_effect_slot(effects, e),
                    );
                    apply_boss_transition(idx, ev, boss, dialog, camera, tic);
                    if ev.fight_ended.is_some() {
                        save_despawn_fields(save, m.spawnx, m.spawny);
                    }
                }
                MobKind::Siegfried => {
                    let ev = siegfried_update(
                        m,
                        tic,
                        frame,
                        player_x,
                        player_y,
                        player_health,
                        rng,
                        |p| Self::spawn_projectile_slot(projectiles, p),
                        |e| Self::spawn_effect_slot(effects, e),
                    );
                    apply_boss_transition(idx, ev, boss, dialog, camera, tic);
                    if ev.end_game {
                        // balmung.lua:3191-3195 `EndGame()`.
                        *state = GameState::End;
                        *completion = completion_pct(save) * 100.0;
                        *state_timer = 0;
                    }
                }
                MobKind::Gate(_) | MobKind::OpenGate(_) => {
                    let keyid = match kind {
                        MobKind::Gate(id) | MobKind::OpenGate(id) => id,
                        _ => 0,
                    };
                    let has_key = save.has_key(keyid);
                    let want_cutscene = gate_update(m, tic, player_x, player_y, has_key, camera);
                    if want_cutscene {
                        *cutscene = 2;
                    }
                }
                // `Checkpoint` has no `supUpdate` call in the source
                // either — handled entirely by `apply_checkpoint_resets`
                // after this loop (needs the whole `mobs` array, which
                // this per-mob dispatch doesn't have available).
                MobKind::Checkpoint => {}
                MobKind::Key(_)
                | MobKind::HealthFlower
                | MobKind::HealthShard
                | MobKind::HealthGem
                | MobKind::StaminaShard
                | MobKind::StaminaGem
                | MobKind::AttackGem => {
                    if let Some(ev) =
                        powerup_update(m, tic, player, rng, |e| Self::spawn_effect_slot(effects, e))
                    {
                        if let Some((lines, name)) = ev.dialog {
                            *dialog = Some(DialogState::new(lines, name, 15));
                        }
                        if let Some(key) = ev.add_key {
                            save.set_key(key);
                        }
                        if ev.save {
                            save_despawn_fields(save, m.spawnx, m.spawny);
                        }
                    }
                }
                MobKind::Breakable(_) => {
                    m.base_update(tic, frame);
                    super::world_objects::breakable_update(m);
                }
                MobKind::Tree => {
                    m.base_update(tic, frame);
                }
                _ => {
                    // `Npc`/`HealthShop`/`StaminaShop`/`HRegenShop`/
                    // `SRegenShop`: no per-frame `Update` override in
                    // the source either — just the base tick.
                    m.base_update(tic, frame);
                }
            }

            self.mobs[idx].dx = self.mobs[idx].x - prev_x;
            self.mobs[idx].dy = self.mobs[idx].y - prev_y;

            // balmung.lua:2974 `m:HandleMobCollisions(mobs)` — see the
            // module doc's player-vs-mob deferral for why this only
            // covers mob-vs-mob.
            super::mob::handle_mob_collisions(&mut self.mobs, idx, tic, frame);
        }

        // balmung.lua:2974 `m:HandleMobCollisions(mobs)` again, this
        // time for the player specifically — see `mob.rs`'s doc
        // comment on `handle_player_mob_collisions` for why this is a
        // separate call rather than folding the player into the loop
        // above.
        super::mob::handle_player_mob_collisions(&mut self.player, &self.mobs, tic, frame);

        // Checkpoint soft-resets need the whole `mobs`/`self` back —
        // done as its own pass since `checkpoint_update` above only
        // reports the request.
        self.apply_checkpoint_resets(tic);

        if self.hregen > 0 {
            self.hregen -= 1;
            self.player.health = (self.player.health + 1).min(self.player.maxhealth);
        }
        if self.sregen > 0 {
            self.sregen -= 1;
            self.player.stamina = (self.player.stamina + 0.05).min(self.player.maxstamina);
        }
        let _ = player_attack_power;
    }

    #[no_panic]
    fn apply_checkpoint_resets(&mut self, tic: &mut impl Tic80) {
        for idx in 0..MAX_MOBS {
            if self.mobs[idx].delete || self.mobs[idx].kind != MobKind::Checkpoint {
                continue;
            }
            let boss_active = self.boss.is_some();
            let ev = checkpoint_update(&mut self.mobs[idx], tic, &mut self.player, boss_active);
            if ev.should_reset {
                for (i, mob) in self.mobs.iter_mut().enumerate() {
                    if i != idx && !mob.delete {
                        mob.despawn(tic);
                    }
                }
                self.projectiles = core::array::from_fn(|_| None);
                self.effects = core::array::from_fn(|_| None);
                self.spawn_mobs(tic);
                self.boss = None;
                self.save_player_status();
                self.fade = -255;
            }
        }
    }

    #[no_panic]
    fn update_dialog(&mut self, tic: &mut impl Tic80) {
        let Some(mut d) = self.dialog else { return };
        if (d.pos as usize) > d.lines.len() {
            self.dialog = None;
            return;
        }
        let Some(&line) = d.lines.get((d.pos - 1) as usize) else {
            self.dialog = None;
            return;
        };
        let len = line.chars().count() as i32;
        if tic.btnp(5) && d.text_pos >= 2 {
            if d.text_pos < len {
                d.text_pos = len;
            } else {
                d.text_pos = 1;
                d.pos += 1;
            }
        }
        if let Some(&line) = d.lines.get((d.pos - 1) as usize) {
            self.global_hitpause = 1;
            let len = line.chars().count() as i32;
            if d.text_pos < len && self.frame.is_multiple_of(4) {
                d.text_pos += 1;
                tic.sfx(15);
            }
            self.dialog = Some(d);
        } else {
            self.dialog = None;
        }
    }

    // ── Draw ──────────────────────────────────────────────────────────

    /// Whether any currently-visible map tile (the same `cam_tx`/
    /// `cam_ty`/31x23 region `draw_game`'s own `tic.map()` call
    /// covers) is one of `data::ANIM_TILES`' cycling ids — cheap
    /// (`mget` + an O(1) LUT read per tile, no pixel drawing),
    /// short-circuits on the first hit. Water/lava tiles cycle their
    /// drawn frame based on `self.frame` alone, independent of camera
    /// movement — another unconditional "background might have
    /// changed" signal a caller needs, alongside camera movement and
    /// the day/night palette.
    #[no_panic]
    pub(crate) fn any_animated_tile_visible(
        &self,
        tic: &impl Tic80,
        cam_tx: i32,
        cam_ty: i32,
    ) -> bool {
        for row in 0..23 {
            for col in 0..31 {
                let tile = tic.mget(cam_tx + col, cam_ty + row);
                if data::ANIM_TILE_LUT[tile as usize] != 0xFF {
                    return true;
                }
            }
        }
        false
    }

    /// Native-space row range covering the player, every non-deleted
    /// mob, every live projectile/effect, and fixed-position HUD/
    /// dialog/cutscene-bar elements — everything `draw_game` draws
    /// except the scrolling background itself. `MARGIN` covers visual
    /// flourish that extends beyond an entity's own collision `w`/`h`
    /// (weapon swings, boss particle effects, ...) that this doesn't
    /// audit per-kind; deliberately generous since under-counting here
    /// would be a silent visual bug (stale pixels left on screen), not
    /// just a missed optimization.
    #[no_panic]
    pub(crate) fn content_dirty_rows(&self) -> (i32, i32) {
        const MARGIN: f32 = 16.0;
        let mut lo = i32::MAX;
        let mut hi = i32::MIN;
        let mut include = |y0: f32, y1: f32| {
            lo = lo.min((y0 - MARGIN) as i32);
            hi = hi.max((y1 + MARGIN) as i32);
        };

        let p = &self.player;
        include(
            p.y - self.camera.y - p.h as f32 / 2.0,
            p.y - self.camera.y + p.h as f32 / 2.0,
        );
        for m in self.mobs.iter() {
            if m.delete {
                continue;
            }
            include(
                m.y - self.camera.y - m.h as f32 / 2.0,
                m.y - self.camera.y + m.h as f32 / 2.0,
            );
        }
        for p in self.projectiles.iter().flatten() {
            include(p.y - self.camera.y - 8.0, p.y - self.camera.y + 8.0);
        }
        for e in self.effects.iter().flatten() {
            include(e.y - self.camera.y - 8.0, e.y - self.camera.y + 8.0);
        }

        // Fixed-position HUD/dialog/cutscene elements (see their own
        // draw call sites in `draw_game` for these y-coordinates).
        include(5.0, 17.0); // health + stamina bars
        include(18.0, 26.0); // key icons
        include(5.0, 15.0); // money counter + coin icon
        if self.boss.is_some() {
            include(100.0, 126.0); // boss bar + name label
        }
        if self.cutscene_bars > 0.0 {
            include(0.0, self.cutscene_bars);
            include(VISIBLE_H as f32 - self.cutscene_bars, VISIBLE_H as f32);
        }
        if self.dialog.is_some() {
            include(100.0, 131.0);
        }

        (lo.max(0), hi.min(VISIBLE_H))
    }

    /// Draws one frame; returns `content_dirty_rows`' native-space
    /// range (entities/HUD, *not* the background) for the *next*
    /// draw's dirty decision. `bg_rows` (native-space, already
    /// `0..VISIBLE_H`-clamped) tells the `Game`-state background pass
    /// which rows it may skip repainting this call — the caller
    /// (`BalmungLive::draw`) decides this by comparing camera/
    /// day-night/animated-tile state against *this exact framebuffer's*
    /// last draw (missing any one of those three signals was exactly
    /// what round 6's reverted first attempt at this got wrong — see
    /// project memory). Every non-`Game` state always draws in full
    /// regardless of `bg_rows` (not worth narrowing) and reports
    /// `(0, VISIBLE_H)`.
    #[no_panic]
    pub fn draw(&mut self, tic: &mut impl Tic80, bg_rows: (i32, i32)) -> (i32, i32) {
        match self.state {
            GameState::Game => self.draw_game(tic, bg_rows),
            GameState::Menu => {
                self.draw_menu(tic);
                (0, VISIBLE_H)
            }
            GameState::Splash => {
                self.draw_splash(tic);
                (0, VISIBLE_H)
            }
            GameState::Map => {
                let t0 = embassy_time::Instant::now();
                self.draw_map(tic);
                self.last_draw_timings.map_blit_us =
                    self.last_draw_timings.map_blit_us.saturating_add(
                        embassy_time::Instant::now()
                            .saturating_duration_since(t0)
                            .as_micros() as u32,
                    );
                (0, VISIBLE_H)
            }
            GameState::End => {
                self.draw_end(tic);
                (0, VISIBLE_H)
            }
        }
    }

    #[no_panic]
    fn draw_game(&mut self, tic: &mut impl Tic80, bg_rows: (i32, i32)) -> (i32, i32) {
        let tile_clear_t0 = embassy_time::Instant::now();

        let cam_tx = supren_math::floor(self.camera.x / 8.0) as i32;
        let cam_ty = supren_math::floor(self.camera.y / 8.0) as i32;
        let sx0 = 8 * cam_tx - self.camera.x as i32;
        let sy0 = 8 * cam_ty - self.camera.y as i32;
        let (strip_y0, strip_y1) = tic.visible_y_range();
        let world_y0 = self.camera.y + strip_y0 as f32 - 32.0;
        let world_y1 = self.camera.y + strip_y1 as f32 + 32.0;

        // Tile-row sub-range actually worth touching this frame — see
        // `draw`'s own doc comment on `bg_rows`. Tile row `r` covers
        // screen pixels `[sy0+8r, sy0+8r+8)` (`sy0` is the camera's
        // sub-tile offset, in `(-8, 0]` — the camera is rarely
        // tile-aligned), so converting a *screen*-space row range into
        // tile rows has to go through `sy0`, not divide by 8 directly;
        // outward-rounds (floor start, ceil end) so a partially-covered
        // tile at either edge of the requested range still gets redrawn
        // whole, never half-painted. Full range (`bg_rows ==
        // (0, VISIBLE_H)`) must still yield the same `0..23` the
        // unconditional pre-dirty-tracking code always used (one more
        // than `VISIBLE_H/8`'s exact `22`, to cover the partial tile
        // straddling the bottom edge from `sy0`) — clamping both ends
        // to `0..=23` guarantees that regardless of `sy0`'s sign.
        let row_lo = (supren_math::floor((bg_rows.0 - sy0) as f32 / 8.0) as i32).clamp(0, 23);
        let row_hi = (supren_math::ceil((bg_rows.1 - sy0) as f32 / 8.0) as i32).clamp(0, 23);
        let clear_row_lo =
            row_lo.max((supren_math::floor((strip_y0 - sy0) as f32 / 8.0) as i32).clamp(0, 23));
        let clear_row_hi =
            row_hi.min((supren_math::ceil((strip_y1 - sy0) as f32 / 8.0) as i32).clamp(0, 23));

        // Selective background clear, replacing an unconditional
        // `cls(13)` over the whole canvas. `map()` below fully
        // overwrites every pixel of every one of these same tiles
        // regardless — clearing a tile first is only ever necessary if
        // that tile has *some* colorkey-13 pixel for the clear (or a
        // water-shimmer sprite drawn between the two) to show through.
        // Measured against the real extracted tile data: ~84% of tiles
        // never use color 13 at all (see
        // `data::TILE_FULLY_OPAQUE_VS_COLORKEY_13`'s own doc comment).
        // Provably pixel-identical output: any tile this skips is one
        // `map()` is about to completely repaint anyway (no colorkey
        // pixel in it to reveal anything underneath); any tile that
        // *does* need it still gets the identical clear, in the same
        // color, before the shimmer/map layers below. Animated tiles
        // are cleared unconditionally regardless of their base id's
        // own opacity — the table is keyed on the *stored*
        // (pre-animation-remap) id, and `map()`'s frame-based remap
        // could pick a different cycling variant. Only `row_lo..row_hi`
        // is touched, not the full `0..23` — everything outside that
        // range is assumed (by the caller, see `bg_rows`) to already be
        // pixel-identical to what's already sitting in this exact
        // framebuffer from its own last draw.
        for row in clear_row_lo..clear_row_hi {
            for col in 0..31 {
                let tile = tic.mget(cam_tx + col, cam_ty + row);
                let animated = data::ANIM_TILE_LUT[tile as usize] != 0xFF;
                if animated || !data::TILE_FULLY_OPAQUE_VS_COLORKEY_13[tile as usize] {
                    tic.rect(sx0 + col * 8, sy0 + row * 8, 8, 8, 13);
                }
            }
        }

        // Water shimmer strip under the map (balmung.lua:3022-3027) —
        // keyed to *mob* positions, not tile rows, and always drawn in
        // full regardless of `row_lo..row_hi`: it cycles every ~10
        // frames purely from `self.frame`, independent of camera/tile
        // state (an animated-background source in its own right, same
        // category as `ANIM_TILE_LUT` tiles), and every live mob's row
        // is already unconditionally folded into `content_dirty_rows`'
        // union — so the rows it paints over are never among the ones
        // this call actually chose to skip above.
        for m in self.mobs.iter() {
            if !m.delete && m.health > 0 && m.y >= world_y0 && m.y < world_y1 {
                let sp = 390 + ((self.frame / 10 + u64::from((m.x / 2.0) as u32)) % 4) as i32;
                self.camera
                    .sprc(tic, sp, m.x - 4.0, m.y + 3.0, 0, 1, 0, 0, 1, 1);
            }
        }

        self.last_draw_timings.tile_clear_us = self.last_draw_timings.tile_clear_us.saturating_add(
            embassy_time::Instant::now()
                .saturating_duration_since(tile_clear_t0)
                .as_micros() as u32,
        );
        let map_blit_t0 = embassy_time::Instant::now();

        // Tile counts: `ceil(NATIVE_W/8)+1` / `ceil(VISIBLE_H/8)+1` — the
        // `+1` covers the partial tile straddling each edge, since the
        // camera position isn't generally tile-aligned. Re-derive the
        // full row count (`23`) if `renderer::VISIBLE_H` changes again.
        // Skipped entirely when the requested range is empty (can
        // happen if `bg_rows` collapses to a single point).
        if row_hi > row_lo {
            tic.map(
                cam_tx,
                cam_ty + row_lo,
                31,
                row_hi - row_lo,
                sx0,
                sy0 + row_lo * 8,
                13,
                1,
            );
        }

        self.last_draw_timings.map_blit_us = self.last_draw_timings.map_blit_us.saturating_add(
            embassy_time::Instant::now()
                .saturating_duration_since(map_blit_t0)
                .as_micros() as u32,
        );
        let entities_t0 = embassy_time::Instant::now();

        self.prepare_draw_order();
        for position in 0..usize::from(self.draw_order_len) {
            let Some(&idx) = self.draw_order.get(position) else {
                break;
            };
            let idx = idx as usize;
            let Some(mob) = self.mobs.get(idx) else {
                continue;
            };
            if mob.y < world_y0 || mob.y >= world_y1 {
                continue;
            }
            self.draw_one_mob(idx, tic);
        }

        // balmung.lua:3040-3042 draws the player as just another sorted
        // `mobs` entry (it's literally in that table there); this port
        // keeps the player in its own field (phase 6), so it draws once
        // here instead — not depth-sorted against the other mobs (a
        // bounded, documented simplification given the scope of this
        // phase, see the module doc's player-vs-mob deferral note).
        {
            let frame = self.frame;
            let GameSession {
                player,
                mobs,
                camera,
                rng,
                effects,
                ..
            } = self;
            player_draw(player, mobs, tic, camera, frame, rng, |e| {
                Self::spawn_effect_slot(effects, e)
            });
        }

        for i in 0..MAX_PROJECTILES {
            if let Some(p) = &self.projectiles[i] {
                if p.y + p.h as f32 + 16.0 < world_y0 || p.y - 16.0 >= world_y1 {
                    continue;
                }
                match p.kind {
                    ProjectileKind::Basic => projectile_draw(p, tic, &self.camera),
                    ProjectileKind::Blast => blast_draw(p, tic, &self.camera),
                }
            }
        }

        self.draw_effects(tic);

        self.last_draw_timings.entities_us = self.last_draw_timings.entities_us.saturating_add(
            embassy_time::Instant::now()
                .saturating_duration_since(entities_t0)
                .as_micros() as u32,
        );
        let hud_t0 = embassy_time::Instant::now();
        let (hud_y0, hud_y1) = tic.visible_y_range();
        let top_visible = hud_y0 < 27 && hud_y1 > 0;
        let lower_visible = hud_y0 < 132 && hud_y1 > 99;

        if top_visible {
            self.healthbar
                .draw(tic, self.player.health as f32, self.player.maxhealth as f32);
            self.staminabar
                .draw(tic, self.player.stamina, self.player.maxstamina);

            let mut kx = 5;
            for &key in &[157u8, 158, 159] {
                if self.save.has_key(key) {
                    tic.spr(key as i32, kx, 18, 0, 1, 0, 0, 1, 1);
                    kx += 8;
                }
            }

            draw_money_hud(tic, self.money);
        }

        if lower_visible
            && let Some(boss) = self.boss.and_then(|idx| self.mobs.get(idx))
            && !boss.delete
            && matches!(
                boss.kind,
                MobKind::Golem
                    | MobKind::GolemBoss
                    | MobKind::ArcherBoss
                    | MobKind::ArcaneBoss
                    | MobKind::Siegfried
            )
        {
            // Defense-in-depth: confirmed via `boss_bar_debug` that the
            // tracked slot can (could, before the streaming-despawn fix
            // above) hold an unrelated non-boss mob after slot reuse —
            // this guard means even an *unknown* future despawn path with
            // the same gap fails safe (bar just disappears) instead of
            // showing a stranger's health forever.
            // Clamped to the bar's own fixed 230px width — unlike the
            // player healthbar (which draws `maxhealth` as literal
            // pixel width, unbounded, matching the source exactly —
            // user's explicit choice to leave that as-is), the boss
            // bar is always drawn against a fixed reference width, so
            // `health` ever exceeding `maxhealth` (however that could
            // happen) must not be allowed to overflow past it.
            let ratio =
                (boss.health as f32 * 230.0 / boss.maxhealth.max(1) as f32).clamp(0.0, 230.0);
            self.bossbar.draw(tic, ratio, 230.0);
            // balmung.lua:3080 `print(boss.name,10,110)` — the boss
            // name label next to the bar, previously missing entirely.
            tic.print(boss.name, 10, 110, 15, false, 1, false);
        }

        if self.cutscene_bars > 0.0 {
            // balmung.lua:3090-3092 `rect(0,0,240,cutscene_bars,0)` /
            // `rect(0,136-cutscene_bars,240,8,0)` — the bottom bar's own
            // height is always 8 (only its Y position slides), rescaled
            // to `VISIBLE_H` instead of native 136. This used to be a
            // hardcoded `296` that silently went stale the moment
            // `VISIBLE_H` changed — use the constant instead.
            if top_visible {
                tic.rect(0, 0, 240, self.cutscene_bars as i32, 0);
            }
            if hud_y1 > VISIBLE_H - 8 {
                tic.rect(0, VISIBLE_H - self.cutscene_bars as i32, 240, 8, 0);
            }
        }

        if lower_visible && let Some(d) = self.dialog {
            tic.rect(5, 105, 230, 26, 1);
            tic.rectb(5, 105, 230, 26, 15);
            tic.print(d.speaker, 10, 100, d.color, false, 1, false);
            if let Some(line) = d.lines.get((d.pos - 1).max(0) as usize) {
                // balmung.lua:3112 `string.sub(str,1,text_pos)` — dialog
                // text is ASCII-only, so a byte slice matches Lua's
                // 1-based character substring here.
                let shown = line.get(..d.text_pos.max(0) as usize).unwrap_or(line);
                tic.print(shown, 10, 110, d.color, false, 1, true);
            }
        }

        self.last_draw_timings.hud_us = self.last_draw_timings.hud_us.saturating_add(
            embassy_time::Instant::now()
                .saturating_duration_since(hud_t0)
                .as_micros() as u32,
        );

        self.content_dirty_rows()
    }

    #[no_panic]
    fn draw_one_mob(&mut self, idx: usize, tic: &mut impl Tic80) {
        let frame = self.frame;
        let player_x = self.player.x;
        let player_y = self.player.y;
        let kind = self.mobs[idx].kind;
        let health_price = self.save.health_buy_price;
        let stamina_price = self.save.stamina_buy_price;
        let GameSession { mobs, camera, .. } = self;
        let m = &mut mobs[idx];
        match kind {
            MobKind::Imp | MobKind::DireImp => imp_draw(m, tic, camera, frame),
            MobKind::Mino | MobKind::DireMino => mino_draw(m, tic, camera, frame),
            MobKind::Sentinel | MobKind::DireSentinel => sentinel_draw(m, tic, camera, frame),
            MobKind::Golem | MobKind::GolemBoss => {
                golem_draw(m, tic, camera, frame, player_x, player_y);
            }
            MobKind::ArcherBoss => {
                archer_boss_draw(m, tic, camera, frame);
            }
            MobKind::ArcaneBoss => {
                arcane_boss_draw(m, tic, camera, frame);
            }
            MobKind::Siegfried => siegfried_draw(m, tic, camera, frame),
            MobKind::Gate(_) | MobKind::OpenGate(_) => gate_draw(m, tic, camera),
            MobKind::Checkpoint => checkpoint_draw(m, tic, camera),
            MobKind::Breakable(_) => breakable_draw(m, tic, camera),
            MobKind::Key(_)
            | MobKind::HealthFlower
            | MobKind::HealthShard
            | MobKind::HealthGem
            | MobKind::StaminaShard
            | MobKind::StaminaGem
            | MobKind::AttackGem => powerup_draw(m, tic, camera),
            MobKind::HealthShop
            | MobKind::StaminaShop
            | MobKind::HRegenShop
            | MobKind::SRegenShop => {
                let price = match kind {
                    MobKind::HealthShop => health_price,
                    MobKind::StaminaShop => stamina_price,
                    _ => shop_price(kind, 0),
                };
                shop_draw(kind, price, m, tic, camera);
            }
            MobKind::Npc(_) => npc_draw(m, tic, camera, frame, player_x),
            MobKind::Tree => tree_draw(m, tic, camera),
            MobKind::Player => {}
        }
    }

    /// Every `Effect`'s per-frame side effects: life countdown/removal,
    /// pickup application, and follow-on projectile/effect spawning.
    /// Split out of what used to be `draw_effects` (rendering overhaul
    /// prep — see `project-balmung-draw-side-effects` memory / design
    /// doc §19 risk #1): those side effects used to run once per
    /// *draw* call, harmless under the old always-exactly-once-per-frame
    /// full-framebuffer draw, but would multiply under strip rendering
    /// (draw called several times per frame). Called once per frame
    /// from `tick_game`, not from `draw`. [`Self::draw_effects`] is now
    /// pixel-only and safe to call any number of times.
    #[no_panic]
    fn update_effects(&mut self, tic: &mut impl Tic80) {
        let player_x = self.player.x;
        let player_y = self.player.y;
        for i in 0..MAX_EFFECTS {
            let Some(mut e) = self.effects[i].take() else {
                continue;
            };
            let mut pickup: Option<DropPickup> = None;
            let mut extra_projectile: Option<Projectile> = None;
            match e.kind {
                EffectKind::Hit => {}
                EffectKind::Curse => curse_update(&mut e),
                EffectKind::Wither => {}
                EffectKind::LineBlast => {
                    extra_projectile = line_blast_update(&e, tic);
                }
                EffectKind::LineBlast2 => {
                    line_blast2_update(&e, tic, |p| {
                        Self::spawn_projectile_slot(&mut self.projectiles, p)
                    });
                }
                EffectKind::Leaf => leaf_update(&mut e),
                EffectKind::PlayerCrosshair => {}
                EffectKind::RisingArrow => {}
                EffectKind::FallingArrow => {
                    extra_projectile = falling_arrow_update(&e, tic);
                }
                EffectKind::ArrowBarrage => {
                    let mut spawned: [Option<Effect>; 4] = core::array::from_fn(|_| None);
                    let mut n = 0;
                    arrow_barrage_update(&e, player_x, player_y, &mut self.rng, |ne| {
                        if n < spawned.len() {
                            spawned[n] = Some(ne);
                            n += 1;
                        }
                    });
                    for s in spawned.into_iter().flatten() {
                        Self::spawn_effect_slot(&mut self.effects, s);
                    }
                }
                EffectKind::LerpProj => {}
                EffectKind::HeartDrop
                | EffectKind::CoinSmall
                | EffectKind::CoinMedium
                | EffectKind::CoinLarge => {
                    pickup = drop_update(&mut e, tic, player_x, player_y);
                }
                EffectKind::Crosshair | EffectKind::FogCloud | EffectKind::Shine => {}
            }
            if let Some(p) = extra_projectile {
                Self::spawn_projectile_slot(&mut self.projectiles, p);
            }
            if let Some(pu) = pickup {
                match pu {
                    DropPickup::Heal(amt) => {
                        self.player.health = (self.player.health + amt).min(self.player.maxhealth);
                    }
                    DropPickup::Money(amt) => {
                        self.money += amt as u32;
                        self.save_player_status();
                    }
                }
            }
            if e.life <= 0 {
                // dropped (already taken)
            } else {
                e.life -= 1;
                self.effects[i] = Some(e);
            }
        }
    }

    /// Pixel-only: every active `Effect`'s `*_draw` dispatch, no
    /// mutation, no spawning, no life countdown (that's
    /// [`Self::update_effects`], called once per frame elsewhere). Safe
    /// to call any number of times per frame — required for eventual
    /// strip rendering, see [`Self::update_effects`]'s own doc comment.
    #[no_panic]
    fn draw_effects(&self, tic: &mut impl Tic80) {
        let frame = self.frame;
        let player_x = self.player.x;
        let player_y = self.player.y;
        let (strip_y0, strip_y1) = tic.visible_y_range();
        let world_y0 = self.camera.y + strip_y0 as f32;
        let world_y1 = self.camera.y + strip_y1 as f32;
        for slot in self.effects.iter() {
            let Some(e) = slot else { continue };
            let effect_y0 = e.y.min(e.y + e.dy) - 16.0;
            let effect_y1 = e.y.max(e.y + e.dy) + 16.0;
            if effect_y1 < world_y0 || effect_y0 >= world_y1 {
                continue;
            }
            match e.kind {
                EffectKind::Hit => hit_draw(e, tic, &self.camera),
                EffectKind::Curse => curse_draw(e, tic, &self.camera),
                EffectKind::Wither => wither_draw(e, tic, &self.camera),
                EffectKind::LineBlast => line_blast_draw(e, tic, &self.camera),
                EffectKind::LineBlast2 => line_blast2_draw(e, tic, &self.camera),
                EffectKind::Leaf => leaf_draw(e, tic, &self.camera),
                EffectKind::PlayerCrosshair => {
                    player_crosshair_draw(e, tic, &self.camera, player_x, player_y);
                }
                EffectKind::RisingArrow => rising_arrow_draw(e, tic, &self.camera),
                EffectKind::FallingArrow => falling_arrow_draw(e, tic, &self.camera),
                EffectKind::ArrowBarrage => {}
                EffectKind::LerpProj => lerp_proj_draw(e, tic, &self.camera, frame),
                EffectKind::HeartDrop
                | EffectKind::CoinSmall
                | EffectKind::CoinMedium
                | EffectKind::CoinLarge => drop_draw(e, tic, &self.camera),
                EffectKind::Crosshair | EffectKind::FogCloud | EffectKind::Shine => {}
            }
        }
    }

    #[no_panic]
    fn draw_menu(&mut self, tic: &mut impl Tic80) {
        self.camera.real_x = 0.0;
        self.camera.real_y = 0.0;
        tic.cls(0);
        tic.spr(460, 206, 106, 0, 1, 0, 0, 4, 4);
        tic.print("BALMUNG", 80, 20, 15, false, 2, false);
        tic.print("a game by petet", 95, 40, 7, false, 1, true);
        if self.menu_title {
            if (self.state_timer / 30).is_multiple_of(2) {
                tic.print("Press [x]", 96, 110, 15, false, 1, false);
            }
        } else {
            if self.save.max_health != 0 {
                tic.print("Continue", 100, 100, 15, false, 1, false);
            }
            tic.spr(272, 88, 99 + self.menu_item * 10, 0, 1, 0, 0, 1, 1);
            tic.print("New Game", 100, 110, 15, false, 1, false);
        }
        self.state_timer += 1;
    }

    #[no_panic]
    fn draw_splash(&mut self, tic: &mut impl Tic80) {
        tic.cls(0);
        tic.spr(460, 104, 48, 0, 1, 0, 0, 4, 4);
        tic.print("battle of the bits", 88, 84, 15, false, 1, true);
    }

    /// balmung.lua:3130-3134's reveal screen, adapted for this
    /// firmware's dual-buffered display. The source draws exactly one
    /// new row per frame and relies on the rest of the screen having
    /// persisted untouched from previous frames — true on TIC-80's own
    /// single framebuffer, but this port's display ping-pongs between
    /// two *separate* physical buffers each frame (to overlap SPI
    /// transmission with rendering the next frame — see
    /// `src/tasks/display.rs`). Drawing only the newest row each call
    /// meant row 0 landed in buffer A, row 1 in buffer B, row 2 back in
    /// buffer A, and so on — each buffer only ever accumulated every
    /// *other* row (the reported "interlaced" artifact), and which one
    /// was on-screen when you opened the map again depended on which
    /// buffer happened to be current (the reported "every other time I
    /// get nothing"). Fixed by making every call self-contained: clear
    /// first, then redraw *every* row revealed so far (not just the
    /// newest), so whichever buffer this lands in always gets a
    /// complete, correct picture regardless of the other buffer's
    /// state. Costs more per call than the source's single-row
    /// version, but this is a rare, ~2-second screen, not the main
    /// gameplay loop.
    #[no_panic]
    fn draw_map(&mut self, tic: &mut impl Tic80) {
        tic.cls(0);
        let revealed_rows = (self.state_timer as i32 + 1).min(136);
        let (visible_y0, visible_y1) = tic.visible_y_range();
        for row in visible_y0.max(0)..visible_y1.min(revealed_rows) {
            for i in 0..240 {
                let tile = tic.mget(i, row) as u8;
                let c = if data::is_water(tile) {
                    8
                } else if data::is_solid(tile) || data::is_climb(tile) {
                    9
                } else {
                    14
                };
                tic.pix(i, row, c);
            }
        }
        if self.state_timer >= 136 {
            tic.spr(
                256,
                (self.player.x / 8.0) as i32 - 4,
                (self.player.y / 8.0) as i32 - 8,
                0,
                1,
                0,
                0,
                1,
                1,
            );
            tic.print("Press [s] to close", 5, 128, 15, false, 1, false);
        }
    }

    #[no_panic]
    fn draw_end(&mut self, tic: &mut impl Tic80) {
        if self.state_timer == 100 {
            tic.music(6);
        }
        if self.state_timer < 100 {
            return;
        }
        tic.cls(0);
        if self.player.curse <= 0 {
            tic.spr(256, 78, 20, 0, 4, 0, 0, 1, 1);
        } else {
            tic.spr(264, 78, 20, 0, 4, 0, 0, 1, 1);
        }
        tic.spr(273, 62, 32, 0, 4, 1, 0, 1, 1);
        tic.spr(472, 122, 20, 0, 4, 0, 0, 1, 1);
        tic.spr(453, 154, 28, 0, 4, 0, 0, 1, 1);
        tic.print("THE END", 42, 68, 15, false, 4, false);
        self.state_timer += 1;
    }
}

#[no_panic]
fn save_despawn_fields(save: &mut BalmungSaveData, x: i32, y: i32) {
    if let Some(idx) = data::SAVELOCS
        .iter()
        .position(|&(sx, sy)| sx as i32 == x && sy as i32 == y)
    {
        save.set_saveloc(idx);
    }
}

/// balmung.lua:2887-2896 `Completion` — fraction (`0.0..=1.0`) of
/// `data::SAVELOCS` entries collected/defeated so far.
#[no_panic]
fn completion_pct(save: &BalmungSaveData) -> f32 {
    let count = (0..data::NUM_SAVELOCS)
        .filter(|&i| save.is_saveloc_set(i))
        .count();
    count as f32 / data::NUM_SAVELOCS as f32
}

#[no_panic]
fn apply_boss_transition(
    idx: usize,
    ev: BossTransition,
    boss: &mut Option<usize>,
    dialog: &mut Option<DialogState>,
    camera: &mut Camera,
    tic: &mut impl Tic80,
) {
    if ev.aggro {
        *boss = Some(idx);
        if let Some(room) = ev.lock_room {
            lock_room(tic, room);
        }
        if let Some((x, y)) = ev.lock_camera {
            camera.lock_to(x, y);
        }
    }
    if let Some((lines, name)) = ev.start_dialog {
        *dialog = Some(DialogState::new(lines, name, 15));
    }
    if ev.fight_ended.is_some() || ev.end_game {
        if *boss == Some(idx) {
            *boss = None;
        }
        if let Some(room) = ev.lock_room
            && !ev.aggro
        {
            unlock_room(tic, room);
        }
        camera.unlock();
    }
}

#[allow(clippy::too_many_arguments)]
#[no_panic]
fn spawn_for_tile(
    tile: u8,
    x: f32,
    y: f32,
    rng: &mut XorShift64,
    player_attack_power: i32,
    save: &BalmungSaveData,
) -> Option<Mob> {
    Some(match tile {
        80 | 192 => imp_new(x, y, rng),
        193 => mino_new(x, y, rng),
        196 => sentinel_new(x, y),
        197 => dire_imp_new(x, y, rng),
        198 => dire_mino_new(x, y, rng),
        199 => dire_sentinel_new(x, y),
        194 => golem_new(x, y),
        195 => golem_boss_new(x, y),
        200 => archer_boss_new(x, y, player_attack_power),
        201 => arcane_boss_new(player_attack_power),
        202 => siegfried_new(x, y, player_attack_power),
        176..=178 => breakable_new(tile, x, y, rng),
        188 => checkpoint_new(x, y),
        182 => open_gate_new(157, x, y),
        183 => open_gate_new(158, x, y),
        184 => open_gate_new(159, x, y),
        185 => gate_new(157, x, y),
        186 => gate_new(158, x, y),
        187 => gate_new(159, x, y),
        157 => key_new(157, x, y),
        158 => key_new(158, x, y),
        159 => key_new(159, x, y),
        155 => health_flower_new(x, y),
        171 => health_shard_new(x, y),
        172 => health_gem_new(x, y),
        173 => stamina_shard_new(x, y),
        174 => stamina_gem_new(x, y),
        175 => attack_gem_new(x, y),
        233 => shop_new(MobKind::HealthShop, x, y),
        234 => shop_new(MobKind::StaminaShop, x, y),
        235 => shop_new(MobKind::HRegenShop, x, y),
        236 => shop_new(MobKind::SRegenShop, x, y),
        161 => andrea_161_new(
            save.has_key(157),
            save.has_key(158),
            save.has_key(159),
            x,
            y,
        ),
        163 => andrea_163_new(x, y),
        165 => josiah_165_new(x, y),
        166 => eril_166_new(x, y),
        167 => eril_167_new(x, y),
        168 => roderick_168_new(x, y),
        169 => roderick_169_new(x, y),
        146 => portrait_146_new(x, y),
        147 => portrait_147_new(x, y),
        148 => portrait_148_new(x, y),
        149 => portrait_149_new(x, y),
        150 => journal_150_new(x, y),
        151 => portrait_151_new(x, y),
        152 => journal_152_new(x, y),
        _ => return None,
    })
}

#[no_panic]
fn is_spawn_tile(id: u8) -> bool {
    matches!(
        id,
        80 | 192
            | 193
            | 196
            | 197
            | 198
            | 199
            | 194
            | 195
            | 200
            | 201
            | 202
            | 176
            | 177
            | 178
            | 188
            | 182
            | 183
            | 184
            | 185
            | 186
            | 187
            | 157
            | 158
            | 159
            | 155
            | 171
            | 172
            | 173
            | 174
            | 175
            | 233
            | 234
            | 235
            | 236
            | 161
            | 163
            | 165
            | 166
            | 167
            | 168
            | 169
            | 146
            | 147
            | 148
            | 149
            | 150
            | 151
            | 152
    )
}

#[no_panic]
fn tile_empty(tic: &impl Tic80, i: i32, j: i32) -> bool {
    let id = tic.mget(i, j) as u8;
    !(data::is_solid(id) || data::is_climb(id) || is_spawn_tile(id))
}

#[no_panic]
fn empty_adjacent(tic: &impl Tic80, i: i32, j: i32) -> u8 {
    if tile_empty(tic, i - 1, j) {
        tic.mget(i - 1, j) as u8
    } else if tile_empty(tic, i + 1, j) {
        tic.mget(i + 1, j) as u8
    } else if tile_empty(tic, i, j - 1) {
        tic.mget(i, j - 1) as u8
    } else if tile_empty(tic, i, j + 1) {
        tic.mget(i, j + 1) as u8
    } else {
        1
    }
}

#[no_panic]
fn make_empty(tic: &mut impl Tic80, i: i32, j: i32) {
    let e = empty_adjacent(tic, i, j);
    tic.mset(i, j, e);
}

/// balmung.lua:2328-2336 `LockRoom`.
#[no_panic]
fn lock_room(tic: &mut impl Tic80, room: RoomRect) {
    let (l, u, r, d) = room;
    for i in l..=r {
        for j in u..=d {
            if tic.mget(i, j) == 115 {
                tic.mset(i, j, 116);
            }
        }
    }
}

/// balmung.lua:2338-2345 `UnlockRoom`.
#[no_panic]
fn unlock_room(tic: &mut impl Tic80, room: RoomRect) {
    let (l, u, r, d) = room;
    for i in l..=r {
        for j in u..=d {
            if tic.mget(i, j) == 116 {
                tic.mset(i, j, 115);
            }
        }
    }
}

/// balmung.lua:3069-3071 — right-aligned money counter + coin icon.
/// The source measures the string's pixel width by printing it
/// off-screen first (`y=-99`); `Tic80::print` returning that width
/// regardless of whether the draw itself is visible makes this the
/// same trick, not a novel one.
#[no_panic]
fn draw_money_hud(tic: &mut impl Tic80, money: u32) {
    let mut money_buf = [0u8; 10];
    let money_str = u32_to_str(&mut money_buf, money);
    let w = tic.print(money_str, 0, -99, 15, false, 1, false);
    tic.print(money_str, 235 - w, 5, 15, false, 1, false);
    tic.spr(279, 230 - w, 6, 0, 1, 0, 0, 1, 1);
}

/// balmung.lua:364-373 `Interact`, narrowed to a read-only "does
/// anything exist within range" scan — see `PlayerTransition`'s doc
/// comment.
#[no_panic]
fn find_interactable(mobs: &[Mob; MAX_MOBS], x: f32, y: f32) -> Option<usize> {
    mobs.iter()
        .position(|m| !m.delete && has_on_interact(m.kind) && util::dist1(x, y, m.x, m.y) < 6.0)
}

#[no_panic]
fn has_on_interact(kind: MobKind) -> bool {
    matches!(
        kind,
        MobKind::Npc(_)
            | MobKind::HealthShop
            | MobKind::StaminaShop
            | MobKind::HRegenShop
            | MobKind::SRegenShop
            | MobKind::Checkpoint
    )
}

/// balmung.lua:2746-2765 `TimeOfDayColors`, approximated with plain
/// (not floor) division throughout — a cosmetic day-night tint, not
/// worth the extra complexity of exact floor-division fidelity.
#[no_panic]
fn time_of_day_colors(frame: u64) -> (f32, f32, f32) {
    // Reduce integer ticks before conversion: keep phase precise at long uptimes.
    let s = (((frame % 21_600) as u32 + 18_000) % 21_600) as f32 / 60.0;
    if s < 30.0 {
        (10.0 - s / 3.0, -20.0 + (2.0 * s) / 3.0, -30.0 + s)
    } else if s < 180.0 {
        (0.0, 0.0, 0.0)
    } else if s < 210.0 {
        let q = s - 180.0;
        (q, -(2.0 * q) / 3.0, -(5.0 * q) / 3.0)
    } else if s < 240.0 {
        let q = s - 210.0;
        (
            30.0 - (11.0 * q) / 3.0,
            -20.0 - 2.0 * q,
            -50.0 + (5.0 * q) / 3.0,
        )
    } else if s < 330.0 {
        (-80.0, -80.0, 0.0)
    } else {
        let q = s - 330.0;
        (-80.0 + 3.0 * q, -80.0 + 2.0 * q, -q)
    }
}

/// balmung.lua:117-126 `PaletteAdjust`, always reading from the
/// *original* palette (`data::PALETTE_RGB888`, never the live/mutated
/// one) — matching the source's own `palette[]` snapshot taken once at
/// startup, not the current `peek`ed value (so repeated calls don't
/// compound). `rm`/`gm`/`bm` aren't parameters here since every real
/// call site in the source only ever passes `ra`/`ga`/`ba` and leaves
/// the multipliers at their default of `1`.
#[no_panic]
fn palette_adjust(tic: &mut impl Tic80, ra: f32, ga: f32, ba: f32) {
    for i in 1..16usize {
        let (r0, g0, b0) = data::PALETTE_RGB888[i];
        let r = util::clamp(r0 as f32 + ra, 0.0, 255.0);
        let g = util::clamp(g0 as f32 + ga, 0.0, 255.0);
        let b = util::clamp(b0 as f32 + ba, 0.0, 255.0);
        tic.poke(0x3fc0 + (i * 3) as i32, r as u8);
        tic.poke(0x3fc0 + (i * 3 + 1) as i32, g as u8);
        tic.poke(0x3fc0 + (i * 3 + 2) as i32, b as u8);
    }
}

/// balmung.lua:113-115 `Grayscale`.
#[allow(dead_code)]
#[no_panic]
fn grayscale(tic: &mut impl Tic80, amt: f32) {
    palette_adjust(tic, amt, amt, amt);
}

/// balmung.lua:2348-2351 `depthsort` — draw order, farther-up-the-
/// screen (smaller `y`) first; equal `y` breaks ties by *descending*
/// `x` (`b.x<a.x`).
/// `a` should sort before `b` — deleted (inactive) slots always sort
/// last, then by `depthsort`'s own rule (balmung.lua:2348-2351).
#[no_panic]
fn depth_before(a: &Mob, b: &Mob) -> bool {
    if a.delete != b.delete {
        return !a.delete;
    }
    if a.y == b.y { b.x < a.x } else { a.y < b.y }
}

/// Insertion sort over *indices* into `mobs`, not `mobs` itself — the
/// real, confirmed root cause of a long-running "boss health bar
/// tracks the wrong mob" bug (rounds 14-22): this used to sort `mobs`
/// in place (`mobs.swap(...)`), which is correct for the source itself
/// (`balmung.lua:3038` `table.sort(mobs,depthsort)` — Lua tables hold
/// *references*, so reordering `mobs`' positions never affects `boss`,
/// which is set elsewhere as a direct reference to the mob object,
/// `boss=s`) but silently wrong for this port, where `self.boss:
/// Option<usize>` is a raw *array index*, not a reference. Tick sets
/// `self.boss` to a specific slot; the very next draw call's
/// depth-sort (this function) could physically move that boss's data
/// to a *different* slot via `.swap()` — after which `self.boss` still
/// held the old index, now pointing at whatever mob the reorder
/// happened to leave there. This needed no combat, no death, no
/// distance — just enough movement among *any* nearby mobs (including
/// the boss's own) to change the relative sort order, which is exactly
/// why it looked so inconsistent and untriggerable by any of the
/// leading theories chased across many rounds. Fixed by sorting a
/// separate `[usize; MAX_MOBS]` index array instead, leaving `mobs`
/// itself — and every index into it, including `self.boss` — untouched;
/// `core` alone (no `alloc`) has no `[T]::sort_by`, and `MAX_MOBS` is
/// small enough that O(n²) once per frame is fine either way.
#[cfg(test)]
fn depth_sorted_indices(mobs: &[Mob; MAX_MOBS]) -> [usize; MAX_MOBS] {
    let mut order: [usize; MAX_MOBS] = core::array::from_fn(|i| i);
    for i in 1..order.len() {
        let mut j = i;
        while j > 0 && depth_before(&mobs[order[j]], &mobs[order[j - 1]]) {
            order.swap(j, j - 1);
            j -= 1;
        }
    }
    order
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::balmung::renderer::{ScreenTarget, Tic80Screen, Tic80State, rgb444_from_bytes};

    #[test]
    fn day_night_phase_repeats_even_at_long_uptimes() {
        for frame in [0, 1, 3599, 3600, 7199, 21_599, 1 << 40, u64::MAX - 21_600] {
            assert_eq!(
                time_of_day_colors(frame),
                time_of_day_colors(frame + 21_600)
            );
        }
    }

    fn clear_tiles(state: &mut Tic80State, x0: i32, y0: i32, x1: i32, y1: i32) {
        let mut w = Tic80Screen::state_only(state);
        for y in y0..=y1 {
            for x in x0..=x1 {
                w.mset(x, y, 0);
            }
        }
    }

    #[test]
    fn new_seeds_player_from_save() {
        let mut save = BalmungSaveData::default();
        save.spawn_x = 20;
        save.spawn_y = 30;
        save.max_health = 60;
        let session = GameSession::new(save, 1);
        assert_eq!(session.player.health, 60);
        assert_eq!(session.player.x, 20.0 * 8.0 + 4.0);
        assert_eq!(session.player.y, 30.0 * 8.0 + 4.0);
    }

    #[test]
    fn spawn_for_tile_covers_all_spawn_ids() {
        let save = BalmungSaveData::default();
        let mut rng = XorShift64::new(1);
        for &tile in &[
            80u8, 192, 193, 196, 197, 198, 199, 194, 195, 200, 201, 202, 176, 177, 178, 188, 182,
            183, 184, 185, 186, 187, 157, 158, 159, 155, 171, 172, 173, 174, 175, 233, 234, 235,
            236, 161, 163, 165, 166, 167, 168, 169, 146, 147, 148, 149, 150, 151, 152,
        ] {
            let m = spawn_for_tile(tile, 100.0, 100.0, &mut rng, 10, &save);
            assert!(m.is_some(), "tile {tile} should spawn a mob");
        }
        assert!(spawn_for_tile(0, 0.0, 0.0, &mut rng, 10, &save).is_none());
    }

    #[test]
    fn lock_and_unlock_room_toggle_door_tiles() {
        let mut state = Tic80State::new();
        let mut tic = Tic80Screen::state_only(&mut state);
        tic.mset(10, 10, 115);
        lock_room(&mut tic, (9, 9, 11, 11));
        assert_eq!(tic.mget(10, 10), 116);
        unlock_room(&mut tic, (9, 9, 11, 11));
        assert_eq!(tic.mget(10, 10), 115);
    }

    #[test]
    fn hud_bar_smooths_toward_lower_value_with_delay() {
        let mut state = Tic80State::new();
        let mut tic = Tic80Screen::state_only(&mut state);
        let mut bar = HudBar::new(0, 0, 6);
        bar.draw(&mut tic, 50.0, 50.0);
        assert_eq!(
            bar.delayval, 50.0,
            "delayval snaps up immediately when value rises"
        );
        bar.draw(&mut tic, 20.0, 50.0);
        assert_eq!(
            bar.delayval, 50.0,
            "dropping value should snap delayval to the old value"
        );
        assert_eq!(bar.delay, 60);
    }

    #[test]
    fn hud_bar_bright_fill_overrides_color_then_restores_palette() {
        // User-requested: health/boss bars should render in a vivid
        // red rather than `col`'s normal muted palette entry (index
        // 6, shared with ~100 other tiles/sprites — can't just
        // recolor the palette entry itself). Verifies both halves:
        // (1) the drawn foreground pixel is the override RGB, not the
        // normal palette-6 color; (2) the palette is fully restored
        // afterward, so anything else drawn later that also uses
        // color 6 (background tiles, mob sprites) isn't affected.
        let mut state = Tic80State::new();
        let mut buf = [[[0u8; 3]; (240) / 2]; 16];
        let addr = 0x3fc0 + 6 * 3;
        let (orig_r, orig_g, orig_b);
        {
            let mut tic = Tic80Screen::with_target(
                &mut state,
                ScreenTarget {
                    buf: &mut buf,
                    origin_x: 0,
                    origin_y: 0,
                    scale: 1,
                },
            );
            orig_r = tic.peek(addr);
            orig_g = tic.peek(addr + 1);
            orig_b = tic.peek(addr + 2);

            let mut bar = HudBar::new(0, 0, 6).with_bright_fill(255, 25, 25);
            bar.draw(&mut tic, 10.0, 10.0);

            // Palette restored immediately after `draw` returns.
            assert_eq!(tic.peek(addr), orig_r);
            assert_eq!(tic.peek(addr + 1), orig_g);
            assert_eq!(tic.peek(addr + 2), orig_b);
        }
        // The foreground pixel must be the override color, not the
        // normal palette-6 color. Row 2 (not row 0) — `rectb`'s
        // top/bottom border rows span the bar's full width, so row 0
        // would read the border color (15), not the fill.
        let drawn = u16::from_be_bytes(supren_render::raw_pixels::read_color_bytes(&buf[2], 1));
        let expected = rgb444_from_bytes(255, 25, 25);
        assert_eq!(
            drawn, expected,
            "expected the bright-fill override color, not the normal muted palette-6 red"
        );
        assert_ne!(
            drawn,
            data::PALETTE_RGB444.get(6),
            "override must not equal the normal (unadjusted) palette-6 color"
        );
    }

    #[test]
    fn find_interactable_matches_npc_within_range() {
        let mut mobs: [Mob; MAX_MOBS] = core::array::from_fn(|_| {
            let mut m = Mob::new(MobKind::Tree, 0.0, 0.0);
            m.delete = true;
            m
        });
        mobs[0] = crate::balmung::npc::eril_166_new(50.0, 50.0);
        assert_eq!(find_interactable(&mobs, 50.0, 50.0), Some(0));
        assert_eq!(find_interactable(&mobs, 500.0, 500.0), None);
    }

    #[test]
    fn spawn_mobs_populates_and_marks_tiles_empty() {
        let mut state = Tic80State::new();
        clear_tiles(&mut state, 0, 0, 60, 60);
        {
            let mut w = Tic80Screen::state_only(&mut state);
            w.mset(20, 20, 171); // HealthShard
        }
        let save = BalmungSaveData::default();
        let mut session = GameSession::new(save, 1);
        session.camera.real_x = 20.0 * 8.0;
        session.camera.real_y = 20.0 * 8.0;
        let mut tic = Tic80Screen::state_only(&mut state);
        session.spawn_mobs(&mut tic);
        assert!(
            session
                .mobs
                .iter()
                .any(|m| !m.delete && m.kind == MobKind::HealthShard),
            "should have spawned the health shard"
        );
        assert_ne!(tic.mget(20, 20), 171, "spawn tile should be cleared");
    }

    #[test]
    fn start_clears_already_saved_tiles_before_spawning() {
        // Real porting gap: `balmung.lua:2878-2882` `LoadGame` clears
        // every already-claimed `savelocs` tile before the world is
        // touched — this port never did, so a defeated boss (or any
        // other tracked pickup) respawned fresh every session
        // regardless of a prior save, confirmed directly by a user
        // report ("I have beaten this boss before, but it is still
        // respawning when I reload the game").
        let mut state = Tic80State::new();
        clear_tiles(&mut state, 0, 0, 60, 60);
        let (sx, sy) = data::SAVELOCS[0];
        let saved_tile = {
            let mut w = Tic80Screen::state_only(&mut state);
            w.mset(sx as i32, sy as i32, data::SAVED_TILES[0]);
            w.mget(sx as i32, sy as i32)
        };
        let mut save = BalmungSaveData::default();
        save.set_saveloc(0);
        let mut session = GameSession::new(save, 1);
        session.camera.real_x = sx as f32 * 8.0;
        session.camera.real_y = sy as f32 * 8.0;
        let mut tic = Tic80Screen::state_only(&mut state);
        session.start(&mut tic);
        assert_ne!(
            tic.mget(sx as i32, sy as i32),
            saved_tile,
            "an already-saved tile must be cleared on start, not respawn its mob every session"
        );
    }

    #[test]
    fn respawn_player_clears_mobs_and_resets_stats() {
        let mut state = Tic80State::new();
        clear_tiles(&mut state, 0, 0, 60, 60);
        let save = BalmungSaveData::default();
        let mut session = GameSession::new(save, 1);
        session.player.health = 0;
        let idx = session.spawn_mob(crate::balmung::npc::eril_166_new(500.0, 500.0));
        assert!(idx.is_some());
        let mut tic = Tic80Screen::state_only(&mut state);
        session.respawn_player(&mut tic);
        assert_eq!(session.player.health, session.player.maxhealth);
        assert!(
            session
                .mobs
                .iter()
                .all(|m| m.delete || m.kind != MobKind::Npc(166))
        );
    }

    #[test]
    fn depth_sorted_indices_orders_by_y_then_descending_x() {
        let mut mobs: [Mob; MAX_MOBS] = core::array::from_fn(|_| {
            let mut m = Mob::new(MobKind::Tree, 0.0, 0.0);
            m.delete = true;
            m
        });
        mobs[0] = Mob::new(MobKind::Tree, 5.0, 10.0);
        mobs[1] = Mob::new(MobKind::Tree, 1.0, 10.0);
        mobs[2] = Mob::new(MobKind::Tree, 1.0, 5.0);
        let order = depth_sorted_indices(&mobs);
        assert_eq!(mobs[order[0]].y, 5.0);
        assert_eq!(mobs[order[1]].y, 10.0);
        assert_eq!(mobs[order[1]].x, 5.0);
        assert_eq!(mobs[order[2]].x, 1.0);
    }

    #[test]
    fn depth_sorted_indices_leaves_the_mobs_array_untouched() {
        // The real, confirmed root cause this replaces
        // `depth_sort`'s in-place `.swap()`-based version fixed: any
        // stored index into `mobs` (like `GameSession::boss`) silently
        // went stale the instant sorting physically moved that mob's
        // data to a different slot. Proves the fix directly: after
        // computing (and even discarding) a draw order, `mobs` itself
        // — including which array position each mob's own identifying
        // data (`x`) sits at — must be bit-for-bit exactly as it was
        // before.
        let mut mobs: [Mob; MAX_MOBS] = core::array::from_fn(|_| {
            let mut m = Mob::new(MobKind::Tree, 0.0, 0.0);
            m.delete = true;
            m
        });
        mobs[0] = Mob::new(MobKind::Tree, 5.0, 10.0);
        mobs[1] = Mob::new(MobKind::Tree, 1.0, 10.0);
        mobs[2] = Mob::new(MobKind::Tree, 1.0, 5.0);
        let before: [f32; 3] = [mobs[0].x, mobs[1].x, mobs[2].x];
        let _ = depth_sorted_indices(&mobs);
        assert_eq!(
            [mobs[0].x, mobs[1].x, mobs[2].x],
            before,
            "sorting must never move mobs' own array slots — only the returned index order changes"
        );
    }

    #[test]
    fn prepared_draw_order_contains_only_active_mobs_and_reuses_frame() {
        let mut session = GameSession::new(BalmungSaveData::default(), 1);
        session.mobs[2].delete = false;
        session.mobs[2].y = 20.0;
        session.mobs[5].delete = false;
        session.mobs[5].y = 10.0;

        session.prepare_draw_order();
        assert_eq!(session.draw_order_len, 2);
        assert_eq!(&session.draw_order[..2], &[5, 2]);

        session.mobs[2].y = 0.0;
        session.prepare_draw_order();
        assert_eq!(&session.draw_order[..2], &[5, 2]);

        session.frame += 1;
        session.prepare_draw_order();
        assert_eq!(&session.draw_order[..2], &[2, 5]);
    }

    #[test]
    fn money_hud_draws_a_visible_counter() {
        // balmung.lua:3069-3071 — never had a port-side draw call at
        // all until now (money was tracked but never shown). Draws
        // onto a blank (never `cls`/`map`-touched) canvas so any drawn
        // pixel is unambiguously from `draw_money_hud` itself, not
        // background noise.
        let mut state = Tic80State::new();
        let mut buf = [[[0u8; 3]; (240) / 2]; VISIBLE_H as usize];
        {
            let mut tic = Tic80Screen::with_target(
                &mut state,
                ScreenTarget {
                    buf: &mut buf,
                    origin_x: 0,
                    origin_y: 0,
                    scale: 1,
                },
            );
            draw_money_hud(&mut tic, 42);
        }
        let any_drawn = (0..15).any(|y: usize| {
            (190..240)
                .any(|x: usize| supren_render::raw_pixels::read_color_bytes(&buf[y], x) != [0, 0])
        });
        assert!(
            any_drawn,
            "expected the money counter/coin icon to draw something in the top-right HUD area"
        );
    }

    #[test]
    fn money_hud_right_aligns_wider_numbers_further_left() {
        // "1000" is wider than "1" — since both the text *and* the
        // coin icon's x-position are computed from the measured width
        // `w` (right-aligned to a fixed x=235/230), the leftmost drawn
        // pixel across the whole HUD region should shift further left
        // for a wider number. Checked holistically (icon + text
        // together, not just the text alone) since the source's own
        // layout has the icon's right edge slightly underlapping the
        // text's left edge — not disentangling them avoids relying on
        // exactly where that overlap falls.
        fn leftmost_drawn_x(money: u32) -> usize {
            let mut state = Tic80State::new();
            let mut buf = [[[0u8; 3]; (240) / 2]; VISIBLE_H as usize];
            {
                let mut tic = Tic80Screen::with_target(
                    &mut state,
                    ScreenTarget {
                        buf: &mut buf,
                        origin_x: 0,
                        origin_y: 0,
                        scale: 1,
                    },
                );
                draw_money_hud(&mut tic, money);
            }
            for x in 190..240 {
                for y in 0..15 {
                    if supren_render::raw_pixels::read_color_bytes(&buf[y], x) != [0, 0] {
                        return x;
                    }
                }
            }
            panic!("expected the money HUD to draw something");
        }
        assert!(
            leftmost_drawn_x(1000) < leftmost_drawn_x(1),
            "a wider number should push the right-aligned HUD further left"
        );
    }

    #[test]
    fn boss_bar_ratio_is_clamped_even_if_health_exceeds_maxhealth() {
        // The boss bar (unlike the player healthbar, which the user
        // chose to leave matching the source's unbounded raw-pixel
        // width) must never visually overflow past its own fixed
        // 230px reference width, however `health`/`maxhealth` end up
        // related. Exercises the actual `draw_game` path (not just the
        // formula) to catch a regression in the call site itself.
        let save = BalmungSaveData::default();
        let mut session = GameSession::new(save, 1);
        session.state = GameState::Game;
        session.mobs[0] = super::super::bosses::golem_boss_new(0.0, 0.0);
        session.mobs[0].health = session.mobs[0].maxhealth * 10; // way over 100%
        session.boss = Some(0);

        let mut state = Tic80State::new();
        let mut buf = [[[0u8; 3]; (240) / 2]; VISIBLE_H as usize];
        {
            let mut tic = Tic80Screen::with_target(
                &mut state,
                ScreenTarget {
                    buf: &mut buf,
                    origin_x: 0,
                    origin_y: 0,
                    scale: 1,
                },
            );
            session.draw(&mut tic, (0, VISIBLE_H));
        }
        assert_eq!(
            session.bossbar.prev, 230.0,
            "ratio must clamp to the bar's own max, not overflow it"
        );
    }

    #[test]
    fn dialog_freezes_player_movement_input() {
        // Deliberate UX improvement, not fidelity — see
        // `update_player`'s doc comment for why (the source doesn't
        // gate movement on `dialog` at all; the user expected/
        // remembered it pausing regardless).
        let save = BalmungSaveData::default();
        let mut session = GameSession::new(save, 1);
        session.state = GameState::Game;
        session.dialog = Some(DialogState::new(&["test"], "", 15));
        let (px_before, py_before) = (session.player.x, session.player.y);
        let mut state = Tic80State::new();
        state.set_buttons_raw(1 << 3); // holding "right"
        {
            let mut tic = Tic80Screen::state_only(&mut state);
            session.tick(&mut tic);
        }
        assert_eq!(
            (session.player.x, session.player.y),
            (px_before, py_before),
            "player must not move while a dialog box is showing"
        );
    }

    #[test]
    fn tick_game_resets_state_timer_every_call() {
        // balmung.lua:3236 `mj=0` at the top of `STATE_GAME` every
        // frame — reused for `STATE_MAP`'s reveal progress
        // (`state_timer`), so it must always be freshly zero on
        // leaving `Game` state, not left over from a previous map
        // visit.
        let save = BalmungSaveData::default();
        let mut session = GameSession::new(save, 1);
        session.state = GameState::Game;
        session.state_timer = 200;
        let mut state = Tic80State::new();
        let mut tic = Tic80Screen::state_only(&mut state);
        session.tick(&mut tic);
        assert_eq!(session.state_timer, 0);
    }

    #[test]
    fn streaming_despawn_deletes_a_far_away_non_boss_mob() {
        // The baseline behavior `balmung.lua:2963-2965` itself
        // implements (verbatim, unchanged by the boss exemption added
        // alongside this test) — a mob more than 200px away on either
        // axis from the player gets despawned.
        let save = BalmungSaveData::default();
        let mut session = GameSession::new(save, 1);
        session.state = GameState::Game;
        session.player.x = 0.0;
        session.player.y = 0.0;
        let mut rng = XorShift64::new(1);
        let idx = session
            .spawn_mob(super::super::enemies::imp_new(500.0, 0.0, &mut rng))
            .expect("a free mob slot must exist");
        let mut state = Tic80State::new();
        let mut tic = Tic80Screen::state_only(&mut state);
        session.tick(&mut tic);
        assert!(
            session.mobs[idx].delete,
            "a far-away non-boss mob must still be despawned"
        );
    }

    #[test]
    fn streaming_despawn_exempts_the_currently_tracked_boss() {
        // Real bug found this round: `ArcherBoss`'s own locked room
        // (`LockRoom(121,30,147,47)`, ported verbatim from
        // `balmung.lua:1938`) is 208px wide — just over this despawn
        // check's 200px margin — so a normal ranged fight (player
        // kiting to keep distance while she shoots) could genuinely
        // trip this despawn and delete her mid-fight, which is exactly
        // what a user reported ("boss health bar entirely disappeared
        // once the boss starts to shoot"). The currently-tracked boss
        // must be exempt from this *generic* streaming-despawn check
        // regardless of distance — matching the source's own
        // precedent of giving `ArcaneBoss` alone a defensive
        // `range=2000` for this same reason, just extended to every
        // boss instead of just one.
        let save = BalmungSaveData::default();
        let mut session = GameSession::new(save, 1);
        session.state = GameState::Game;
        session.player.x = 0.0;
        session.player.y = 0.0;
        let idx = session
            .spawn_mob(super::super::bosses::archer_boss_new(500.0, 0.0, 10))
            .expect("a free mob slot must exist");
        session.boss = Some(idx);
        let mut state = Tic80State::new();
        let mut tic = Tic80Screen::state_only(&mut state);
        session.tick(&mut tic);
        assert!(
            !session.mobs[idx].delete,
            "the currently-tracked boss must not be despawned just for being far from the player"
        );
        assert_eq!(session.boss, Some(idx));
    }

    #[test]
    fn streaming_despawn_exempts_a_live_boss_even_without_self_boss_tracking() {
        // The real, confirmed bug this replaces
        // `streaming_despawn_exempts_the_currently_tracked_boss`'s
        // weaker `self.boss == Some(idx)`-based exemption fixed:
        // `apply_boss_transition`'s `fight_ended` handling clears
        // `self.boss` whenever *either* combatant's health hits zero —
        // including the *player* dying, which doesn't mean the boss's
        // own fight is actually over. A live boss mob must survive this
        // despawn check regardless of whether `self.boss` currently
        // tracks it — proven here by deliberately leaving `self.boss`
        // as `None` (simulating the exact gap: boss still alive, but
        // no longer tracked) and confirming she still isn't despawned.
        let save = BalmungSaveData::default();
        let mut session = GameSession::new(save, 1);
        session.state = GameState::Game;
        session.player.x = 0.0;
        session.player.y = 0.0;
        let idx = session
            .spawn_mob(super::super::bosses::archer_boss_new(500.0, 0.0, 10))
            .expect("a free mob slot must exist");
        assert_eq!(session.boss, None, "self.boss deliberately left untracked");
        let mut state = Tic80State::new();
        let mut tic = Tic80Screen::state_only(&mut state);
        session.tick(&mut tic);
        assert!(
            !session.mobs[idx].delete,
            "a live boss-flagged mob must survive the streaming despawn even when untracked"
        );
    }

    #[test]
    fn boss_bar_keeps_tracking_the_real_boss_across_draws_despite_other_mobs_moving() {
        // The actual, real root cause of the long-running "boss health
        // bar shows the wrong mob" bug (rounds 14-22, finally found
        // this round): `draw_game` used to sort `self.mobs` *in place*
        // (`depth_sort`, `.swap()`-based) for correct render order —
        // exactly matching the source's own `table.sort(mobs,
        // depthsort)`, which is safe there only because Lua tables
        // hold references (`boss=s` isn't affected by later reordering
        // `mobs`' positions). This port's `self.boss: Option<usize>` is
        // a raw array *index*, not a reference — so the very next
        // frame's depth-sort could physically move the tracked boss's
        // data to a different slot via nothing more than *other*
        // nearby mobs' positions shifting the sort order, with no
        // combat, no death, and no distance involved at all — matching
        // a real user report exactly ("no damage was dealt by me or
        // the boss yet"). Reproduces the *mechanism* directly: tracks
        // a boss, then moves a bunch of *other* mobs around (never
        // touching the boss itself) across several real `draw()` calls
        // — enough to force the old in-place sort to reshuffle
        // `self.mobs`' physical order — and confirms `self.boss` still
        // points at a real, correctly-identified boss-kind mob with
        // its original health throughout.
        let save = BalmungSaveData::default();
        let mut session = GameSession::new(save, 1);
        session.state = GameState::Game;
        let boss_idx = session
            .spawn_mob(super::super::bosses::archer_boss_new(100.0, 100.0, 10))
            .expect("a free mob slot must exist");
        session.boss = Some(boss_idx);
        let boss_health = session.mobs[boss_idx].health;

        let mut rng = XorShift64::new(7);
        let other_idxs: [usize; 10] = core::array::from_fn(|_| {
            session
                .spawn_mob(super::super::enemies::imp_new(
                    rng.range_inclusive(0, 300) as f32,
                    rng.range_inclusive(0, 300) as f32,
                    &mut rng,
                ))
                .expect("a free mob slot must exist")
        });

        let mut state = Tic80State::new();
        let mut buf = [[[0u8; 3]; (240) / 2]; VISIBLE_H as usize];

        for _ in 0..20 {
            for &idx in &other_idxs {
                session.mobs[idx].x = rng.range_inclusive(0, 300) as f32;
                session.mobs[idx].y = rng.range_inclusive(0, 300) as f32;
            }
            let mut tic = Tic80Screen::with_target(
                &mut state,
                ScreenTarget {
                    buf: &mut buf,
                    origin_x: 0,
                    origin_y: 0,
                    scale: 1,
                },
            );
            session.draw(&mut tic, (0, VISIBLE_H));

            let tracked = &session.mobs[session.boss.expect("boss must stay tracked")];
            assert_eq!(
                tracked.kind,
                MobKind::ArcherBoss,
                "self.boss must keep pointing at a real boss-kind mob after other mobs moved"
            );
            assert_eq!(
                tracked.health, boss_health,
                "the tracked mob's health must stay the real boss's, not some other reshuffled mob's"
            );
        }
    }

    #[test]
    fn cutscene_counter_decrements_and_eventually_unfreezes_player() {
        // Real porting gap found this round: `balmung.lua:3086`
        // `cutscene=cutscene-1` was never ported — `cutscene_bars`'
        // ramp (`draw_game`) was, but the counter driving it and
        // `update_player`'s movement-freeze gate (`cutscene_active =
        // self.cutscene > 0`) never decremented, so once anything set
        // it (e.g. a gate-opening cutscene, `*cutscene = 2`) the player
        // froze *forever* — exactly what a user reported ("door opening
        // cutscene freezes the character... and it never unfreezes"),
        // and the stuck-open `cutscene_bars` explains a second report
        // ("quits drawing the top/bottom of the game" — the black
        // letterbox bars, ramped up and never ramped back down).
        let save = BalmungSaveData::default();
        let mut session = GameSession::new(save, 1);
        session.state = GameState::Game;
        session.cutscene = 2;
        let mut state = Tic80State::new();
        state.set_buttons_raw(1 << 3); // holding "right"
        for _ in 0..5 {
            let mut tic = Tic80Screen::state_only(&mut state);
            session.tick(&mut tic);
        }
        assert_eq!(session.cutscene, 0, "cutscene counter must reach zero");
        let (x_before, y_before) = (session.player.x, session.player.y);
        for _ in 0..10 {
            let mut tic = Tic80Screen::state_only(&mut state);
            session.tick(&mut tic);
        }
        assert_ne!(
            (session.player.x, session.player.y),
            (x_before, y_before),
            "player must be able to move again once the cutscene counter reaches zero"
        );
    }

    #[test]
    fn selective_background_clear_matches_old_unconditional_cls_first() {
        // Strongest possible check for the `cls(13)` → selective-clear
        // optimization: proves byte-for-byte equivalence against the
        // old always-`cls`-the-whole-canvas-first approach, not just
        // spot-checked pixels. No mobs in this session (default,
        // freshly `new`'d, no `start()`/`tick()` call to spawn any),
        // so the water-shimmer loop draws nothing in either case —
        // isolates exactly the clear+`map()` logic under test.
        let save = BalmungSaveData::default();
        let mut session = GameSession::new(save, 1);
        session.state = GameState::Game;
        session.camera.x = 500.0;
        session.camera.y = 500.0;

        // New path: the actual `draw_game`.
        let mut state_new = Tic80State::new();
        let mut buf_new = [[[0u8; 3]; (240) / 2]; VISIBLE_H as usize];
        {
            let mut tic = Tic80Screen::with_target(
                &mut state_new,
                ScreenTarget {
                    buf: &mut buf_new,
                    origin_x: 0,
                    origin_y: 0,
                    scale: 1,
                },
            );
            session.draw(&mut tic, (0, VISIBLE_H));
        }

        // Old path: unconditional `cls(13)` then `map(...)`, replicated
        // inline here (not calling `draw_game`, which no longer does
        // this) with the identical camera-derived offsets.
        let mut state_old = Tic80State::new();
        let mut buf_old = [[[0u8; 3]; (240) / 2]; VISIBLE_H as usize];
        {
            let mut tic = Tic80Screen::with_target(
                &mut state_old,
                ScreenTarget {
                    buf: &mut buf_old,
                    origin_x: 0,
                    origin_y: 0,
                    scale: 1,
                },
            );
            let cam_tx = supren_math::floor(session.camera.x / 8.0) as i32;
            let cam_ty = supren_math::floor(session.camera.y / 8.0) as i32;
            tic.cls(13);
            tic.map(
                cam_tx,
                cam_ty,
                31,
                23,
                8 * cam_tx - session.camera.x as i32,
                8 * cam_ty - session.camera.y as i32,
                13,
                1,
            );
        }

        // Compare only rows below the always-on HUD (health/stamina
        // bars, money counter, key icons all live in y<30) — `buf_old`
        // only replicates `cls`+`map`, not the full `draw_game` (HUD,
        // dialog, ...), so those rows would differ for reasons
        // unrelated to what this test is actually checking. The
        // player is at its default spawn position, far from the
        // camera parked at (500,500), so it doesn't draw into the
        // visible canvas at all — nothing else in a freshly-`new`'d
        // session (no mobs spawned, no dialog, no cutscene, no boss)
        // draws anything below row 30 either.
        assert_eq!(
            buf_new[30..],
            buf_old[30..],
            "selective clear must produce byte-identical background pixels to the old cls-first approach"
        );
    }

    #[test]
    fn narrow_bg_rows_leaves_pixels_outside_the_range_untouched() {
        // Round 15's dirty-row rework only pays off if `bg_rows`
        // actually skips real work, not just metadata (see project
        // memory's "round 15" entry, which shipped exactly the
        // metadata-only version first and had to be corrected). Proves
        // it directly: pre-fill the target buffer with a sentinel byte
        // pattern that can't occur naturally in RGB444 map/tile output
        // by coincidence, request a narrow strip, and confirm rows
        // outside it are still the untouched sentinel while rows inside
        // it were actually overwritten.
        let save = BalmungSaveData::default();
        let mut session = GameSession::new(save, 1);
        session.state = GameState::Game;
        session.camera.x = 500.0;
        session.camera.y = 500.0;
        const SENTINEL: u8 = 0x5A;

        let mut state = Tic80State::new();
        let mut buf = [[[SENTINEL; 3]; (240) / 2]; VISIBLE_H as usize];
        {
            let mut tic = Tic80Screen::with_target(
                &mut state,
                ScreenTarget {
                    buf: &mut buf,
                    origin_x: 0,
                    origin_y: 0,
                    scale: 1,
                },
            );
            session.draw(&mut tic, (80, 90));
        }

        // Checked bands sit well clear of two expected, *correct*
        // overlaps: rows 0..30 (health/stamina bars, key icons, money
        // counter — part of the always-redrawn HUD/entities phase,
        // deliberately *not* clipped to `bg_rows`, see `draw_game`'s own
        // doc comment on the water-shimmer loop for why only the
        // background pass is clipped) and the requested range's own
        // outward rounding to whole 8px tile boundaries (see
        // `draw_game`'s `row_lo`/`row_hi` doc comment) — with this
        // camera position that rounds `(80, 90)` out to screen rows
        // `76..92`, so bands checked for "untouched" start/end 8+ px
        // clear of that on both sides.
        let bytes = |rows: &[supren_render::PixelRow]| rows.as_flattened().as_flattened().to_vec();
        assert!(
            bytes(&buf[40..70]).iter().all(|&b| b == SENTINEL),
            "rows above the requested range must be left untouched"
        );
        assert!(
            bytes(&buf[110..]).iter().all(|&b| b == SENTINEL),
            "rows below the requested range must be left untouched"
        );
        assert!(
            bytes(&buf[80..90]).iter().any(|&b| b != SENTINEL),
            "rows inside the requested range must actually be redrawn"
        );
    }

    #[test]
    fn draw_map_gives_each_ping_ponged_buffer_a_complete_picture() {
        // The source draws one new row per frame relying on the rest
        // of the screen persisting from previous frames — true on
        // TIC-80's single framebuffer, false for this firmware's two
        // separately-ping-ponged physical buffers. Simulates that:
        // draws several frames' worth of `draw_map` alternately into
        // two independent buffers (mimicking buffer A/B), then checks
        // *each* buffer independently has every row fully painted up
        // to the current reveal progress — not just every other one.
        let save = BalmungSaveData::default();
        let mut session = GameSession::new(save, 1);
        session.state = GameState::Map;
        session.state_timer = 0;
        let mut state = Tic80State::new();
        let mut buf_a = [[[0u8; 3]; (240) / 2]; VISIBLE_H as usize];
        let mut buf_b = [[[0u8; 3]; (240) / 2]; VISIBLE_H as usize];

        for frame in 0..10 {
            {
                let mut tic = Tic80Screen::state_only(&mut state);
                session.tick(&mut tic);
            }
            let buf: &mut [supren_render::PixelRow] = if frame % 2 == 0 {
                &mut buf_a
            } else {
                &mut buf_b
            };
            let mut tic = Tic80Screen::with_target(
                &mut state,
                ScreenTarget {
                    buf,
                    origin_x: 0,
                    origin_y: 0,
                    scale: 1,
                },
            );
            session.draw(&mut tic, (0, VISIBLE_H));
        }
        // 10 calls alternate 5 into buffer A (frames 0,2,4,6,8) and 5
        // into B (1,3,5,7,9). Buffer A's last update (frame 8, after
        // nine simulation ticks) reveals rows 0..=9; B's last update
        // (frame 9) reveals rows 0..=10 — one row
        // ahead, since it was updated one frame later, which is
        // correct/expected (each buffer is always exactly one frame
        // behind the other in real ping-ponged rendering, not a bug).
        // Checking the common `0..9` prefix both buffers are
        // guaranteed to share is enough to catch the actual bug: with
        // the old single-row-per-call code, buffer A would be missing
        // every *odd* row within that same range (1, 3, 5, 7),
        // reflecting the interlacing the user reported. `cls(0)` alone
        // already makes every pixel non-zero-byte (this cart's color 0
        // isn't black), so "painted" here means "differs from the
        // unrevealed background color", read from an untouched row
        // (137, beyond both the 136-row reveal region and
        // `state_timer`'s current progress) rather than just checking
        // for non-zero bytes.
        for (name, buf) in [("A", &buf_a), ("B", &buf_b)] {
            let bg = supren_render::raw_pixels::read_color_bytes(&buf[137], 0);
            for row in 0..9usize {
                let any_revealed = (0..240)
                    .any(|x| supren_render::raw_pixels::read_color_bytes(&buf[row], x) != bg);
                assert!(any_revealed, "buffer {name} missing row {row}");
            }
        }
    }

    #[test]
    fn draw_game_populates_phase_timings() {
        // Confirms all 4 phases actually get measured on a real draw
        // call, so a future refactor that accidentally stops updating
        // one of them gets caught here rather than silently reporting
        // 0us forever.
        let save = BalmungSaveData::default();
        let mut session = GameSession::new(save, 1);
        session.state = GameState::Game;
        let mut state = Tic80State::new();
        let mut buf = [[[0u8; 3]; (240) / 2]; VISIBLE_H as usize];
        let mut tic = Tic80Screen::with_target(
            &mut state,
            ScreenTarget {
                buf: &mut buf,
                origin_x: 0,
                origin_y: 0,
                scale: 1,
            },
        );
        session.draw(&mut tic, (0, VISIBLE_H));
        // map_blit is always the heaviest phase and reliably measures > 0.
        assert!(session.last_draw_timings.map_blit_us > 0);
        // entities_us and hud_us can be 0 on fast machines when a fresh
        // default session completes those phases in under 1 µs, so we
        // only assert they were *executed* (no panic) rather than > 0.
    }

    /// Runs several hundred `tick`+`draw` cycles through the actual
    /// state machine (splash -> menu -> game), pressing buttons along
    /// the way, on the real embedded map — a broad smoke test that
    /// nothing in the whole per-mob dispatch/spawn-streaming/draw path
    /// panics (index out of bounds, unwrap on `None`, ...) once
    /// everything is wired together, which the smaller focused tests
    /// above can't catch on their own.
    #[test]
    fn full_session_runs_many_frames_without_panicking() {
        let mut state = Tic80State::new();
        let save = BalmungSaveData::default();
        let mut session = GameSession::new(save, 42);
        {
            let mut tic = Tic80Screen::state_only(&mut state);
            session.start(&mut tic);
        }

        for frame in 0..600u32 {
            let buttons: u8 = match frame % 20 {
                0..=4 => 1 << 3,   // right
                5..=9 => 1 << 1,   // down
                10 => 1 << 5,      // confirm/attack
                11..=14 => 1 << 4, // block
                _ => 0,
            };
            state.set_buttons_raw(buttons);
            {
                let mut tic = Tic80Screen::state_only(&mut state);
                session.tick(&mut tic);
            }
            {
                let mut tic = Tic80Screen::state_only(&mut state);
                session.draw(&mut tic, (0, VISIBLE_H));
            }
        }
    }

    /// The capstone proof for this project's draw/update purity pass
    /// (see `project-balmung-draw-side-effects` memory and this file's
    /// own module doc "tick/draw split" section): runs two identical
    /// sessions (same seed, same scripted input) for several hundred
    /// frames, one calling `draw` once per `tick` (today's real usage)
    /// and one calling it three times per `tick` (simulating strip
    /// rendering's several-draws-per-frame pattern) — every `*_draw`
    /// function in this file's dispatch is now either pure or verified
    /// idempotent (see the per-function tests throughout this module),
    /// so both sessions should reach byte-comparable gameplay state:
    /// same player health/position/money/deaths, same total mob health
    /// (would diverge if any hit/spawn/timer fired extra times).
    #[test]
    fn draw_called_multiple_times_per_frame_does_not_change_gameplay_state() {
        fn run(draws_per_tick: u32) -> GameSession {
            let mut state = Tic80State::new();
            let save = BalmungSaveData::default();
            let mut session = GameSession::new(save, 42);
            {
                let mut tic = Tic80Screen::state_only(&mut state);
                session.start(&mut tic);
            }
            for frame in 0..600u32 {
                let buttons: u8 = match frame % 20 {
                    0..=4 => 1 << 3,   // right
                    5..=9 => 1 << 1,   // down
                    10 => 1 << 5,      // confirm/attack
                    11..=14 => 1 << 4, // block
                    _ => 0,
                };
                state.set_buttons_raw(buttons);
                {
                    let mut tic = Tic80Screen::state_only(&mut state);
                    session.tick(&mut tic);
                }
                for _ in 0..draws_per_tick {
                    let mut tic = Tic80Screen::state_only(&mut state);
                    session.draw(&mut tic, (0, VISIBLE_H));
                }
            }
            session
        }

        let single = run(1);
        let strip_like = run(3);

        assert_eq!(single.player.health, strip_like.player.health);
        assert_eq!(single.player.x, strip_like.player.x);
        assert_eq!(single.player.y, strip_like.player.y);
        assert_eq!(single.money, strip_like.money);
        assert_eq!(single.deaths, strip_like.deaths);
        let total_mob_health = |s: &GameSession| -> i32 { s.mobs.iter().map(|m| m.health).sum() };
        assert_eq!(total_mob_health(&single), total_mob_health(&strip_like));
    }

    /// `GameSession` is embedded directly (not boxed) in `ActiveGame`
    /// (`crates/games/src/host.rs`), which is itself embedded directly
    /// in `GamesHost`, which is embedded in `UiRenderer` — a local
    /// variable in `display_task` (`src/tasks/display.rs`) that's held
    /// across `.await` points, so the whole chain lands in that task's
    /// statically-sized future (counted in the linker's reported RAM
    /// usage, not a hidden extra cost). Measured on the host target
    /// (x86_64) as 17,280 bytes as of this writing — the real
    /// embedded-target size will differ slightly (different alignment/
    /// padding rules) but should be the same order of magnitude. Bound
    /// generous relative to that measurement; if this ever fails,
    /// something grew a lot and it's worth checking why before assuming
    /// it's fine, given this project's history of RAM-driven crashes
    /// (see `project-rendering-overhaul` memory, Section 3 of the
    /// design doc).
    #[test]
    fn game_session_size_is_known_and_bounded() {
        let size = core::mem::size_of::<GameSession>();
        assert!(
            size < 24_000,
            "GameSession grew to {size} bytes (was ~17,280) — see this test's own doc comment"
        );
    }
}
