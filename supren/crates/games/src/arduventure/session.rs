/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Self-contained Arduventure lifecycle — the game already manages its own
//! title screen, in-game menus, and save/load flow internally (no shared
//! menu/options/pause/scores widgets), so this wrapper is thin.
//!
//! Unlike the other save-slot games, the persisted half needs no
//! `Persisted<T>` wrapper — `ArduventureSaveSlots` (the resident cache
//! fed from flash at boot) is used directly. [`ArduventureLive`] (just
//! the live `ArduventureGame`) is only resident while Arduventure is the
//! active game; it's seeded from the persisted cache at construction
//! (see `ArduventureLive::new`), since there's no live session around to
//! push a boot-time flash load into otherwise.

use crate::host::{HostRequest, UpdateOutput};
use crate::input::GameControls;
use crate::plugin::{CoreGame, GameRequest, SessionContext};
use supren_no_panic::no_panic;

use super::{ArduventureGame, ArduventureSaveSlots};

/// Native Arduboy framebuffer size (extended height — see `draw::FB_H`'s
/// doc comment).
pub const NATIVE_W: i32 = super::draw::FB_W as i32;
pub const NATIVE_H: i32 = super::draw::FB_H as i32;
/// Nearest-neighbor upscale factor.
const FIT_SCALE: i32 = 2;

/// Resolved geometry for fitting the native Arduboy canvas into a
/// `display_w`×`display_h` panel — same fitting approach as Celeste (see
/// `crate::pico8::renderer::fit_geometry`), except cropping is achieved by
/// shifting the blit origin off-screen rather than a separate crop
/// parameter: `blit_to_rows` has no crop argument, so `blit_origin_x` is
/// pre-shifted left by `crop_x * scale` so the cropped-off native columns
/// land at negative X and get clipped by its own bounds check.
#[derive(Clone, Copy)]
pub struct FitGeometry {
    /// Visible viewport top-left within the display.
    pub origin_x: i32,
    pub origin_y: i32,
    /// `origin_x` to actually pass to `blit_to_rows`.
    pub blit_origin_x: i32,
    pub scale: i32,
    pub scaled_w: i32,
    pub scaled_h: i32,
}

#[no_panic]
pub fn fit_geometry(display_w: i32, display_h: i32) -> FitGeometry {
    let crop_x = ((NATIVE_W * FIT_SCALE - display_w) / (2 * FIT_SCALE)).max(0);
    let scaled_w = (NATIVE_W - 2 * crop_x) * FIT_SCALE;
    let scaled_h = NATIVE_H * FIT_SCALE;
    let origin_x = (display_w - scaled_w) / 2;
    let origin_y = (display_h - scaled_h) / 2;
    FitGeometry {
        origin_x,
        origin_y,
        blit_origin_x: origin_x - crop_x * FIT_SCALE,
        scale: FIT_SCALE,
        scaled_w,
        scaled_h,
    }
}

// ── ArduventureLive ──────────────────────────────────────────────────

/// Only resident while Arduventure is the active game.
pub struct ArduventureLive {
    game: ArduventureGame,
}

impl ArduventureLive {
    /// Seeded from the persisted save-slot cache — Arduventure applies it
    /// once, at construction (see the module doc for why).
    #[no_panic]
    pub fn new(p: &ArduventureSaveSlots) -> Self {
        let mut game = ArduventureGame::new_session(SessionContext { now_ms: 0, seed: 0 }, &());
        game.set_loaded_saves(*p);
        Self { game }
    }

    // ── Public queries ───────────────────────────────────────────────

    #[no_panic]
    pub fn is_frozen(&self) -> bool {
        false
    }

    #[no_panic]
    pub fn visual_key(&self, _now_ms: u64) -> u64 {
        self.game.visual_dirty_key()
    }

    /// Drains a pending save/delete (if the player triggered one), folded
    /// into `p` (the resident slot cache) — the full array is what gets
    /// written to flash as one entity.
    #[no_panic]
    pub fn take_pending_saves(
        &mut self,
        p: &mut ArduventureSaveSlots,
    ) -> Option<ArduventureSaveSlots> {
        let (slot, value) = self.game.take_pending_save()?;
        if let Some(saved) = p.slots.get_mut(slot as usize) {
            *saved = value;
        }
        Some(*p)
    }

    // ── Input / tick ─────────────────────────────────────────────────

    #[no_panic]
    pub fn handle_input(&mut self, c: &GameControls) -> UpdateOutput {
        let (changed, _request) = CoreGame::handle_input(&mut self.game, c);
        UpdateOutput {
            redraw: changed,
            request: HostRequest::None,
        }
    }

    /// Arduventure's own in-game menu confirms "Exit" here (not on input) —
    /// see `CoreGame::tick`'s `take_exit_request` check.
    #[no_panic]
    pub fn tick(&mut self, now_ms: u64) -> HostRequest {
        let (_changed, req) = CoreGame::tick(&mut self.game, now_ms);
        if matches!(req, GameRequest::Quit) {
            HostRequest::Quit
        } else {
            HostRequest::None
        }
    }

    /// Monotonic frame counter for render gating.
    #[no_panic]
    pub fn stamp(&self) -> u32 {
        self.game.stamp()
    }
}

// ── Rendering (feature-gated) ────────────────────────────────────────

mod render_impl {
    use super::*;
    use supren_render::PixelRow;

