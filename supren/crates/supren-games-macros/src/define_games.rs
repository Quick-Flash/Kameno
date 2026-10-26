/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Implementation of the `define_games!` proc macro.
//!
//! # Input syntax
//!
//! ```rust,ignore
//! define_games! {
//!     base_key: 0x4000,
//!     Snake:   crate::snake::session::SnakeLive,
//!     Tetris:  crate::tetris::lifecycle::TetrisLive,
//!     // ...
//! }
//! ```
//!
//! # Generated output (in the invoking module)
//!
//! - `GameId` enum with one variant per game + `COUNT`, `ALL`, `index`,
//!   `scores_meta`, `menu_items` impls.
//! - Flash key `const`s: `<UPPER_SNAKE>_OPTIONS_KEY`, `_SCORES_KEY`,
//!   `_SAVE_KEY` — three per game, starting at `base_key` and incrementing
//!   by 1 per slot (stride 3 per game).
//! - `PendingGameData` enum (one Options/Scores/Save variant per game)
//!   with a `flash_key(&self) -> u16` method.
//! - `PersistedGames` struct with one `GameData<LiveType>` field per game.
//! - `ActiveGame` enum (None + one variant per game).
//! - `GameDataStore` owns persistent data, loading and pending writes.
//! - `GamesHost` owns live session + all standard dispatch
//!   methods (`enter_game`, `leave_game`, `is_frozen`, `visual_key`,
//!   `dirty_regions`, `wants_single_buffer`, `handle_input`, `tick`,
//!   `draw`).
//! - `ESTIMATED_GAME_DATA_FLASH_USAGE` and `LARGEST_GAME_DATA_ENTITY_SIZE`
//!   const expressions (require `MaxSize` on every `Options`/`Scores`/`Save`
//!   associated type).

use proc_macro2::{Span, TokenStream};
use quote::{format_ident, quote};
use syn::{
    Error, Expr, ExprLit, Ident, Lit, Path, Result, Token,
    parse::{Parse, ParseStream},
};

// ── AST ──────────────────────────────────────────────────────────────────────

struct GameDef {
    name: Ident,
    live_type: Path,
}

struct DefineGamesInput {
    base_key: u16,
    games: Vec<GameDef>,
}

impl Parse for DefineGamesInput {
    fn parse(input: ParseStream) -> Result<Self> {
        let kw: Ident = input.parse()?;
        if kw != "base_key" {
            return Err(Error::new(kw.span(), "expected `base_key`"));
        }
        let _: Token![:] = input.parse()?;
        let base_key = match input.parse::<Expr>()? {
            Expr::Lit(ExprLit {
                lit: Lit::Int(n), ..
            }) => n.base10_parse::<u16>()?,
            _ => {
                return Err(Error::new(
                    Span::call_site(),
                    "base_key value must be an integer literal",
                ));
            }
        };
        let _: Token![,] = input.parse()?;

        let mut games = Vec::new();
        while !input.is_empty() {
            let name: Ident = input.parse()?;
            let _: Token![:] = input.parse()?;
            let live_type: Path = input.parse()?;
            games.push(GameDef { name, live_type });
            if input.peek(Token![,]) {
                let _: Token![,] = input.parse()?;
            }
        }

        Ok(DefineGamesInput { base_key, games })
    }
}

// ── Identifier helpers ────────────────────────────────────────────────────────

/// `CamelCase` → `snake_case`. Handles embedded digits without inserting an
/// underscore before them (e.g. `Game2048` → `game2048`, `Celeste2` → `celeste2`).
fn camel_to_snake(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len() + 4);
    for (i, &ch) in chars.iter().enumerate() {
        if ch.is_uppercase() && i > 0 {
            let prev = chars[i - 1];
            if prev.is_lowercase() || prev.is_ascii_digit() {
                out.push('_');
            }
        }
        out.push(ch.to_ascii_lowercase());
    }
    out
}

// ── Code generation ───────────────────────────────────────────────────────────

