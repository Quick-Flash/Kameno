/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Balmung — a 1:1 port of the TIC-80 game of the same name (a
//! full-color, open-world action-adventure). Self-contained lifecycle
//! wired into `GamesHost` via `BalmungLive`, same pattern as
//! Celeste/Arduventure/Ardynia.
//!
//! Phases 1-8 are done (skeleton, data, `Tic80` platform, core
//! structs, mob/projectile/effect behaviors, player, game state
//! machine, save/flash integration — see `project-balmung-port` memory
//! for the full history). `BalmungLive` owns a real
//! [`game::GameSession`] and [`renderer::Tic80State`], seeded from
//! `GamesHost`'s persisted [`save::BalmungSaveData`] the same way
//! Arduventure/Ardynia are — `take_pending_save` drains it back out
//! whenever it's changed since the last drain, for the display task to
//! write to flash.
//!
//! Also see `game.rs`'s module doc for the
//! font-rendering and other documented gaps.

use crate::host::{HostRequest, UpdateOutput};
#[cfg(test)]
use crate::input::ButtonAction;
use crate::input::apply_raw_menu_overrides;
use crate::plugin::GameControls;
use save::BalmungSaveData;

pub mod bosses;
pub mod camera;
pub mod data;
pub mod effect;
pub mod enemies;
pub mod font;
pub mod game;
pub mod mob;
pub mod npc;
pub mod physics;
pub mod player;
pub mod projectile;
pub mod renderer;
pub mod save;
pub mod tic80;
pub mod util;
pub mod world_objects;

/// balmung.lua's TIC-80 button indices this port actually uses (0-3
/// d-pad, 4/5 attack+block, 7 map-toggle — see the port plan's Input
/// Mapping table; button 6/X is unused).
const BTN_UP: u8 = 1 << 0;
const BTN_DOWN: u8 = 1 << 1;
const BTN_LEFT: u8 = 1 << 2;
const BTN_RIGHT: u8 = 1 << 3;
const BTN_A: u8 = 1 << 4;
const BTN_B: u8 = 1 << 5;
const BTN_Y: u8 = 1 << 7;

/// Only resident while Balmung is the active game.
pub struct BalmungLive {
    tic_state: renderer::Tic80State,
    session: game::GameSession,
    /// Currently-held button bitmask, latched by `handle_input` and
    /// re-asserted into `tic_state` every `tick` (not only when
    /// `handle_input` fires) — needed so `Tic80::btnp`'s edge
    /// detection ages `prev_buttons` correctly every frame regardless
    /// of whether a fresh input event arrived that frame (see
    /// `Tic80State::set_buttons_raw`'s own doc comment).
    buttons: u8,
    /// Snapshot of `session.save` as of the last `take_pending_save`
    /// drain — compared (via `BalmungSaveData`'s own `PartialEq`)
    /// against the live value to decide whether a write is due, rather
    /// than threading a manual dirty flag through every one of
    /// `game.rs`'s many save-mutating call sites (pickups, shop
    /// purchases, checkpoints, respawns, boss defeats, ...). Cheap: the
    /// struct is a few dozen bytes.
    last_saved: BalmungSaveData,
    /// Wall-clock deadline for the next 60 Hz simulation step — see
    /// `tick`'s doc comment. `None` until the first `tick` call, same
    /// as Celeste's `next_tick_ms`.
    next_tick_ms: Option<u64>,
    /// Per-display-buffer dirty-row tracking state (index 0/1 = the
    /// firmware's two ping-ponged framebuffers) — see `draw`'s doc
    /// comment. `None` until that buffer's first draw.
    dirty_state: [Option<DirtyState>; 2],
    /// Frame-level strip state. Computed once before strip rendering so
    /// every strip uses identical dirty inputs and only first strip
    /// commits buffer history.
    prepared_draw: Option<PreparedDraw>,
    prepared_pending: bool,
    /// Last overview-map reveal step sent to panel GRAM. Panel retains
    /// older rows, so later frames only need newly revealed row.
    map_rendered_timer: Option<u64>,
    /// Monotonic counter incremented each time physics advances,
    /// used by the renderer to skip strip rendering on idle frames.
    tick_stamp: u32,
}

/// One display buffer's dirty-row bookkeeping — see `BalmungLive::draw`.
/// This is a second attempt at what round 6 (see project memory)
/// tried and had to fully revert: that version tracked `camera` and
/// entity rows but not the day/night palette, so during any
/// transition window the reported dirty range was silently wrong.
/// `palette_signature` closes that gap using actual RGB565 output.
#[derive(Clone, Copy, Debug)]
struct DirtyState {
    /// Rounded camera position as of this buffer's last draw.
    camera: (i32, i32),
    palette_signature: u32,
    animation_phase: u64,
    map_revision: u32,
    /// `GameSession::draw`'s content-only row range as of this
    /// buffer's last draw — unioned into the *next* draw's range so a
    /// sprite's now-vacated old position (last drawn into *this*
    /// buffer) still gets repainted, not just its new one.
    content_rows: (i32, i32),
}

#[derive(Clone, Copy, Debug)]
struct PreparedDraw {
    back_idx: usize,
    camera: (i32, i32),
    palette_signature: u32,
    any_anim: bool,
    animation_phase: u64,
    map_revision: u32,
    previous: Option<DirtyState>,
    bg_rows: (i32, i32),
    dirty_rows: Option<(i32, i32)>,
    planned_dirty_rows: (i32, i32),
}

impl BalmungLive {
    pub unsafe fn init_session(destination: *mut Self, save: &BalmungSaveData, seed: u64) {
        unsafe {
            renderer::Tic80State::init_in_place(core::ptr::addr_of_mut!((*destination).tic_state));
            game::GameSession::init_in_place(
                core::ptr::addr_of_mut!((*destination).session),
                *save,
                seed,
            );
            core::ptr::addr_of_mut!((*destination).buttons).write(0);
            core::ptr::addr_of_mut!((*destination).last_saved).write(*save);
            core::ptr::addr_of_mut!((*destination).next_tick_ms).write(None);
            core::ptr::addr_of_mut!((*destination).dirty_state).write([None, None]);
            core::ptr::addr_of_mut!((*destination).prepared_draw).write(None);
            core::ptr::addr_of_mut!((*destination).prepared_pending).write(false);
            core::ptr::addr_of_mut!((*destination).map_rendered_timer).write(None);
            core::ptr::addr_of_mut!((*destination).tick_stamp).write(0);
        }
    }

    /// Constructs `Self` as one struct-literal *tail expression* — no
    /// named local, no `.start()` call inside. `Self` is ~49 KB
    /// (`Tic80State` alone owns a ~32 KB mutable copy of the world map,
    /// necessarily owned since it's mutated at runtime — see that
    /// type's own doc comment), and `BalmungLive` is embedded directly
    /// (not `Box`ed) in `ActiveGame`/`GamesHost`, which lives inside
    /// `UiRenderer` — a local held across `.await` points in
    /// `display_task`, so this value's *final* resting place is already
    /// pre-allocated static/task-future storage, not a problem on its
    /// own. The problem is *getting there*: any named local of this
    /// size that needs a stable address (which a `&mut self` method
    /// call like the old in-`new()` `.start()` requires) forces the
    /// compiler to materialize a full extra copy somewhere first — a
    /// real crash on this project's small, no-debug-probe embedded
    /// targets (confirmed by a real investigation, see
    /// `project-balmung-draw-side-effects` memory — a stack overflow
    /// here is silent: no panic, no defmt, just a frozen display and
    /// dead input).
    ///
    /// Callers **must** call [`BalmungLive::start`] once, and *only*
    /// through a `&mut` reference into wherever this value's final home
    /// already is (e.g. `&mut self.active` after the `ActiveGame::
    /// Balmung(BalmungLive::new(..))` assignment already landed) — never
    /// on a local returned from `new` and then moved again. See
    /// `GamesHost::enter_game`'s `Balmung` arm for the real usage.
    pub fn new(save: &BalmungSaveData, seed: u64) -> Self {
        Self {
            tic_state: renderer::Tic80State::new(),
            last_saved: *save,
            session: game::GameSession::new(*save, seed),
            buttons: 0,
            next_tick_ms: None,
            dirty_state: [None, None],
            prepared_draw: None,
            prepared_pending: false,
            map_rendered_timer: None,
            tick_stamp: 0,
        }
    }

    /// First-time world population — see `GameSession::start`'s own
    /// doc comment. Must be called once after `new`, through a `&mut`
    /// reference into the value's already-final location — see `new`'s
    /// own doc comment for why this is a separate step instead of being
    /// folded into construction.
    pub fn start(&mut self) {
        let mut tic = renderer::Tic80Screen::state_only(&mut self.tic_state);
        self.session.start(&mut tic);
        self.last_saved = self.session.save;
    }

    /// Test-only accessor (crate-visible) — `session` itself stays
    /// private to keep this module's own invariants (e.g. `start`
    /// having actually run) from being bypassed by other modules.
    #[cfg(test)]
    pub(crate) fn session(&self) -> &game::GameSession {
        &self.session
    }

    pub fn is_frozen(&self) -> bool {
        false
    }

    pub fn visual_key(&self, _now_ms: u64) -> u64 {
        if self.session.state == game::GameState::Map {
            return (1u64 << 63) | self.session.state_timer.min(136);
        }
        self.session.frame
    }

    /// Per-phase render timing — see `game::DrawPhaseTimings`'s own
    /// doc comment.
    pub fn last_draw_timings(&self) -> game::DrawPhaseTimings {
        self.session.last_draw_timings
    }

    /// Drains the pending save (if `session.save` changed since the
    /// last drain). Returns the current save data for the host to
    /// persist to flash — same shape as `ArdyniaLive::take_pending_save`.
    pub fn take_pending_save(&mut self) -> Option<BalmungSaveData> {
        if self.session.save != self.last_saved {
            self.last_saved = self.session.save;
            Some(self.session.save)
        } else {
            None
        }
    }

    pub fn handle_input(&mut self, c: &GameControls) -> UpdateOutput {
        if c.cancel_pressed() {
            return UpdateOutput {
                redraw: false,
                request: HostRequest::Quit,
            };
        }
        let mut controls = c.raw;
        if matches!(self.session.state, game::GameState::Menu) {
            apply_raw_menu_overrides(&mut controls, c.up, c.down, c.center, c.b, c.encoder);
        }
        let mut raw = 0u8;
        if controls.up {
            raw |= BTN_UP;
        }
        if controls.down {
            raw |= BTN_DOWN;
        }
        if controls.left {
            raw |= BTN_LEFT;
        }
        if controls.right {
            raw |= BTN_RIGHT;
        }
        if controls.a {
            raw |= BTN_A;
        }
        if controls.b {
            raw |= BTN_B;
        }
        if controls.y {
            raw |= BTN_Y;
        }
        self.buttons = raw;
        UpdateOutput {
            redraw: false,
            request: HostRequest::None,
        }
    }

    /// Steps the simulation at TIC-80's fixed 60 Hz rate, independent of
    /// how often the caller polls. `game::GameSession::tick` is a 1:1
    /// port of the Lua `TIC()` callback — every physics/timer constant
    /// (gravity, speeds, `state_timer`, `hregen`, ...) assumes exactly
    /// one `tick` per 1/60 s of simulated time. The render/game-tick
    /// loop that calls this shares a single `target_fps` setting
    /// (60-120 Hz, see `crates/supren-core/src/settings.rs`) with the
    /// display task, so a call rate above 60 Hz would otherwise run the
    /// game faster than intended — same problem Celeste's `advance()`
    /// solves, same fixed-accumulator fix here (60 Hz instead of
    /// Celeste's 30 Hz), including the catch-up cap so a brief stall
    /// doesn't produce slow motion, and a resync (instead of a bursting
    /// backlog) if it falls further behind than that.
    pub fn tick(&mut self, now_ms: u64) -> HostRequest {
        const FRAME_MS: u64 = 17; // ~58.8 Hz, closest integer-ms cadence to 60 Hz.
        const MAX_CATCHUP_FRAMES: u8 = 4;

        let mut deadline = *self.next_tick_ms.get_or_insert(now_ms + FRAME_MS);
        let mut caught_up = 0;
        while now_ms >= deadline && caught_up < MAX_CATCHUP_FRAMES {
            self.tic_state.set_buttons_raw(self.buttons);
            let mut tic = renderer::Tic80Screen::state_only(&mut self.tic_state);
            self.session.tick(&mut tic);
            deadline += FRAME_MS;
            caught_up += 1;
        }
        if now_ms >= deadline {
            deadline = now_ms + FRAME_MS;
        }
        self.next_tick_ms = Some(deadline);
        if caught_up > 0 {
            self.tick_stamp = self.tick_stamp.wrapping_add(1);
        }
        HostRequest::None
    }

    /// Monotonic frame counter for render gating.
    pub fn stamp(&self) -> u32 {
        self.tick_stamp
    }

    pub fn strip_dirty_regions(&mut self, display_h: i32) -> [Option<(i32, i32)>; 3] {
        let origin_y = (display_h - renderer::VISIBLE_H) / 2;
        if self.session.state != game::GameState::Map {
            self.map_rendered_timer = None;
            self.prepare_draw(0);
            let rows = self
                .prepared_draw
                .map_or((0, renderer::VISIBLE_H), |p| p.planned_dirty_rows);
            return [Some((origin_y + rows.0, origin_y + rows.1)), None, None];
        }

        let timer = self.session.state_timer.min(136);
        match self.map_rendered_timer {
            None => [Some((origin_y, origin_y + renderer::VISIBLE_H)), None, None],
            Some(previous) if timer == previous => [None, None, None],
            // Completion adds player marker and prompt in several rows.
            Some(_) if timer >= 136 => {
                [Some((origin_y, origin_y + renderer::VISIBLE_H)), None, None]
            }
            Some(_) => [
                Some((origin_y + timer as i32, origin_y + timer as i32 + 1)),
                None,
                None,
            ],
        }
    }
}

mod render_impl {
    use super::renderer::{ScreenTarget, Tic80Screen, VISIBLE_H};
    use super::{BalmungLive, DirtyState, PreparedDraw};

    impl BalmungLive {
        /// Compute and cache `bg_rows` once per frame, before strip
        /// rendering begins. Strip rendering calls [`draw`] multiple
        /// times (once per strip); without this, the second call would
        /// read its own just-written `dirty_state` and incorrectly
        /// narrow `bg_rows`. Call once before the first [`draw`] of a
        /// frame; replaced by next frame's `prepare_draw` call.
        pub fn prepare_draw(&mut self, back_idx: usize) {
            if self.prepared_pending {
                return;
            }
            self.session.last_draw_timings = super::game::DrawPhaseTimings::default();
            self.session.prepare_draw_order();
            let camera_now = (self.session.camera.x as i32, self.session.camera.y as i32);
            let palette_signature = self.tic_state.palette_signature();
            let cam_tx = libm::floorf(self.session.camera.x / 8.0) as i32;
            let cam_ty = libm::floorf(self.session.camera.y / 8.0) as i32;
            let any_anim_now = {
                let tic = Tic80Screen::state_only(&mut self.tic_state);
                self.session.any_animated_tile_visible(&tic, cam_tx, cam_ty)
            };
            let animation_phase = self.session.frame / 15;
            let map_revision = self.tic_state.map_revision();
            let content_now = self.session.content_dirty_rows();

            let prev = self.dirty_state[back_idx];
            let bg_rows = match prev {
                Some(p)
                    if (!any_anim_now || p.animation_phase == animation_phase)
                        && p.camera == camera_now
                        && p.map_revision == map_revision
                        && p.palette_signature == palette_signature =>
                {
                    (
                        content_now.0.min(p.content_rows.0),
                        content_now.1.max(p.content_rows.1),
                    )
                }
                _ => (0, VISIBLE_H),
            };
            self.prepared_draw = Some(PreparedDraw {
                back_idx,
                camera: camera_now,
                palette_signature,
                any_anim: any_anim_now,
                animation_phase,
                map_revision,
                previous: prev,
                bg_rows,
                dirty_rows: None,
                planned_dirty_rows: bg_rows,
            });
            self.prepared_pending = true;
        }

        /// Draws one frame into `target` (one of the two ping-ponged
        /// display buffers, selected by `back_idx`) and returns the
        /// native-space row range (`0..VISIBLE_H`-clamped) that
        /// actually needs retransmitting over SPI for *this specific*
        /// buffer — `host.rs`'s `draw_raw` maps this into display
        /// space for `display.rs`'s dirty-row transmit path.
        ///
        /// When [`prepare_draw`] has been called (strip rendering),
        /// uses cached frame inputs and updates `dirty_state` only on
        /// first strip call.
        /// When called directly (legacy full-frame path), computes
        /// `bg_rows` inline as before.
        pub fn draw(&mut self, target: ScreenTarget<'_>, back_idx: usize) -> (i32, i32) {
            let prepared = self.prepared_draw;
            let (
                camera_now,
                palette_signature,
                any_anim_now,
                animation_phase,
                map_revision,
                prev,
                bg_rows,
            ) = if let Some(frame) = prepared {
                (
                    frame.camera,
                    frame.palette_signature,
                    frame.any_anim,
                    frame.animation_phase,
                    frame.map_revision,
                    frame.previous,
                    frame.bg_rows,
                )
            } else {
                let camera_now = (self.session.camera.x as i32, self.session.camera.y as i32);
                let palette_signature = self.tic_state.palette_signature();
                let cam_tx = libm::floorf(self.session.camera.x / 8.0) as i32;
                let cam_ty = libm::floorf(self.session.camera.y / 8.0) as i32;
                let tic = Tic80Screen::state_only(&mut self.tic_state);
                let any_anim_now = self.session.any_animated_tile_visible(&tic, cam_tx, cam_ty);
                let prev = self.dirty_state[back_idx];
                let bg_rows = match prev {
                    Some(p)
                        if !any_anim_now
                            && p.camera == camera_now
                            && p.palette_signature == palette_signature =>
                    {
                        p.content_rows
                    }
                    _ => (0, VISIBLE_H),
                };
                (
                    camera_now,
                    palette_signature,
                    any_anim_now,
                    self.session.frame / 15,
                    self.tic_state.map_revision(),
                    prev,
                    bg_rows,
                )
            };

            if let Some(frame) = prepared {
                debug_assert_eq!(frame.back_idx, back_idx);
            }

            let mut tic = Tic80Screen::with_target(&mut self.tic_state, target);
            let (content_lo, content_hi) = self.session.draw(&mut tic, bg_rows);
            self.prepared_pending = false;
            if self.session.state == super::game::GameState::Map {
                self.map_rendered_timer = Some(self.session.state_timer.min(136));
            }

            let dirty = match prev {
                Some(p)
                    if (!any_anim_now || p.animation_phase == animation_phase)
                        && p.camera == camera_now
                        && p.map_revision == map_revision
                        && p.palette_signature == palette_signature =>
                {
                    (
                        content_lo.min(p.content_rows.0),
                        content_hi.max(p.content_rows.1),
                    )
                }
                _ => (0, VISIBLE_H),
            };

            if let Some(frame) = self.prepared_draw.as_mut() {
                if let Some(cached_dirty) = frame.dirty_rows {
                    return cached_dirty;
                }
                frame.dirty_rows = Some(dirty);
                self.dirty_state[frame.back_idx] = Some(DirtyState {
                    camera: frame.camera,
                    palette_signature: frame.palette_signature,
                    animation_phase: frame.animation_phase,
                    map_revision: frame.map_revision,
                    content_rows: (content_lo, content_hi),
                });
            } else {
                self.dirty_state[back_idx] = Some(DirtyState {
                    camera: camera_now,
                    palette_signature,
                    animation_phase: self.session.frame / 15,
                    map_revision: self.tic_state.map_revision(),
                    content_rows: (content_lo, content_hi),
                });
            }
            dirty
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::balmung::renderer::{NATIVE_W, Tic80Screen};
        use crate::balmung::save::BalmungSaveData;
        use crate::balmung::tic80::Tic80;

        const BUF_LEN: usize = NATIVE_W as usize * VISIBLE_H as usize * 2;

        fn target(buf: &mut [u8]) -> ScreenTarget<'_> {
            ScreenTarget {
                buf,
                stride_px: NATIVE_W as usize,
                origin_x: 0,
                origin_y: 0,
                scale: 1,
            }
        }

        /// Moves the camera to a fixed, known position, clears a
        /// generous surrounding tile region of any `ANIM_TILES`
        /// member, and forces `Game` state — so a repeat draw at this
        /// same position/frame is guaranteed pixel-identical in the
        /// background, isolating the "nothing changed" narrowing path
        /// from the separate animated-tile/day-night/off-screen-entity
        /// concerns covered by their own tests.
        fn park_camera_in_a_clear_area(live: &mut BalmungLive) {
            live.session.state = crate::balmung::game::GameState::Game;
            live.session.camera.x = 1000.0;
            live.session.camera.y = 1000.0;
            live.session.player.x = 1040.0;
            live.session.player.y = 1040.0;
            let mut tic = Tic80Screen::state_only(&mut live.tic_state);
            for row in 100..170 {
                for col in 100..170 {
                    tic.mset(col, row, 0);
                }
            }
        }

        #[test]
        fn first_draw_of_each_buffer_is_full_range() {
            let save = BalmungSaveData::default();
            let mut live = BalmungLive::new(&save, 1);
            live.start();
            let mut buf0 = [0u8; BUF_LEN];
            let mut buf1 = [0u8; BUF_LEN];
            assert_eq!(live.draw(target(&mut buf0), 0), (0, VISIBLE_H));
            assert_eq!(
                live.draw(target(&mut buf1), 1),
                (0, VISIBLE_H),
                "buffer 1's first draw is independently full too"
            );
        }

        #[test]
        fn prepared_frame_commits_dirty_state_once() {
            let save = BalmungSaveData::default();
            let mut live = BalmungLive::new(&save, 1);
            live.start();
            park_camera_in_a_clear_area(&mut live);
            let mut buf = [0u8; BUF_LEN];

            live.prepare_draw(0);
            let first_dirty = live.draw(target(&mut buf), 0);
            let committed = live.dirty_state[0].expect("first strip must commit dirty state");

            // Simulate state changing between strip calls. Prepared
            // metadata and buffer history must stay frozen until next
            // frame's prepare_draw() replaces them.
            live.session.camera.x += 64.0;
            let second_dirty = live.draw(target(&mut buf), 0);
            let after_second = live.dirty_state[0].expect("dirty state must remain present");

            assert_eq!(second_dirty, first_dirty);
            assert_eq!(after_second.camera, committed.camera);
            assert_eq!(after_second.palette_signature, committed.palette_signature);
            assert_eq!(after_second.content_rows, committed.content_rows);
        }

        #[test]
        fn overview_map_dirties_full_once_then_only_new_row() {
            let save = BalmungSaveData::default();
            let mut live = BalmungLive::new(&save, 1);
            live.start();
            live.session.state = crate::balmung::game::GameState::Map;
            live.session.state_timer = 10;
            let origin_y = (320 - VISIBLE_H) / 2;

            assert_eq!(
                live.strip_dirty_regions(320),
                [Some((origin_y, origin_y + VISIBLE_H)), None, None]
            );

            let mut buf = [0u8; BUF_LEN];
            live.prepare_draw(0);
            live.draw(target(&mut buf), 0);
            assert_eq!(live.strip_dirty_regions(320), [None, None, None]);

            live.session.state_timer = 11;
            assert_eq!(
                live.strip_dirty_regions(320),
                [Some((origin_y + 11, origin_y + 12)), None, None]
            );
        }

        #[test]
        fn stationary_camera_and_stable_day_night_narrows_range_on_repeat_draw() {
            let save = BalmungSaveData::default();
            let mut live = BalmungLive::new(&save, 1);
            live.start();
            park_camera_in_a_clear_area(&mut live);
            let mut buf = [0u8; BUF_LEN];
            live.draw(target(&mut buf), 0);
            let (r0, r1) = live.draw(target(&mut buf), 0); // same frame, nothing advanced
            assert!(
                r1 - r0 < VISIBLE_H,
                "expected a narrower range when camera, day/night, and \
                 animated tiles are all unchanged, got {r0}..{r1}"
            );
        }

        #[test]
        fn camera_movement_forces_full_range_again() {
            let save = BalmungSaveData::default();
            let mut live = BalmungLive::new(&save, 1);
            live.start();
            park_camera_in_a_clear_area(&mut live);
            let mut buf = [0u8; BUF_LEN];
            live.draw(target(&mut buf), 0);
            live.session.camera.x += 20.0;
            let (r0, r1) = live.draw(target(&mut buf), 0);
            assert_eq!(
                (r0, r1),
                (0, VISIBLE_H),
                "camera moved since this buffer's last draw, must report full range"
            );
        }

        #[test]
        fn rendered_palette_change_forces_full_range_with_stationary_camera() {
            let save = BalmungSaveData::default();
            let mut live = BalmungLive::new(&save, 1);
            live.start();
            park_camera_in_a_clear_area(&mut live);
            let mut buf = [0u8; BUF_LEN];
            live.draw(target(&mut buf), 0);
            {
                let mut tic = Tic80Screen::state_only(&mut live.tic_state);
                tic.poke(0x3fc0, 255);
            }
            let (r0, r1) = live.draw(target(&mut buf), 0);
            assert_eq!(
                (r0, r1),
                (0, VISIBLE_H),
                "rendered palette changed since last draw, must report full range"
            );
        }

        #[test]
        fn animated_tile_in_view_forces_full_range_even_when_stationary() {
            let save = BalmungSaveData::default();
            let mut live = BalmungLive::new(&save, 1);
            live.start();
            park_camera_in_a_clear_area(&mut live);
            let mut buf = [0u8; BUF_LEN];
            live.draw(target(&mut buf), 0);
            {
                let mut tic = Tic80Screen::state_only(&mut live.tic_state);
                tic.mset(125, 125, 14); // ANIM_TILES' first entry
            }
            let (r0, r1) = live.draw(target(&mut buf), 0);
            assert_eq!(
                (r0, r1),
                (0, VISIBLE_H),
                "an animated tile now visible must force full range even with a stationary camera"
            );
        }

        #[test]
        fn unchanged_animated_tile_phase_uses_narrow_strip_damage() {
            let save = BalmungSaveData::default();
            let mut live = BalmungLive::new(&save, 1);
            live.start();
            park_camera_in_a_clear_area(&mut live);
            {
                let mut tic = Tic80Screen::state_only(&mut live.tic_state);
                tic.mset(125, 125, 14);
            }
            let mut buf = [0u8; BUF_LEN];
            live.strip_dirty_regions(320);
            live.prepare_draw(0);
            live.draw(target(&mut buf), 0);

            let regions = live.strip_dirty_regions(320);
            let (y0, y1) = regions[0].expect("content remains dirty");
            assert!(y1 - y0 < VISIBLE_H);
        }

        #[test]
        fn buffers_are_tracked_independently() {
            let save = BalmungSaveData::default();
            let mut live = BalmungLive::new(&save, 1);
            live.start();
            park_camera_in_a_clear_area(&mut live);
            let mut buf0 = [0u8; BUF_LEN];
            let mut buf1 = [0u8; BUF_LEN];
            live.draw(target(&mut buf0), 0);
            live.draw(target(&mut buf1), 1);

            // Move the camera and redraw buffer 0 only.
            live.session.camera.x += 20.0;
            live.draw(target(&mut buf0), 0);

            // Buffer 1's tracked camera must be unaffected by buffer
            // 0's redraw — moving the camera back and redrawing buffer
            // 1 must still see it as "unmoved" relative to buffer 1's
            // own last draw, and narrow accordingly.
            live.session.camera.x -= 20.0;
            let (r0, r1) = live.draw(target(&mut buf1), 1);
            assert!(
                r1 - r0 < VISIBLE_H,
                "buffer 1's own tracking must be independent of buffer 0's, got {r0}..{r1}"
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::balmung::tic80::Tic80;

    #[test]
    fn new_seeds_session_from_persisted_save() {
        let mut save = BalmungSaveData::default();
        save.money = 42;
        let mut live = BalmungLive::new(&save, 1);
        live.start();
        assert_eq!(live.session.save.money, 42);
    }

    #[test]
    fn take_pending_save_drains_only_on_change() {
        let save = BalmungSaveData::default();
        let mut live = BalmungLive::new(&save, 1);
        live.start();
        assert!(
            live.take_pending_save().is_none(),
            "nothing changed since construction"
        );
        live.session.save.money = 100;
        let drained = live.take_pending_save();
        assert_eq!(drained.map(|s| s.money), Some(100));
        assert!(
            live.take_pending_save().is_none(),
            "already drained, must not repeat"
        );
    }

    #[test]
    fn handle_input_back_requests_quit() {
        let save = BalmungSaveData::default();
        let mut live = BalmungLive::new(&save, 1);
        live.start();
        let mut c = GameControls::default();
        c.back = ButtonAction::Pressed;
        let out = live.handle_input(&c);
        assert!(matches!(out.request, HostRequest::Quit));
    }

    #[test]
    fn handle_input_maps_dpad_and_buttons_into_tic80_bitmask() {
        let save = BalmungSaveData::default();
        let mut live = BalmungLive::new(&save, 1);
        live.start();
        let mut c = GameControls::default();
        c.raw.right = true;
        c.raw.a = true;
        live.handle_input(&c);
        assert_eq!(live.buttons, BTN_RIGHT | BTN_A);
    }

    #[test]
    fn input_edge_waits_for_an_actual_game_tick() {
        let save = BalmungSaveData::default();
        let mut live = BalmungLive::new(&save, 1);
        live.start();
        live.tick(0);

        let mut c = GameControls::default();
        c.raw.right = true;
        live.handle_input(&c);
        live.tick(1);
        live.tick(2);

        live.tick(17);
        let tic = renderer::Tic80Screen::state_only(&mut live.tic_state);
        assert!(tic.btnp(3), "press edge must survive faster display polls");
    }

    #[test]
    fn tick_runs_without_panicking() {
        let save = BalmungSaveData::default();
        let mut live = BalmungLive::new(&save, 1);
        live.start();
        let mut now_ms = 0u64;
        for _ in 0..120 {
            now_ms += 17;
            live.tick(now_ms);
        }
    }

    #[test]
    fn tick_advances_at_fixed_60hz_rate_independent_of_poll_rate() {
        let save = BalmungSaveData::default();
        let mut live = BalmungLive::new(&save, 1);
        live.start();
        // Polling once at t=0 shouldn't yet advance any simulation frame
        // (the first call only establishes the deadline).
        live.tick(0);
        let frame_after_first_call = live.session.frame;
        // Polling again immediately (same instant, as a very fast
        // render loop would) must not tick the simulation again.
        live.tick(0);
        assert_eq!(
            live.session.frame, frame_after_first_call,
            "polling faster than 60 Hz must not speed up the simulation"
        );
        // Advancing real time by exactly one simulated frame must tick
        // exactly once, not run ahead.
        live.tick(17);
        assert_eq!(live.session.frame, frame_after_first_call + 1);
    }

    #[test]
    fn tick_catches_up_after_a_stall_but_caps_and_resyncs() {
        let save = BalmungSaveData::default();
        let mut live = BalmungLive::new(&save, 1);
        live.start();
        live.tick(0);
        let start_frame = live.session.frame;
        // Simulate a long stall (e.g. a blocking flash write) followed
        // by a huge jump in wall-clock time: must not try to burst
        // through the entire backlog in one call.
        live.tick(10_000);
        assert_eq!(
            live.session.frame,
            start_frame + 4,
            "must cap catch-up to MAX_CATCHUP_FRAMES, not replay the whole backlog"
        );
    }
}

impl crate::plugin::GamePlugin for BalmungLive {
    const DISPLAY_NAME: &'static str = "Balmung";
    const SCORES_META: crate::ScoresMeta = crate::ScoresMeta {
        header: b"BALMUNG",
        sub_unit: "",
        show_level: false,
    };
    const MENU_ITEMS: &'static [crate::MenuItemKind] = &[];

    type Options = ();
    type Scores = ();
    type Save = BalmungSaveData;

    fn new_session(
        ctx: crate::plugin::SessionContext,
        data: &crate::plugin::GameData<Self>,
    ) -> Self {
        BalmungLive::new(&data.save, ctx.now_ms)
    }

    unsafe fn init_session(
        destination: *mut Self,
        ctx: crate::plugin::SessionContext,
        data: &crate::plugin::GameData<Self>,
    ) {
        unsafe { BalmungLive::init_session(destination, &data.save, ctx.now_ms) };
    }

    fn post_start(&mut self) {
        BalmungLive::start(self);
    }

    fn handle_input(
        &mut self,
        c: &crate::plugin::GameControls,
        data: &mut crate::plugin::GameData<Self>,
    ) -> (bool, crate::plugin::GameRequest) {
        let out = BalmungLive::handle_input(self, c);
        if let Some(save) = BalmungLive::take_pending_save(self) {
            data.save = save;
            data.mark_save_dirty();
        }
        let req = match out.request {
            HostRequest::Quit => crate::plugin::GameRequest::Quit,
            HostRequest::None => crate::plugin::GameRequest::None,
        };
        (out.redraw, req)
    }

    fn tick(
        &mut self,
        now_ms: u64,
        data: &mut crate::plugin::GameData<Self>,
    ) -> crate::plugin::GameRequest {
        let req = BalmungLive::tick(self, now_ms);
        if let Some(save) = BalmungLive::take_pending_save(self) {
            data.save = save;
            data.mark_save_dirty();
        }
        match req {
            HostRequest::Quit => crate::plugin::GameRequest::Quit,
            HostRequest::None => crate::plugin::GameRequest::None,
        }
    }

    fn is_frozen(&self) -> bool {
        BalmungLive::is_frozen(self)
    }

    fn visual_key(&self, now_ms: u64) -> u64 {
        BalmungLive::visual_key(self, now_ms)
    }

    fn stamp(&self) -> u32 {
        BalmungLive::stamp(self)
    }

    fn content_rows(&self, display_w: i32, display_h: i32) -> Option<(i32, i32)> {
        let geo = renderer::fit_geometry(display_w, display_h);
        Some((
            geo.origin_y.max(0),
            (geo.origin_y + renderer::VISIBLE_H).min(display_h),
        ))
    }

    fn dirty_regions(&mut self, display_h: i32) -> crate::plugin::DirtyRegions {
        BalmungLive::strip_dirty_regions(self, display_h)
    }

    /// Computes and caches `bg_rows` from `dirty_state` once per frame —
    /// see [`BalmungLive::prepare_draw`] for why the per-strip `draw`
    /// cannot do this itself.
    fn prepare_draw(&mut self) {
        BalmungLive::prepare_draw(self, 0);
    }

    // See arduventure/session.rs's `draw_raw` doc comment.
    #[inline(never)]
    fn draw_raw(
        &mut self,
        mut buf: crate::plugin::StripBuf<'_>,
        _data: &crate::plugin::GameData<Self>,
    ) -> bool {
        let geo = renderer::fit_geometry(buf.display_w, buf.display_h);
        buf.letterbox(
            geo.origin_x,
            geo.origin_y,
            renderer::NATIVE_W,
            renderer::VISIBLE_H,
        );
        let target = renderer::ScreenTarget {
            buf: buf.dst,
            stride_px: buf.stride_px,
            origin_x: geo.origin_x,
            origin_y: geo.origin_y - buf.window_y0,
            scale: geo.scale,
        };
        self.draw(target, buf.back_idx);
        true
    }
}