    impl ArduventureLive {
        /// Render the game scene to the internal 128×96 mono framebuffer.
        /// Call once per frame before the strip loop; per-strip calls
        /// should use [`blit_strip`] to copy from the internal buffer.
        #[no_panic]
        pub fn prepare_draw(&mut self) {
            self.game.draw();
        }

        /// Blit the already-rendered internal framebuffer into `rows` at
        /// `scale`, positioned at `(origin_x, origin_y)`. Does NOT re-render
        /// the game scene — call [`prepare_draw`] once before the first strip.
        #[no_panic]
        pub fn blit_strip(
            &self,
            rows: &mut [PixelRow],
            origin_x: i32,
            origin_y: i32,
            scale: i32,
            fg: [u8; 2],
            bg: [u8; 2],
        ) {
            self.game
                .blit_to_rows(rows, origin_x, origin_y, scale, fg, bg);
        }

        /// Draws the 128×96 mono framebuffer into `rows` at `scale`, positioned at `(origin_x, origin_y)`. Returns the
        /// changed native row range (for the caller to shrink the
        /// transmitted band), or `None` if the whole viewport should be
        /// treated as dirty.
        #[allow(clippy::too_many_arguments)]
        #[no_panic]
        pub fn draw(
            &mut self,
            rows: &mut [PixelRow],
            origin_x: i32,
            origin_y: i32,
            scale: i32,
            fg: [u8; 2],
            bg: [u8; 2],
            back_idx: usize,
        ) -> Option<(i16, i16)> {
            self.game.draw();
            let native_dirty = self.game.dirty_native_row_range(back_idx);
            self.game
                .blit_to_rows(rows, origin_x, origin_y, scale, fg, bg);
            native_dirty
        }
    }
}

impl crate::plugin::GamePlugin for ArduventureLive {
    #[no_panic]
    fn take_audio_event(&mut self) -> Option<crate::plugin::GameAudioEvent> {
        self.game.take_audio_event()
    }

    const DISPLAY_NAME: &'static str = "Arduventure";
    const SCORES_META: crate::ScoresMeta = crate::ScoresMeta {
        header: b"ARDUVENTURE",
        sub_unit: "",
        show_level: false,
    };
    const MENU_ITEMS: &'static [crate::MenuItemKind] = &[];
    const RAM_CODE: Option<crate::ram_code::RamCode> = Some(crate::ram_code::RamCode::Pico8);

    type Options = ();
    type Scores = ();
    type Save = ArduventureSaveSlots;

    #[no_panic]
    fn new_session(
        ctx: crate::plugin::SessionContext,
        data: &crate::plugin::GameData<Self>,
    ) -> Self {
        let _ = ctx;
        ArduventureLive::new(&data.save)
    }

    #[no_panic]
    fn handle_input(
        &mut self,
        c: &crate::input::GameControls,
        data: &mut crate::plugin::GameData<Self>,
    ) -> (bool, crate::plugin::GameRequest) {
        let out = ArduventureLive::handle_input(self, c);
        if ArduventureLive::take_pending_saves(self, &mut data.save).is_some() {
            data.mark_save_dirty();
        }
        let req = match out.request {
            crate::host::HostRequest::Quit => crate::plugin::GameRequest::Quit,
            crate::host::HostRequest::None => crate::plugin::GameRequest::None,
        };
        (out.redraw, req)
    }

    #[no_panic]
    fn tick(
        &mut self,
        now_ms: u64,
        data: &mut crate::plugin::GameData<Self>,
    ) -> crate::plugin::GameRequest {
        let req = ArduventureLive::tick(self, now_ms);
        if ArduventureLive::take_pending_saves(self, &mut data.save).is_some() {
            data.mark_save_dirty();
        }
        match req {
            crate::host::HostRequest::Quit => crate::plugin::GameRequest::Quit,
            crate::host::HostRequest::None => crate::plugin::GameRequest::None,
        }
    }

    #[no_panic]
    fn is_frozen(&self) -> bool {
        ArduventureLive::is_frozen(self)
    }

    #[no_panic]
    fn visual_key(&self, now_ms: u64) -> u64 {
        ArduventureLive::visual_key(self, now_ms)
    }

    #[no_panic]
    fn stamp(&self) -> u32 {
        ArduventureLive::stamp(self)
    }

    #[no_panic]
    fn content_rows(&self, display_w: i32, display_h: i32) -> Option<(i32, i32)> {
        let geo = fit_geometry(display_w, display_h);
        Some((
            geo.origin_y.max(0),
            (geo.origin_y + geo.scaled_h).min(display_h),
        ))
    }

    /// Renders the scene into the internal 128×96 mono framebuffer once
    /// per frame; the per-strip `draw_raw` only blits out of it.
    #[no_panic]
    fn prepare_draw(&mut self) {
        ArduventureLive::prepare_draw(self);
    }

    // GamesHost::draw_raw matches over every active game and calls this
    // method; without a real call boundary each game's draw chain inlines
    // together into that one dispatcher. See docs/stack-budget.md.
    #[inline(never)]
    #[no_panic]
    fn draw_raw(
        &mut self,
        mut buf: crate::plugin::StripBuf<'_>,
        _data: &crate::plugin::GameData<Self>,
    ) -> bool {
        let geo = fit_geometry(buf.display_w, buf.display_h);
        buf.letterbox(geo.origin_x, geo.origin_y, geo.scaled_w, geo.scaled_h);
        self.blit_strip(
            buf.rows,
            geo.blit_origin_x,
            geo.origin_y - buf.window_y0,
            geo.scale,
            crate::plugin::MONO_FG,
            crate::plugin::MONO_BG,
        );
        true
    }
}