pub fn expand(input: TokenStream) -> Result<TokenStream> {
    let DefineGamesInput { base_key, games } = syn::parse2(input)?;
    let count = games.len();

    // ── Per-game derived names ────────────────────────────────────────

    let variant_names: Vec<&Ident> = games.iter().map(|g| &g.name).collect();
    let live_types: Vec<&Path> = games.iter().map(|g| &g.live_type).collect();
    let tick_helpers: Vec<Ident> = games
        .iter()
        .map(|g| format_ident!("tick_{}", camel_to_snake(&g.name.to_string())))
        .collect();
    let input_helpers: Vec<Ident> = games
        .iter()
        .map(|g| format_ident!("handle_input_{}", camel_to_snake(&g.name.to_string())))
        .collect();
    let draw_helpers: Vec<Ident> = games
        .iter()
        .map(|g| format_ident!("draw_{}", camel_to_snake(&g.name.to_string())))
        .collect();
    let indices: Vec<usize> = (0..count).collect();

    // snake_case field names for PersistedGames (e.g. `uncle_worm`, `game2048`)
    let field_names: Vec<Ident> = games
        .iter()
        .map(|g| Ident::new(&camel_to_snake(&g.name.to_string()), g.name.span()))
        .collect();
    let constructor_names: Vec<Ident> = games
        .iter()
        .map(|g| format_ident!("construct_{}", camel_to_snake(&g.name.to_string())))
        .collect();

    // UPPER_SNAKE flash key constant identifiers (three per game)
    let options_key_idents: Vec<Ident> = games
        .iter()
        .map(|g| {
            format_ident!(
                "{}_OPTIONS_KEY",
                camel_to_snake(&g.name.to_string()).to_uppercase()
            )
        })
        .collect();
    let scores_key_idents: Vec<Ident> = games
        .iter()
        .map(|g| {
            format_ident!(
                "{}_SCORES_KEY",
                camel_to_snake(&g.name.to_string()).to_uppercase()
            )
        })
        .collect();
    let save_key_idents: Vec<Ident> = games
        .iter()
        .map(|g| {
            format_ident!(
                "{}_SAVE_KEY",
                camel_to_snake(&g.name.to_string()).to_uppercase()
            )
        })
        .collect();

    // Flash key values: base + index * 3 + slot_offset
    let options_key_vals: Vec<u16> = (0..count).map(|i| base_key + i as u16 * 3).collect();
    let scores_key_vals: Vec<u16> = (0..count).map(|i| base_key + i as u16 * 3 + 1).collect();
    let save_key_vals: Vec<u16> = (0..count).map(|i| base_key + i as u16 * 3 + 2).collect();

    // PendingGameData variant names (one triple per game)
    let pd_options: Vec<Ident> = games
        .iter()
        .map(|g| format_ident!("{}Options", g.name))
        .collect();
    let pd_scores: Vec<Ident> = games
        .iter()
        .map(|g| format_ident!("{}Scores", g.name))
        .collect();
    let pd_save: Vec<Ident> = games
        .iter()
        .map(|g| format_ident!("{}Save", g.name))
        .collect();

    let out = quote! {
        // ── GameId ────────────────────────────────────────────────────────

        /// Which game is active — generated by `define_games!`.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum GameId {
            #(#variant_names,)*
        }

        impl GameId {
            /// Total number of registered games.
            pub const COUNT: usize = #count;

            /// Every game in registration order — use for boot-time iteration.
            pub const ALL: [GameId; Self::COUNT] = [
                #(Self::#variant_names,)*
            ];

            /// Dense 0-based index, matching the `ALL` array position.
            pub fn index(self) -> usize {
                match self {
                    #(Self::#variant_names => #indices,)*
                }
            }

            /// Display name for this game — used by the games-list menu
            /// (and anywhere else that wants a human-readable label)
            /// so adding a game to `define_games!` is enough to make it
            /// show up there too, with no second list to maintain.
            pub const fn display_name(self) -> &'static str {
                match self {
                    #(
                        Self::#variant_names =>
                            <#live_types as crate::plugin::GamePlugin>::DISPLAY_NAME,
                    )*
                }
            }

            /// Scores-page header and sub-unit metadata for this game.
            pub fn scores_meta(self) -> crate::ScoresMeta {
                match self {
                    #(
                        Self::#variant_names =>
                            <#live_types as crate::plugin::GamePlugin>::SCORES_META,
                    )*
                }
            }

            /// Start-menu row kinds for this game. Empty slice for self-managed
            /// games that skip straight to their own title screen.
            pub fn menu_items(self) -> &'static [crate::MenuItemKind] {
                match self {
                    #(
                        Self::#variant_names =>
                            <#live_types as crate::plugin::GamePlugin>::MENU_ITEMS,
                    )*
                }
            }
        }

        // ── Flash key constants ───────────────────────────────────────────
        //
        // Three keys per game, stride 3, starting at base_key:
        //   index*3+0 = Options   index*3+1 = Scores   index*3+2 = Save
        // Keys for `()` types are allocated but never written to flash
        // (postcard serialises `()` to 0 bytes, which is a no-op write).

        #(
            /// Options flash key for this game.
            pub const #options_key_idents: u16 = #options_key_vals;
        )*
        #(
            /// High-score / scores flash key for this game.
            pub const #scores_key_idents: u16 = #scores_key_vals;
        )*
        #(
            /// Save-slot / progress flash key for this game.
            pub const #save_key_idents: u16 = #save_key_vals;
        )*

        // ── PendingGameData ───────────────────────────────────────────────

        /// A pending game-data write queued for the display task's flash drain.
        /// Each variant wraps the serialisable value; `flash_key()` returns the
        /// storage key it belongs to.
        ///
        /// Generated by `define_games!` — one Options/Scores/Save triple per game.
        #[allow(clippy::large_enum_variant)]
        pub enum PendingGameData {
            #(#pd_options(<#live_types as crate::plugin::GamePlugin>::Options),)*
            #(#pd_scores(<#live_types as crate::plugin::GamePlugin>::Scores),)*
            #(#pd_save(<#live_types as crate::plugin::GamePlugin>::Save),)*
        }

        impl PendingGameData {
            /// Flash storage key this value should be persisted under.
            pub fn flash_key(&self) -> u16 {
                match self {
                    #(Self::#pd_options(_) => #options_key_idents,)*
                    #(Self::#pd_scores(_) => #scores_key_idents,)*
                    #(Self::#pd_save(_) => #save_key_idents,)*
                }
            }

            /// Serialize this value into `buf` using postcard. Returns the
            /// written byte slice. An empty slice means the variant is a
            /// unit type (`()`) and the caller should skip the flash write.
            pub fn serialize_to<'buf>(
                &self,
                buf: &'buf mut [u8],
            ) -> ::postcard::Result<&'buf mut [u8]> {
                match self {
                    #(Self::#pd_options(v) => ::postcard::to_slice(v, buf),)*
                    #(Self::#pd_scores(v) => ::postcard::to_slice(v, buf),)*
                    #(Self::#pd_save(v) => ::postcard::to_slice(v, buf),)*
                }
            }
        }

        // ── Game-data key + size table ────────────────────────────────────
        //
        // Every (flash_key, postcard_max_size) pair for every game slot.
        // The loader in `storage.rs` iterates this and skips entries where
        // `size == 0` (unit-type `()` slots that are never written to flash).
        // Three entries per game: Options, Scores, Save — in registration order.

        /// All game-data flash keys paired with their worst-case serialised
        /// byte size. Generated by `define_games!`. The loader iterates this
        /// and skips slots where `size == 0` (unit-type `()` — never stored).
        pub const ALL_GAME_DATA_KEY_SLOTS: [(u16, usize); #count * 3] = [
            #(
                (
                    #options_key_idents,
                    <<#live_types as crate::plugin::GamePlugin>::Options
                        as ::postcard::experimental::max_size::MaxSize>::POSTCARD_MAX_SIZE,
                ),
                (
                    #scores_key_idents,
                    <<#live_types as crate::plugin::GamePlugin>::Scores
                        as ::postcard::experimental::max_size::MaxSize>::POSTCARD_MAX_SIZE,
                ),
                (
                    #save_key_idents,
                    <<#live_types as crate::plugin::GamePlugin>::Save
                        as ::postcard::experimental::max_size::MaxSize>::POSTCARD_MAX_SIZE,
                ),
            )*
        ];

        // ── PersistedGames ────────────────────────────────────────────────

        /// Always-resident per-game persistent state — survives regardless of
        /// which game (if any) is currently active.
        ///
        /// Generated by `define_games!` — one `GameData<LiveType>` field per game.
        #[derive(Default)]
        struct PersistedGames {
            #(#field_names: crate::plugin::GameData<#live_types>,)*
        }

        // ── ActiveGame ────────────────────────────────────────────────────

        /// Only the currently active game's live session is resident — sized
        /// to the largest variant rather than the sum of all games.
        ///
        /// Generated by `define_games!`.
        #[allow(clippy::large_enum_variant)]
        enum ActiveGame {
            None,
            #(#variant_names(crate::plugin::InPlaceSlot<#live_types>),)*
        }

        /// Bytes occupied by resident active-game storage.
        pub const ACTIVE_GAME_STORAGE_BYTES: usize = core::mem::size_of::<ActiveGame>();

        /// Conservative construction stack estimate; in-place sessions provide
        /// their own estimate rather than charging resident pools to stack.
        pub const GAME_ENTRY_STACK_BYTES: usize = {
            let mut largest = 0;
            #(
                let bytes = <#live_types as crate::plugin::GamePlugin>::SESSION_ENTRY_STACK_BYTES;
                if bytes > largest { largest = bytes; }
            )*
            largest
        };

        impl ActiveGame {
            /// Monotonic frame counter from the live session, or 0 if idle.
            fn game_stamp(&self) -> u32 {
                match self {
                    Self::None => 0,
                    #(
                        Self::#variant_names(live) =>
                            <#live_types as crate::plugin::GamePlugin>::stamp(live),
                    )*
                }
            }
        }

        /// Options, scores, saves, and queued writes outlive screen sessions.
        #[derive(Default)]
        pub struct GameDataStore {
            persisted: PersistedGames,
        }

        impl GameDataStore {
            pub fn new() -> Self { Self::default() }
            // ── Persistence — load from flash ─────────────────────────

            /// Apply raw flash bytes directly to the matching persisted slot,
            /// identified by `key`. Mirrors `apply_global_settings_setting` in the
            /// settings macro — storage iterates `ALL_GAME_DATA_KEY_SLOTS` and
            /// calls this once per key, bypassing `PendingGameData` entirely on the
            /// load path. Deserialisation failures are silently ignored (slot keeps
            /// its `Default` value), matching the settings pattern.
            pub fn apply_game_data_bytes(&mut self, key: u16, bytes: &[u8]) {
                match key {
                    #(
                        #options_key_idents => {
                            if let Ok(v) = ::postcard::from_bytes(bytes) {
                                self.persisted.#field_names.options.val = v;
                            }
                        }
                        #scores_key_idents => {
                            if let Ok(v) = ::postcard::from_bytes(bytes) {
                                self.persisted.#field_names.scores = v;
                            }
                        }
                        #save_key_idents => {
                            if let Ok(v) = ::postcard::from_bytes(bytes) {
                                self.persisted.#field_names.save = v;
                            }
                        }
                    )*
                    _ => {}
                }
            }

            /// Drain the next pending game-data write, if any. Call in a loop
            /// until `None` to flush all pending options/scores/saves to flash.
            pub fn take_next_pending_game_data(&mut self) -> Option<PendingGameData> {
                #(
                    if let Some(v) = self.persisted.#field_names.options.take_pending() {
                        return Some(PendingGameData::#pd_options(v));
                    }
                    if let Some(v) = self.persisted.#field_names.take_scores_if_dirty() {
                        return Some(PendingGameData::#pd_scores(v));
                    }
                    if let Some(v) = self.persisted.#field_names.take_save_if_dirty() {
                        return Some(PendingGameData::#pd_save(v));
                    }
                )*
                None
            }

        }

        // ── GamesHost ─────────────────────────────────────────────────────

        /// Owns one active game's live session; persistent data is passed separately.
        /// Generated dispatch routes through GamePlugin.
        pub struct GamesHost {
            active_game: Option<GameId>,
            active: ActiveGame,
            /// Incremented each time the active game's physics stamp advances.
            /// The renderer compares its cached copy to detect whether a strip
            /// redraw is needed this iteration.
            draw_stamp: u32,
        }

        impl Default for GamesHost {
            fn default() -> Self {
                Self {
                    active_game: None,
                    active: ActiveGame::None,
                    draw_stamp: 0,
                }
            }
        }

        impl GamesHost {
            /// # Safety
            /// Destination must be aligned writable storage with no live host.
            pub unsafe fn init_in_place(destination: *mut Self) {
                unsafe {
                    core::ptr::addr_of_mut!((*destination).active_game).write(None);
                    core::ptr::addr_of_mut!((*destination).active).write(ActiveGame::None);
                    core::ptr::addr_of_mut!((*destination).draw_stamp).write(0);
                }
            }

            #(
                #[inline(never)]
                fn #constructor_names(
                    destination: *mut ActiveGame,
                    ctx: crate::plugin::SessionContext,
                    data: &crate::plugin::GameData<#live_types>,
                ) {
                    // Install empty storage first. Construct session through
                    // its final payload address, never as an enum temporary.
                    // SAFETY: sole caller replaced previous value with None.
                    unsafe {
                        destination.write(ActiveGame::#variant_names(crate::plugin::InPlaceSlot::empty()));
                        if let ActiveGame::#variant_names(slot) = &mut *destination {
                            slot.initialize(|destination| <#live_types as crate::plugin::GamePlugin>::init_session(destination, ctx, data));
                        }
                    }
                }
            )*

            // Keep each game poll in its own frame. Otherwise LLVM can merge
            // every game's locals into this enum-dispatch frame.
            #(
                #[inline(never)]
                fn #tick_helpers(
                    live: &mut crate::plugin::InPlaceSlot<#live_types>,
                    now_ms: u64,
                    data: &mut crate::plugin::GameData<#live_types>,
                ) -> crate::plugin::GameRequest {
                    <#live_types as crate::plugin::GamePlugin>::tick(live, now_ms, data)
                }

                #[inline(never)]
                fn #input_helpers(
                    live: &mut crate::plugin::InPlaceSlot<#live_types>,
                    c: &crate::input::GameControls,
                    data: &mut crate::plugin::GameData<#live_types>,
                ) -> (bool, crate::plugin::GameRequest) {
                    <#live_types as crate::plugin::GamePlugin>::handle_input(live, c, data)
                }

                #[inline(never)]
                fn #draw_helpers<D>(
                    live: &mut crate::plugin::InPlaceSlot<#live_types>,
                    target: &mut D,
                    needs_full: bool,
                    back_idx: usize,
                    data: &crate::plugin::GameData<#live_types>,
                ) -> bool
                where
                    D: embedded_graphics::draw_target::DrawTarget<
                            Color = supren_render::Rgb444,
                        > + supren_render::RawPixelBytes,
                {
                    <#live_types as crate::plugin::GamePlugin>::draw(
                        live, target, needs_full, back_idx, data)
                }
            )*

            /// Create a new, idle host.
            pub fn new() -> Self {
                Self::default()
            }

            // ── Query ─────────────────────────────────────────────────

            /// Which game the user has entered, if any.
            pub fn active_game_id(&self) -> Option<GameId> {
                self.active_game
            }

            /// Current draw stamp — incremented whenever the active game's
            /// physics stamp advances.
            pub fn draw_stamp(&self) -> u32 {
                self.draw_stamp
            }

            /// Whether this host manages the given game (always `true` — every
            /// registered game is managed).
            pub fn manages(&self, _game: GameId) -> bool {
                true
            }

            // ── Game lifecycle ────────────────────────────────────────

            /// Enter a game from the games list. Re-entering the currently
            /// active game is a no-op (in-progress run is preserved); switching
            /// constructs the new game's live session fresh, discarding the old
            /// one. `now_ms` seeds both the session clock and the RNG.
            pub fn enter_game(&mut self, game: GameId, now_ms: u64, data: &GameDataStore) {
                if self.active_game == Some(game) {
                    return;
                }
                let ctx = crate::plugin::SessionContext { now_ms, seed: now_ms };
                self.active = ActiveGame::None;
                match game {
                    #(
                        GameId::#variant_names => Self::#constructor_names(
                            core::ptr::addr_of_mut!(self.active),
                            ctx,
                            &data.persisted.#field_names,
                        ),
                    )*
                }
                self.active_game = Some(game);
                // Run optional post-construction hooks (e.g. Balmung's `start()`).
                match &mut self.active {
                    ActiveGame::None => {}
                    #(
                        ActiveGame::#variant_names(live) => {
                            <#live_types as crate::plugin::GamePlugin>::post_start(live);
                        }
                    )*
                }
            }

            /// Leave the current game (renderer navigated away).
            #[inline(never)]
            pub fn leave_game(&mut self) {
                self.active_game = None;
                self.active = ActiveGame::None;
            }

            // ── Per-frame dispatch ────────────────────────────────────

            /// Whether the active session is frozen (game over, sprint done, etc.).
            pub fn is_frozen(&self) -> bool {
                match &self.active {
                    ActiveGame::None => false,
                    #(
                        ActiveGame::#variant_names(live) =>
                            <#live_types as crate::plugin::GamePlugin>::is_frozen(live),
                    )*
                }
            }

            /// Compact fingerprint of visual state for render-gating.
            pub fn visual_key(&self, now_ms: u64) -> u64 {
                match &self.active {
                    ActiveGame::None => 0,
                    #(
                        ActiveGame::#variant_names(live) =>
                            <#live_types as crate::plugin::GamePlugin>::visual_key(live, now_ms),
                    )*
                }
            }

            /// Whether the active game needs a single persistent framebuffer
            /// (incremental rendering) rather than double-buffered ping-pong.
            pub fn wants_single_buffer(&self) -> bool {
                match &self.active {
                    ActiveGame::None => false,
                    #(
                        ActiveGame::#variant_names(live) =>
                            <#live_types as crate::plugin::GamePlugin>::wants_single_buffer(live),
                    )*
                }
            }

            /// Preferred frame rate in millihertz for the active game.
            pub fn preferred_frame_rate_millihz(&self) -> Option<u32> {
                match &self.active {
                    ActiveGame::None => None,
                    #(
                        ActiveGame::#variant_names(live) =>
                            <#live_types as crate::plugin::GamePlugin>
                                ::preferred_frame_rate_millihz(live),
                    )*
                }
            }

            /// Tight screen-row damage bands for the strip renderer. Returns
            /// `None` when no game is active or the game has no band-level info.
            pub fn dirty_regions(
                &mut self,
                display_h: i32,
            ) -> Option<crate::plugin::DirtyRegions> {
                match &mut self.active {
                    ActiveGame::None => None,
                    #(
                        ActiveGame::#variant_names(live) => {
                            let r = <#live_types as crate::plugin::GamePlugin>
                                ::dirty_regions(live, display_h);
                            if r.iter().any(|b| b.is_some()) { Some(r) } else { None }
                        }
                    )*
                }
            }

            /// Screen-row viewport for the active game. `None` = full-screen.
            pub fn content_rows(
                &self,
                display_w: i32,
                display_h: i32,
            ) -> Option<(i32, i32)> {
                match &self.active {
                    ActiveGame::None => None,
                    #(
                        ActiveGame::#variant_names(live) => {
                            <#live_types as crate::plugin::GamePlugin>
                                ::content_rows(live, display_w, display_h)
                        }
                    )*
                }
            }


            /// Map controls to the active game's input handler.
            #[inline(never)]
            pub fn handle_input(
                &mut self,
                c: &crate::input::GameControls,
                data: &mut GameDataStore,
            ) -> crate::host::UpdateOutput {
                let out = match &mut self.active {
                    ActiveGame::None => crate::host::UpdateOutput {
                        redraw: false,
                        request: crate::host::HostRequest::None,
                    },
                    #(
                        ActiveGame::#variant_names(live) => {
                            let (redraw, req) = Self::#input_helpers(
                                live, c, &mut data.persisted.#field_names);
                            let request = match req {
                                crate::plugin::GameRequest::Quit =>
                                    crate::host::HostRequest::Quit,
                                _ => crate::host::HostRequest::None,
                            };
                            crate::host::UpdateOutput { redraw, request }
                        }
                    )*
                };
                if matches!(out.request, crate::host::HostRequest::Quit) {
                    self.leave_game();
                }
                out
            }

            /// Advance time-based state for the active game.
            #[inline(never)]
            pub fn tick(&mut self, now_ms: u64, data: &mut GameDataStore) -> crate::host::HostRequest {
                let stamp_before = self.active.game_stamp();
                let req = match &mut self.active {
                    ActiveGame::None => crate::plugin::GameRequest::None,
                    #(
                        ActiveGame::#variant_names(live) => {
                            Self::#tick_helpers(live, now_ms, &mut data.persisted.#field_names)
                        }
                    )*
                };
                if self.active.game_stamp() != stamp_before {
                    self.draw_stamp = self.draw_stamp.wrapping_add(1);
                }
                if matches!(req, crate::plugin::GameRequest::Quit) {
                    self.leave_game();
                    return crate::host::HostRequest::Quit;
                }
                crate::host::HostRequest::None
            }

            /// Drains one audio event from the active game's simulation.
            pub fn take_audio_event(&mut self) -> Option<crate::plugin::GameAudioEvent> {
                match &mut self.active {
                    ActiveGame::None => None,
                    #(
                        ActiveGame::#variant_names(live) => {
                            <#live_types as crate::plugin::GamePlugin>::take_audio_event(live)
                        }
                    )*
                }
            }

            /// Render the active game via the embedded-graphics `DrawTarget` path.
            /// Returns `true` if the draw was handled, `false` if no game is active
            /// (the caller should fall back to raw-framebuffer rendering instead).
            #[inline(never)]
            pub fn draw<D>(
                &mut self,
                target: &mut D,
                needs_full: bool,
                back_idx: usize,
                data: &GameDataStore,
            ) -> bool
            where
                D: embedded_graphics::draw_target::DrawTarget<
                        Color = supren_render::Rgb444,
                    > + supren_render::RawPixelBytes,
            {
                match &mut self.active {
                    ActiveGame::None => false,
                    #(
                        ActiveGame::#variant_names(live) => {
                            Self::#draw_helpers(
                                live, target, needs_full, back_idx,
                                &data.persisted.#field_names,
                            )
                        }
                    )*
                }
            }

            /// Render the active game into a packed RGB444 strip buffer — the
            /// `draw_raw` path used by games that blit directly into raw bytes
            /// rather than using the embedded-graphics `DrawTarget` path.
            /// Returns `true` if the game handled the draw.
            pub fn draw_raw(&mut self, buf: crate::plugin::StripBuf<'_>, data: &GameDataStore) -> bool {
                match &mut self.active {
                    ActiveGame::None => false,
                    #(
                        ActiveGame::#variant_names(live) => {
                            <#live_types as crate::plugin::GamePlugin>::draw_raw(
                                live,
                                buf,
                                &data.persisted.#field_names,
                            )
                        }
                    )*
                }
            }

            /// Run each game's once-per-frame draw preparation before the
            /// strip loop begins. See [`crate::plugin::GamePlugin::prepare_draw`].
            pub fn prepare_draw(&mut self) {
                match &mut self.active {
                    ActiveGame::None => {}
                    #(
                        ActiveGame::#variant_names(live) => {
                            <#live_types as crate::plugin::GamePlugin>::prepare_draw(live)
                        }
                    )*
                }
            }
        }

        // ── Storage size constants ────────────────────────────────────────
        //
        // These require `MaxSize` (postcard::experimental::max_size::MaxSize)
        // on every `Options`, `Scores`, and `Save` associated type — satisfied
        // once all `GamePlugin` implementors derive or manually impl `MaxSize`.
        //
        // Alignment formula mirrors sequential-storage map overhead:
        //   ((size + 8) + 3) / 4 * 4   (8 bytes overhead, rounded to 4-byte word)

        /// Estimated total persistent-flash usage across all registered game data
        /// (options + scores + save per game, aligned to 4-byte words with 8 bytes
        /// of sequential-storage overhead per entry). Add to
        /// `supren_core::settings::ESTIMATED_STORAGE_USAGE` for the real total.
        pub const ESTIMATED_GAME_DATA_FLASH_USAGE: usize = {
            let mut total: usize = 0;
            #(
                total += (
                    <<#live_types as crate::plugin::GamePlugin>::Options
                        as ::postcard::experimental::max_size::MaxSize>::POSTCARD_MAX_SIZE
                    + 11
                ) / 4 * 4;
                total += (
                    <<#live_types as crate::plugin::GamePlugin>::Scores
                        as ::postcard::experimental::max_size::MaxSize>::POSTCARD_MAX_SIZE
                    + 11
                ) / 4 * 4;
                total += (
                    <<#live_types as crate::plugin::GamePlugin>::Save
                        as ::postcard::experimental::max_size::MaxSize>::POSTCARD_MAX_SIZE
                    + 11
                ) / 4 * 4;
            )*
            total
        };

        /// Largest single serialised game-data entity — sizes the flash write
        /// scratch buffer in `supren`'s `tasks/storage.rs`.
        pub const LARGEST_GAME_DATA_ENTITY_SIZE: usize = {
            let mut max: usize = 0;
            #(
                {
                    let s = <<#live_types as crate::plugin::GamePlugin>::Options
                        as ::postcard::experimental::max_size::MaxSize>::POSTCARD_MAX_SIZE;
                    if s > max { max = s; }
                }
                {
                    let s = <<#live_types as crate::plugin::GamePlugin>::Scores
                        as ::postcard::experimental::max_size::MaxSize>::POSTCARD_MAX_SIZE;
                    if s > max { max = s; }
                }
                {
                    let s = <<#live_types as crate::plugin::GamePlugin>::Save
                        as ::postcard::experimental::max_size::MaxSize>::POSTCARD_MAX_SIZE;
                    if s > max { max = s; }
                }
            )*
            max
        };
    };

    Ok(out)
}
