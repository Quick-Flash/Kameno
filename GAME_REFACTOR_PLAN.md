# Game Architecture Refactoring Plan

## Current State Audit

### Per-Game Feature Matrix

| Game | Start Menu | Options | Pause | Scores | Saves | Progress | Input | Rendering |
|------|-----------|---------|-------|--------|-------|----------|-------|-----------|
| **Tetris** | `tetris_menu.rs` (shared GameMenu) | `tetris_options.rs` (shared GameOptions) | shared `game_pause.rs` | HighScores + Sprint | — | — | `renderer/tetris.rs` | `pages/tetris.rs` + `tetris_theme.rs` |
| **Snake** | `snake_menu.rs` (shared) | `snake_options.rs` (shared) | shared pause | HighScores | — | — | `renderer/snake.rs` | `pages/snake.rs` + `snake_theme.rs` |
| **2048** | `game2048_menu.rs` (shared) | **none** | shared pause | HighScores | — | — | `renderer/game2048.rs` | `pages/game2048.rs` + `game2048_theme.rs` |
| **Uncle Worm** | `uncleworm_menu.rs` (shared) | `uncleworm_options.rs` (shared) | shared pause | HighScores | — | — | `renderer/uncleworm.rs` | `pages/uncleworm.rs` + `uncleworm_theme.rs` |
| **Block Dude** | `blockdude_menu.rs` (shared) | **none** | shared pause | — | — | best-moves (`BlockDudeProgress`) | `renderer/blockdude.rs` | `pages/blockdude.rs` + `blockdude_theme.rs` + `blockdude_art.rs` + `blockdude_levels.rs` |
| **Minesweeper** | `minesweeper_menu.rs` (shared) | `minesweeper_options.rs` (shared) | shared pause | HighScores | — | — | `renderer/minesweeper.rs` | `pages/minesweeper.rs` + `minesweeper_theme.rs` |
| **Celeste** | **own title screen** (in-game PICO-8) | **none** | **own pause** (PICO-8 overlay) | — | save slots | — | `renderer/celeste.rs` | `pages/celeste.rs` (PICO-8 framebuf blit) |
| **Celeste 2** | **own title screen** (in-game PICO-8) | **none** | **own pause** (PICO-8 overlay) | — | save slots | — | `renderer/celeste2.rs` | `pages/celeste.rs` (shared with C1) |
| **Arduventure** | **own title screen** (in-game) | **none** | **no pause** (own in-game menu) | — | save slots | — | `renderer/arduventure.rs` | `pages/arduventure.rs` (mono framebuf blit) |

### Three Distinct Game Archetypes

1. **"Standard" games** (Tetris, Snake, 2048, Uncle Worm, Block Dude, Minesweeper):
   Use shared GameMenu → GameOptions → GamePlay → shared GamePause → GameScores flow.
   Each needs its own `_menu.rs`, maybe `_options.rs`, `_theme.rs`, gameplay `page`.

2. **PICO-8 games** (Celeste, Celeste 2):
   Skip GameMenu entirely (own title screen inside gameplay). Own PICO-8-styled pause
   overlay. Own save/load slot picker. No options, no scores table. The only shared page
   infrastructure they touch is the framebuffer borders.

3. **Arduboy games** (Arduventure):
   Skip GameMenu entirely (own title screen inside gameplay). No external pause menu at
   all (has own in-game menu handling save/load/quit). No options, no scores. Only shared
   page infrastructure is the framebuffer borders.

### Where Each Game's Code Lives Today (9-way split)

For each game, code is spread across:

| Location | What lives there |
|----------|-----------------|
| `games/src/<game>.rs` (flat file!) | Core logic struct |
| `games/src/options.rs` (shared!) | Options types for ALL games |
| `games/src/scores.rs` (shared!) | Score types for ALL games |
| `games/src/session.rs` (Tetris only) | TetrisSession wrapper |
| `supren-core/ui/renderer/<game>.rs` | Input handling |
| `supren-core/ui/renderer.rs` | GameSession variant, ensure_session arm, handle_game_endings arm, menu trigger arm, option adjust arm, persistence getters/setters, render dispatch |
| `supren-core/ui/pages/<game>.rs` | Gameplay rendering |
| `supren-core/ui/pages/<game>_menu.rs` | Start menu (standard games only) |
| `supren-core/ui/pages/<game>_options.rs` | Options page (4 games only) |
| `supren-core/ui/pages/<game>_theme.rs` | Theme/decoration drawing |
| `supren/src/tasks/display.rs` | Flash load/save wiring (per-game boilerplate) |

**Adding a new game requires touching 8+ files across 3 crates and adding arms to 10+ match statements.**

### The Cross-Crate Problem

- `games` crate: `no_std`, depends only on `serde` + `libm`. Contains core logic.
- `supren-core` crate: depends on `embedded-graphics`, `matrix-gui`, `lcd-async`, `embassy-time`. Contains ALL rendering, input mapping, menu logic, and persistence glue.
- `supren` crate (firmware binary): contains the display task with per-game flash load/save boilerplate.

The rendering and UI types (`Ui`, `DrawTarget`, `Rgb565`, `matrix-gui` widgets) live in `supren-core`, so games can't currently render themselves from the `games` crate. This forces every game's visual code to live in `supren-core/ui/pages/`, disconnected from its logic.

## Proposed Architecture

### Goal

A game is a **single directory** in the `games` crate. Everything game-specific lives there: logic, options, input mapping, session management, save types, rendering, menu structure. `supren-core` provides only generic infrastructure that dispatches to game-provided trait methods. Adding a new game = adding one directory + registering it in a list.

### Key Design: `GamePlugin` Trait

```rust
// games/src/plugin.rs

/// Controls fed to the game each frame.
pub struct GameControls {
    pub raw: RawButtons,       // physically-down-right-now booleans
    pub up: ButtonAction,
    pub down: ButtonAction,
    pub left: ButtonAction,
    pub right: ButtonAction,
    pub a: ButtonAction,
    pub b: ButtonAction,
    pub x: ButtonAction,
    pub y: ButtonAction,
    pub center: ButtonAction,
    pub start: ButtonAction,
    pub back: ButtonAction,
    pub encoder: EncoderAction,
}

/// What the game tells the framework to do after handling input or a tick.
pub enum GameRequest {
    /// Nothing special.
    None,
    /// Navigate to the framework's pause menu.
    Pause,
    /// Game ended — here's the final score for the leaderboard.
    GameOver(ScoreEntry),
    /// Game ended — sprint time for the sprint leaderboard.
    SprintDone { time_ms: u32, level: u8 },
    /// Persist my save data now.
    Save,
    /// Quit back to the games list (or game menu).
    Quit,
}

/// What a game needs from the framework to create a session.
pub struct SessionContext {
    pub now_ms: u64,
    pub seed: u32,
}

/// Marker for games that don't use a feature.
pub struct Unused;

/// The universal game contract. Every game implements this.
pub trait GamePlugin: Sized {
    /// Unique identifier.
    const ID: GameId;
    /// Display name on the games list.
    const NAME: &'static str;

    // ── Opt-in capabilities (default = nothing) ─────────────────────

    /// Options type (Serialize + Deserialize + Default). `Unused` = no options.
    type Options: Default + Copy = Unused;
    /// Save data type. `Unused` = no saves.
    type SaveData: Default + Copy = Unused;
    /// Progress data type (e.g. BlockDudeProgress). `Unused` = no progress.
    type Progress: Default + Copy = Unused;

    /// Does this game have its own title/start screen inside gameplay?
    /// If true, selecting from the games list goes straight to GamePlay.
    /// If false, the framework shows the standard GameMenu first.
    const SELF_MANAGED_MENU: bool = false;

    /// Does this game handle its own pause (including no pause at all)?
    /// If true, the framework never shows its generic pause page.
    const SELF_MANAGED_PAUSE: bool = false;

    /// Does this game have a high-score table?
    const HAS_SCORES: bool = false;

    /// Does this game have a sprint/time-attack table?
    const HAS_SPRINT: bool = false;

    // ── Menu structure (for standard games) ─────────────────────────

    /// Start menu items. Framework auto-adds START (index 0) and BACK (last).
    /// Items like "SPRINT", "OPTIONS", "SCORES" go here.
    /// Only used when SELF_MANAGED_MENU is false.
    fn extra_menu_items() -> &'static [&'static str] { &[] }

    /// Handle an extra menu item being triggered (by index into extra_menu_items).
    /// Return a GameRequest (e.g. GameRequest::None to let framework handle).
    fn on_extra_menu_item(index: usize) -> GameRequest { GameRequest::None }

    // ── Session lifecycle ───────────────────────────────────────────

    /// Create a new game session.
    fn new_session(ctx: SessionContext, opts: &Self::Options, saves: &Self::SaveData) -> Self;

    /// Map controls to game actions. Returns whether the display changed.
    fn handle_input(&mut self, c: GameControls) -> GameRequest;

    /// Advance time-based state (gravity, timers). Called every frame.
    fn tick(&mut self, now_ms: u64) -> bool { false }

    /// Is the game frozen (game over / sprint done)?
    fn is_frozen(&self) -> bool { false }

    /// Visual-change fingerprint for render gating.
    fn visual_key(&self) -> u64;

    // ── Rendering ───────────────────────────────────────────────────
    // Games render themselves. The framework provides a render target.
    // Standard games get `&mut Ui<D, Rgb565>` (embedded-graphics widgets).
    // PICO-8/Arduboy games get raw framebuffer bytes.
    //
    // Exact rendering API TBD — see discussion below.
}
```

### The Rendering Problem

The `games` crate currently has zero rendering deps. Games that use `embedded-graphics` rendering (Tetris, Snake, etc.) would need that dependency. Games that render to their own framebuffer (Celeste, Arduventure) already do.

**Solution: feature-gated rendering deps in the `games` crate.**

```toml
# games/Cargo.toml
[features]
default = []
# Enable when building for the actual display (supren-core enables this).
# Not enabled for host-only tests.
render = ["embedded-graphics", "matrix-gui", "multi-mono-font"]

[dependencies]
embedded-graphics = { workspace = true, optional = true }
matrix-gui = { version = "0.3.0", features = ["part"], optional = true }
multi-mono-font = { version = "0.5", optional = true }
```

- Game logic + tests work without `render` (pure logic, no display deps)
- `supren-core` enables `supren-games/render` in its `Cargo.toml`
- Rendering code in each game module is behind `#[cfg(feature = "render")]`
- Theme files, menu rendering, options page rendering all move into the game's own directory

### Per-Game Directory Structure (target state)

```
games/src/
  plugin.rs          # GamePlugin trait + GameControls + GameRequest
  lib.rs             # pub mod for each game + registry
  tetris/
    mod.rs           # Tetris struct, GamePlugin impl
    session.rs       # TetrisSession (timing, gravity, lock delay)
    options.rs       # TetrisOptions
    render.rs        # gameplay rendering (cfg render)
    menu.rs          # menu items, options page (cfg render)
    theme.rs         # decorative drawing (cfg render)
  snake/
    mod.rs           # Snake struct, GamePlugin impl
    options.rs       # SnakeOptions, SnakeSize
    render.rs        # gameplay rendering (cfg render)
    menu.rs          # menu items (cfg render)
    theme.rs         # decorative drawing (cfg render)
  game2048/
    mod.rs           # Game2048 struct, GamePlugin impl
    render.rs
    theme.rs
  uncleworm/
    mod.rs
    options.rs
    render.rs
    theme.rs
  blockdude/
    mod.rs
    levels.rs
    render.rs
    theme.rs
    art.rs
  minesweeper/
    mod.rs
    options.rs
    render.rs
    theme.rs
  celeste/
    mod.rs           # CelesteGame struct, GamePlugin impl
    game.rs, objects.rs, data.rs, math.rs  # (existing)
    pico8.rs, renderer.rs                  # (existing PICO-8 layer)
    save.rs          # save slot types
    ui.rs            # title/pause/save-slot overlay rendering
  celeste2/
    ...              # same pattern
  arduventure/
    ...              # same pattern (already has a directory)
```

### What Stays in `supren-core`

Only **generic infrastructure** — zero game-specific code:

- `renderer.rs`: Generic `GameSession` enum (or a trait object / existential), generic dispatch for `handle_input` → `plugin.handle_input()`, generic `ensure_session`, generic `handle_game_endings`, generic options/menu/pause/scores page logic
- `pages/game_pause.rs`: Generic pause page (unchanged, called only for `!SELF_MANAGED_PAUSE` games)
- `pages/game_scores.rs`: Generic scores page (unchanged)
- `pages/game_initials.rs`: Generic initials entry (unchanged)
- `pages/game_theme.rs`: Shared drawing primitives (block words, menu buttons, option rows)
- `pages/games.rs`: Games list (generated from the registry)

**All per-game `_menu.rs`, `_options.rs`, `_theme.rs`, gameplay page files are deleted from `supren-core/ui/pages/`.**

### What Stays in `supren/src/tasks/display.rs`

Generic persistence loop — **no per-game boilerplate**:

```rust
// Instead of 9 individual take_pending_* calls:
for pending in renderer.drain_pending_saves() {
    match try_queue_flash_write(pending.key, &pending.bytes) {
        Ok(()) => defmt::info!("game data saved: key={}", pending.key),
        Err(e) => defmt::warn!("game save failed: {:?}", defmt::Debug2Format(&e)),
    }
}

// Instead of 9 individual load_value + set_* calls at startup:
renderer.load_all_game_data(|key| load_value(key).await).await;
```

## Migration Order

### Phase 1: Game directories in `games/` crate ✅ COMPLETE
Move flat files into per-game directories. Move options out of shared `options.rs`.
Move `TetrisSession` out of shared `session.rs`. No behavior changes.
**Risk: low. Pure file moves + re-exports.**

### Phase 2: `render` feature + rendering deps ✅ COMPLETE
Add feature-gated rendering deps to `games` crate. Move all 6 standard games'
theme/page/menu/options rendering into their own directories (Snake, Tetris,
Game2048, UncleWorm, BlockDude, Minesweeper). supren-core pages converted to
re-export shims. Shared UI infra (display, game_theme, board) in `games/src/ui/`.
Verify host tests still work without `render`.
**Risk: medium. Dependency graph change.**

### Phase 3: `GamePlugin` trait scaffold ✅ COMPLETE
Defined the trait in `games/src/plugin.rs` with `GameControls`, `GameRequest`,
`SessionContext` types. Moved `ButtonAction`, `EncoderAction`, `RawButtons`
from supren-core to `games/src/input.rs` (supren-core re-exports).
Implemented `GamePlugin` for Snake as the pilot (`games/src/snake/plugin.rs`).
Wired `renderer.rs` to call through the trait for Snake (`is_frozen`,
`visual_key`, `new_session`, `handle_input`) while keeping old match arms for
everything else. Added `to_game_controls()` converter in renderer.rs.
**Risk: medium. Dual-path while migrating.**

### Phase 4: Migrate remaining standard games ✅ COMPLETE
Tetris, 2048, Uncle Worm, Block Dude, Minesweeper — all implemented.

**Per-game plugin files created:**
- `games/src/game2048/plugin.rs` — `Options = ()`, no tick, d-pad moves
- `games/src/uncleworm/plugin.rs` — `Options = UncleWormOptions`, raw steering
- `games/src/tetris/plugin.rs` — `Options = TetrisSessionOptions` (opts + mode),
  full input mapping including soft drop, hard drop, rotation
- `games/src/blockdude/plugin.rs` — `Options = BlockDudeOptions` (level),
  in-play input only (won-state + progress recording stay in renderer)
- `games/src/minesweeper/plugin.rs` — `Options = MinesweeperOptions`,
  active gameplay input only (post-game + timer visual_key stay in renderer)

**Renderer wiring applied to all 6 standard games:**
- `is_over` arms → `is_frozen()` trait method (Tetris, Snake, Game2048, UncleWorm)
- `visual_key` arms → `visual_key()` trait method (Snake, Game2048, UncleWorm, BlockDude)
- `ensure_session` arms → `new_session(ctx, &opts)` (all 6)
- Input handlers → `GamePlugin::handle_input(g, &gc)` (all 6)
- Removed unused `Move2048` import

**Not yet wired through trait (framework coupling):**
- Tetris `visual_key` (needs `Instant::now()` for blink/pulse/clock)
- Minesweeper `visual_key` (needs `Instant::now()` for timer)
- Minesweeper post-game input (session overlay state + retry)
- BlockDude won-state input (level advance + progress persistence)
- `handle_game_endings` match arms (framework navigation)

### Phase 5: Migrate self-managed games ✅ COMPLETE
Celeste, Celeste 2, Arduventure — all have GamePlugin impls. These games are
deeply framework-coupled (own title/pause/save UI, Pico8 subsystem, embassy
time for session init), so the trait covers what fits cleanly and documents
what remains in the renderer.

**Plugin files created:**
- `games/src/arduventure/plugin.rs` — `Options = ()`, gameplay button latching,
  `tick` delegates to `advance()`, `visual_key` delegates to `visual_dirty_key()`
- `games/src/celeste/plugin.rs` — `Options = ()`, gameplay button latching
  (but buttons live in GameSession, not CelesteGame — renderer still latches)
- `games/src/celeste2/plugin.rs` — same pattern as Celeste 1

**Renderer wiring:**
- `visual_key` arms → trait method for all three (Celeste, Celeste2, Arduventure)
- `arduventure_input` → `GamePlugin::handle_input` (clean delegation)

**Stays in renderer (framework coupling):**
- Celeste/Celeste2 input: multi-mode (title/pause/save UI) + framework navigation
- Celeste/Celeste2 tick: needs Pico8State subsystem (`set_buttons_raw` + `advance`)
- Celeste/Celeste2 session init: needs `Instant::now()` + pending save load + pico8 init
- Arduventure session init: needs pending save load
- Arduventure tick exit-request handling (session teardown + navigation)

### Phase 6: Generic persistence ✅ COMPLETE
Unified the 8 simple take-and-write pending slots (options, saves, progress)
into a single drain API, replacing per-game boilerplate in display.rs.

**New types:**
- `PendingGameData` enum in `renderer.rs` — 8 variants for TetrisOptions,
  SnakeOptions, UncleWormOptions, MinesweeperOptions, BlockDudeProgress,
  CelesteSaves, Celeste2Saves, ArduventureSaves

**New methods:**
- `UiRenderer::take_next_pending_game_data()` — drains pending slots one at
  a time; call in a loop until `None`

**Display task simplification:**
- 8 separate `if let Some(...)` blocks → single `while let` loop calling
  `write_pending_game_data()` helper that maps variant → flash key + write

**Removed:**
- `take_pending_tetris_options()`, `take_pending_snake_options()`,
  `take_pending_uncleworm_options()`, `take_pending_minesweeper_options()`,
  `take_pending_blockdude_progress()`, `take_pending_celeste_saves()`,
  `take_pending_celeste2_saves()` (all inlined into the drain method)
- `take_pending_arduventure_saves()` made private (still needed for its
  game-session extraction logic)

**Not unified (merge logic):**
- `take_pending_score()` — needs merge into game_scores table + writeback
- `take_pending_sprint()` — needs merge into sprint_scores + writeback
- `set_*` loading methods — each does type-specific work (sanitization,
  repaint triggers); consolidation would add complexity without reducing LOC

### Phase 7: Clean up renderer.rs ✅ COMPLETE
Unified all `GameSession` match arms to delegate through `GamePlugin` trait
methods wherever possible, and consolidated the score-submission boilerplate.

**Trait signature change:**
- `GamePlugin::visual_key(&self)` → `visual_key(&self, now_ms: u64)` — lets
  Tetris (blink/pulse/sprint clock) and Minesweeper (live timer) compute the
  full visual key without renderer-side overrides.

**Uniform delegation (all 9 arms are now one-liner trait calls):**
- `is_over()` → `game.is_frozen()` for all 9 variants (was mixed: 4 trait,
  5 hardcoded `false`)
- `visual_key()` → `game.visual_key(now_ms)` for all 9 variants (was mixed:
  7 trait, Tetris + Minesweeper had inline time-dependent logic)

**handle_game_endings consolidation:**
- Extracted `EndResult` enum (Points / Sprint / SprintTopOut)
- Phase 1: match extracts results from session (releases borrow)
- Phase 2: generic handler for placement check / initials / dwell
- Snake, Game2048, UncleWorm collapsed from 3×15-line blocks to 3 one-liners
- 5 no-op arms (BlockDude/Celeste/Celeste2/Minesweeper/Arduventure) → wildcard

**Not removed (still needed):**
- `GameSession` enum — no `no_std` alternative to per-variant dispatch yet
- `OptState` / `GameSaves` / `BlockDudeState` — still hold persistent state
- Per-game `renderer/*.rs` submodules — still contain input handlers and
  session init for framework-coupled games (Celeste, Celeste2, Arduventure)

**Scope note (added retroactively):** "COMPLETE" above means the
`GameSession`-level dispatch (`is_over`, `visual_key`, `handle_game_endings`)
was fully unified — it does not mean `renderer.rs` was free of per-game
match statements. A 2026-07 audit found several more, unrelated to
`GameSession`, still hardcoding per-game logic: options-field adjust, the
start-menu `FocusTrigger` routing, `GameScores` header/unit metadata, and
some `GamePlay` dirty-row bookkeeping. See Phase 8.

### Phase 8: Renderer cleanup, round 2 (in progress)
Same spirit as Phase 7 — move per-game *data* and *field logic* out of
`renderer.rs`'s match statements, without disturbing the framework-coupled
parts (session init, PICO-8/Arduboy raw-framebuffer draws, incremental
redraw state machines) that still legitimately need to live there or need a
bigger design change first (see Open Question 2).

**Done:**
- `GameId::scores_meta()` (`games/src/lib.rs`) returns each game's
  `GameScores` header/sub_unit/show_level. Collapsed a 72-line 9-way
  `Model::Points { .. }` match in `render()` to one lookup + the
  Tetris-sprint special case.
- `<Game>Options::adjust(&mut self, item: usize, up: bool)` now lives next
  to each Options struct (`tetris/options.rs`, `snake/options.rs`,
  `uncleworm/options.rs`, `minesweeper/options.rs`), with the `ITEM_*` row
  constants moved there too (`options_page.rs` re-exports them so nothing
  else breaks). `game_option_adjust` in `renderer.rs` collapsed from ~90
  lines of hand-matched field mutation to a 4-line dispatch. Also testable
  from `games`' host test suite now, independent of rendering.
- `GameId::menu_items() -> &'static [MenuItemKind]` (`games/src/lib.rs`)
  declares each game's start-menu rows (`Start`/`Sprint`/`Options`/
  `Scores`/`Levels`); the framework appends BACK itself. The ~110-line
  9-way `(MenuState::GameMenu, MenuAction::FocusTrigger)` match — previously
  a nested per-game match repeating the same 4-5 routing patterns —
  collapsed to one generic match over `MenuItemKind` (~30 lines), with
  Block Dude's one real exception (resetting `bd.level` on Start) folded in
  as a single conditional rather than a duplicated arm. `game_menu_items()`
  is now `self.active_game.menu_items().len() + 1`.
- Collapsed 4 byte-for-byte-identical `GamePlay` dirty-row arms (Snake,
  Game2048, UncleWorm, BlockDude — each just set
  `dirty_rows = Some((0, DISPLAY_HEIGHT))`) into one `A | B | C | D` arm.
- Extracted `IncrementalRedraw<T>` (private to `renderer.rs`) — the
  `needs_full`/`prev_tail: T`/`prev_len`/`prev_stamp` bookkeeping that was
  byte-identical between the `Snake` and `UncleWorm` `GameSession` variants
  (`T` = `(i8,i8)` vs `(i16,i16)`), including matching init and
  full-vs-incremental-repaint logic in `ensure_session` and the `GamePlay`
  draw dispatch. UncleWorm keeps its 3 extra fields (`prev_level`,
  `prev_apple`, `prev_complete`) alongside `redraw` — those aren't shared
  with Snake, so they weren't folded in. This one didn't shrink line count
  much (the struct + its doc comments cost about what the 3 call sites
  saved) — the win is a single definition of the redraw-tracking shape
  instead of 3 places that had to stay in sync by hand. Deliberately did
  *not* attempt to unify this with Minesweeper's redraw bookkeeping, which
  has a different field shape (`post_game_moved`, `prev_cursor`,
  `prev_board_stamp`, `prev_timer_s`, `prev_flag_stamp`) — forcing that
  into the same struct would be premature abstraction for a shape that
  doesn't actually repeat.

Net so far: `renderer.rs` 3073 → 2859 lines (line count is a weak proxy
here — several of these changes traded duplicated logic for a slightly
larger but singular definition). All five changes verified against both
the host test suite (`cargo test -p supren-core -p supren-games`, 359
tests) and the `thumbv8m.main-none-eabihf` firmware target.

**Explicitly not attempted (needs a design decision, not a mechanical
move):**
- The rest of the `GamePlay` draw-dispatch match: Snake/UncleWorm's shared
  bookkeeping is now `IncrementalRedraw<T>` (above), but the match itself is
  still a 9-way dispatch to different page-render functions with different
  signatures — and Celeste/Celeste2/Arduventure defer to a raw-framebuffer
  pass while Minesweeper has its own multi-band diff. Forcing all of these
  together would fight the framework-coupling boundary rather than clean it
  up. Revisit alongside Open Question 2 (`RenderTarget` abstraction).
- Minesweeper's own `needs_full`/`post_game_moved`/`prev_cursor`/
  `prev_board_stamp`/`prev_timer_s`/`prev_flag_stamp` bookkeeping is a
  different shape from `IncrementalRedraw<T>` and wasn't forced to fit it.
- `game_input`'s dispatch to `self.tetris_input(c)` etc. is already a
  1-line-per-arm match; not worth touching on its own.

**Correction to the "RenderTarget or bust" framing above:** most per-game
*rendering* code was already moved to `games` back in Phase 2 —
`supren-core/ui/pages/*.rs` are 7-8 line re-export shims (`pub use
supren_games::tetris::render::*;`). What's left in `renderer.rs` is either
(a) dispatch + hardware-specific dirty-region/double-buffer bookkeeping,
which legitimately belongs in `supren-core` and shouldn't move to the
`no_std`/host-testable `games` crate, or (b) genuine leftover game logic —
which doesn't need a `RenderTarget` abstraction to fix, just finishing the
`GamePlugin` wiring already used by 5 of 9 games. Found and fixed one
instance of (b):

- **Minesweeper's active-gameplay input was implemented twice.** The live
  copy was hand-written in `supren-core/ui/renderer/minesweeper.rs`
  (`move_cursor`/`reveal`/`chord_reveal`/`toggle_flag`/`zoom`, called
  directly against `Minesweeper`). A second, *dead* copy already existed in
  `games/src/minesweeper/plugin.rs`'s `GamePlugin::handle_input` — never
  called anywhere (`GameSession::Minesweeper` dispatched straight to the
  renderer's own handler) — with a latent bug: `now_ms` was hardcoded to
  `0` because `GameControls` had no timestamp field, which would have
  recorded the wrong `end_ms` (used for the post-game elapsed-time display)
  had it ever been wired up.
  - Added `now_ms: u64` to `GameControls` (`games/src/plugin.rs`), threaded
    through from `Instant::now().as_millis()` at all 6 `to_game_controls`
    call sites (harmless no-op for the 5 games that don't need it).
  - Fixed the dead copy's `now_ms` bug and made it the live one:
    `minesweeper_input` now handles only the post-game branch (board
    panning, zoom, retry — genuinely renderer-side, since it interacts with
    `needs_full`/`post_game_moved` overlay-dismissal bookkeeping) and falls
    through to `GamePlugin::handle_input` for active gameplay, matching the
    other 5 standard games.
  - `renderer/minesweeper.rs`: 117 → 71 lines, zero duplicate logic
    remaining.

### Phase 9: Consolidate per-game persistent state ✅ COMPLETE

Prompted by a step back to ask whether all this per-game state could be
organized better. Answer: the *live session* was already correctly
organized (the `GameSession` enum — one game resident at a time, which is
right for a `no_std` device with a fixed RAM budget; see Open Question 1
for why that part isn't changing). What was actually scattered was each
game's *persistent extras* — options, save slots, Block Dude's best-moves —
spread across six unevenly-shaped `UiRenderer` fields (four separate
`OptState<T>` fields, a `GameSaves` struct awkwardly holding two games'
save slots together plus a third game's pending-load floating outside it,
and a fully separate `BlockDudeState`).

**Done:**
- Generalized `OptState<T>` → `Persisted<T>` (same val/backup/pending
  shape) and reused it for save slots and Block Dude's progress, not just
  options — `backup` simply goes unused for those (harmless; avoided adding
  a second near-identical wrapper type for a difference that doesn't
  matter).
- One struct per game with persistent extras, defined in that game's
  existing `ui/renderer/<game>.rs` file (which already held its input
  handler): `TetrisPersist`, `SnakePersist`, `UncleWormPersist`,
  `MinesweeperPersist` (each just `{ options: Persisted<T> }`),
  `BlockDudePersist` (`{ level, sel, progress: Persisted<BlockDudeProgress>
  }` — `level`/`sel` are UI nav state, not persisted, so they stay plain
  fields), `CelestePersist`/`Celeste2Persist` (`{ saves: Persisted<T>,
  pending_load: Option<Checkpoint> }`), `ArduventurePersist` (`{
  pending_load: Option<ArduventureSaveSlots> }` — this game's full slots
  array round-trips through the live session instead of staying resident,
  unlike Celeste/Celeste 2).
- `UiRenderer`'s field list: 6 unevenly-shaped fields → 8 uniform ones
  (`tetris`, `snake`, `worm`, `ms`, `bd`, `celeste`, `celeste2`, `ardu`),
  one per game. `GameSaves` and the old `BlockDudeState` are deleted.
- `display.rs`/`storage.rs` untouched — flash keys, `PendingGameData`, and
  the 8 `set_*` load calls all keep their signatures; this was scoped to
  how `UiRenderer` stores data internally, not the persistence wire format.
- Migrated one game at a time (Tetris → Snake → UncleWorm → Minesweeper →
  Block Dude → Celeste/Celeste2/Arduventure together), verifying build +
  test after each step. Zero behavior change — pure rename-and-relocate.

Net: `renderer.rs` 2859 → 2864 lines (roughly flat — this was about
*where* things live and how uniformly they're shaped, not raw line count).
Verified against the host test suite (359 passing) and the
`thumbv8m.main-none-eabihf` firmware target after every step.

**Explicitly out of scope, revisit separately:** the `GameSession`
live-session enum itself, and macro-generating it (Open Question 1).

### Phase 10: GameRequest + Celeste/Celeste2 menu-logic migration ✅ COMPLETE

Prompted directly by the user: real *game logic*, not just persistence
bookkeeping, was still stuck outside the games crate — specifically
Celeste and Celeste 2's title/pause/save-slot menu cursor navigation
(~500 combined lines), written directly against `self.menu_system`/
`self.session` in `supren-core` because `GameRequest` (the trait's
mechanism for a game to signal framework intent) was scaffolded with only
`None`/`GameOver(ScoreEntry)` — every one of the 9 `handle_input` impls
returned `None` unconditionally, and every call site discarded it.

The user also asked for a thin per-game wrapper covering screen, sound,
and buttons. Investigation found buttons already thin (`GameControls`) and
screen already thin for Celeste/Celeste2 specifically — `games/src/
celeste/pico8.rs`'s `Pico8` trait already covers rendering + input +
audio-stub methods, just not yet applied to the menu code. The 6 "standard"
games render via embedded-graphics/matrix_gui widgets and will be
re-themed away from that "at some point" (separate, later work) — this
phase does not touch that, since inventing a screen abstraction for an
unspecified future redesign would be guessing at requirements.

**Done:**
- Extended `GameRequest` (`games/src/plugin.rs`) with `Resume`, `Restart`,
  `Quit`, `OpenSaveUi(SaveUiMode)`, `PlaySound(u16)`. `SaveUiMode` moved
  into the games crate alongside it. `PlaySound` is intentionally a no-op
  on the framework side — DFPlayer is being replaced, so this is purely
  the interface, letting game code be written against it now without
  building throwaway plumbing to a driver on its way out.
- Moved `render_title_menu`, `render_title_menu_c2`,
  `render_pause_overlay` (shared verbatim by both games),
  `render_save_slots`, `render_save_slots_c2` from `supren-core/ui/pages/
  celeste.rs` into new `games/src/celeste/menu.rs` /
  `games/src/celeste2/menu.rs` (`#[cfg(feature = "render")]`-gated,
  matching every other game's `menu.rs`) — verbatim moves, since they
  already drew *only* through the `Pico8` trait with zero `supren-core`
  dependency.
- Added `title_sel`/`pause_sel` fields and `title_input`/`pause_input`
  inherent methods (not part of `GamePlugin` — a different calling
  context than active gameplay) to `CelesteGame` and `Celeste2Game`,
  porting the cursor-nav logic verbatim. The item-index constants
  (`TITLE_ITEM_*`/`PAUSE_ITEM_*`) live in each game's `mod.rs`
  unconditionally (not render-gated), since input logic needs them
  independent of whether rendering is compiled. Added 6 new host tests
  (3 per game) exercising cursor wrap-around and each menu item's
  `GameRequest`.
- `renderer/celeste.rs`/`celeste2.rs`'s title/pause input handlers
  shrank to: build `GameControls`, call the game's new method, interpret
  the returned `GameRequest` (`Quit`→leave to games list, `Restart`→drop
  session + back to title, `Resume`→unpause, `OpenSaveUi`→open the
  picker). `back`-always-resumes stays a renderer-side shortcut checked
  before the game is even consulted, since it's a generic convention, not
  game-specific. The save-slot *picker's own navigation* stays in
  `supren-core` deliberately — it operates on `Persisted<CelesteSaveSlots>`
  (see Phase 9), which is framework-owned, same category as
  `GameScores`/`ProfileSelect`.
- `GameSession::Celeste`/`Celeste2` lost their `title_sel`/`pause_sel`
  fields (now owned by the game structs themselves).
- `supren-core/ui/pages/celeste.rs` now holds only what's genuinely
  hardware-specific: `render_borders`, `game_screen_target`,
  `RawPixelBytes`.

Net: `renderer/celeste.rs` + `renderer/celeste2.rs` + `ui/pages/celeste.rs`
837 → 562 combined lines in `supren-core`; the removed logic didn't
vanish, it relocated to the games crate (`celeste/menu.rs`,
`celeste2/menu.rs`, the two games' `title_input`/`pause_input`) where it's
now host-testable independent of rendering — 6 new tests there (289 → 295
in the games crate alone; 366 total across `cargo test -p supren-core -p
supren-games`'s test binaries), both compile targets clean throughout.

**Elevated risk, unlike everything else this session:** this is the first
change altering real player-facing control flow (title-menu and
pause-menu navigation, save/load triggering) rather than pure internal
data relocation. Recommend a manual playthrough of Celeste's title screen,
pause menu, and save/load flow (and the Celeste 2 equivalents) on actual
hardware before this ships — no display to verify against here.

**Explicitly out of scope, revisit separately:** the "standard" games'
screen/sound wrapper (deferred to their eventual re-theme away from
matrix_gui widgets), and any real DFPlayer wiring for `PlaySound` (the
driver itself is being replaced).

**Follow-up (same session):** while doing the above, found the same
dead-code pattern as the Minesweeper fix (Phase 8) in both Celeste games'
`GamePlugin::handle_input` — it computed the PICO-8 button bitmask but
discarded it (`let _ = btns;`) because `buttons: u8` lived on
`GameSession::Celeste`/`Celeste2` in the renderer, not on `CelesteGame`/
`Celeste2Game`, so `celeste_input`/`celeste2_input` still hand-rolled the
identical latching logic instead of calling the trait. Fixed the same way:
moved `buttons` onto the game structs (reset in both `new()` and
`reset()` — the latter was also missing a `title_sel`/`pause_sel` reset
from the Phase 10 work above, fixed as a drive-by), `handle_input` now
sets `self.buttons` for real, and `celeste_input`/`celeste2_input` +
`update()`'s tick arm were rewired to use it. `celeste_input`/
`celeste2_input` are now as thin as Tetris/Snake/2048/UncleWorm/
Arduventure's. All 9 games' `GamePlugin::handle_input` impls are live now
— no more dead trait plumbing anywhere in the games crate.

### Phase 11: Relocate ensure_session/tick/render dispatch per game ✅ COMPLETE

Prompted directly: "lots of code in renderer.rs that calls to games, lots
of code that is just duplicated for each game we add." Asked for a "full
registry" — session construction, tick, and render dispatch collapsed.

Explored macro-generating `ensure_session`/tick/render (mirroring
`define_settings!`, this codebase's existing proc-macro precedent).
Rejected: `define_settings!` works because settings are homogeneous
key-value fields; games aren't — `ensure_session`'s 9 bodies construct
genuinely different `Options` types and bookkeeping shapes, and render's 9
bodies span three incompatible paradigms (embedded-graphics widgets,
PICO-8 raw pixels, Arduboy mono framebuffer). A macro splicing
caller-supplied blocks into a generated function hits real `macro_rules!`
hygiene footguns (spliced fragments referencing locals like `ui`/
`dirty_rows` established by the generated signature) for a risk/reward
that isn't there at 9 call sites — and macro-expanded code is harder to
step through on a path (rendering) with no hardware in this loop to catch
a subtle bug.

**What actually delivers "one place to touch per game" without that
risk:** moved each game's substantial `ensure_session`/tick/render body
out of the central match arm into a method (or, where a live borrow of
`self` was already in scope — see below — a free function) in that game's
own `ui/renderer/<game>.rs`, exactly the pattern already used this session
for `XPersist`/`X_input`/`init_X_session`. Trivial arms (Tetris's and
Game2048's single render call, three no-op tick arms, BlockDude's 2-line
render, the already-condensed dirty-rows match from Phase 8) stayed
inline — extracting a one-liner would add indirection without removing
complexity.

**Done:**
- `ensure_session`: all 9 games now have a `build_<game>_session`
  method (Celeste/Celeste2 keep their existing `init_*_session`, which set
  `self.session` directly since they need `Instant::now()` + `Pico8Screen`
  init inline). The central function is now a 12-line dispatch table, one
  line per game.
- Tick dispatch: Celeste, Celeste 2, Arduventure got `tick_celeste`/
  `tick_celeste2`/`tick_arduventure` methods (the other 6 arms were
  already a bare `s.tick(now_ms)` or `{}`, left inline).
- `GamePlay` draw dispatch: Snake, Uncle Worm, and Minesweeper's
  incremental-redraw logic (~16-35 lines each) moved out. **Hit a real
  borrow-checker wall here** — `ui` (the widget-rendering handle) holds an
  immutable borrow of `self` via `back_page_ws`, so a `&mut self` method
  can't be called while `ui` is alive (the compiler can't see that the
  method only touches `self.session`/`self.scores`, disjoint from
  whichever `self.*_rs` field `back_page_ws` borrowed). Original inline
  code worked because same-function disjoint-field access is fine under
  NLL; a method call erases that. Fixed by making these three **free
  functions** (`snake::render_snake_gameplay`, etc.) taking
  `&mut Option<GameSession>` and a precomputed `best: u32` instead of
  `&mut self` — sidesteps the conflict entirely, verified by the compiler
  immediately (not a hypothetical — this broke the build on the first
  attempt at the naive `&mut self` version).
- The three raw-framebuffer passes (Celeste, Celeste 2, Arduventure —
  ~30 lines each) moved into `render_celeste_raw`/`render_celeste2_raw`/
  `render_arduventure_raw` methods. These run *after* `ui`'s borrow of
  `fbuf` ends, so ordinary `&mut self` methods work fine there — no
  free-function workaround needed.

Net: `renderer.rs` 2841 → 2611 lines; `ui/renderer/*.rs` 815 → 1073 lines
(the difference relocated, not deleted — same accounting as every prior
phase). Zero behavior change (pure code motion, each body moved verbatim);
366 tests passing, both compile targets clean at every step.

**Follow-up (same session):** the user immediately flagged `GameSession::
is_over`/`visual_key` as still visibly redundant — two 9-arm matches with
the exact same shape (`Self::X(...) => thing.trait_method(...)`), unlike
`ensure_session`/tick/render's arms which genuinely differ per game. This
one *was* fixable: `GamePlugin` couldn't back a `dyn GamePlugin` (its
`Options` associated type differs per game, and `new_session` returns
`Self`), which is why every generic query on it had to go through a
per-variant match instead of a trait object. Added `GameFrame` — a small
object-safe sub-trait with just `is_frozen`/`visual_key` (no associated
types, no `Self`-returning methods), blanket-implemented for every
`GamePlugin` for free. `GameSession` gained one `fn game(&self) -> &dyn
GameFrame` method holding the single 9-arm match; `is_over`/`visual_key`
are now one-line calls through it. `&dyn GameFrame` is a bare reference,
not `Box<dyn>` — no allocator needed, fine for `no_std`. Compiled clean on
the first attempt; 366 tests still pass, both targets clean.

This is the one instance this session where the "duplication" was purely
an artifact of the trait not being object-safe, not a genuine per-game
difference — worth remembering as the pattern to reach for if more
generic-but-currently-matched queries show up later: can a small
object-safe sub-trait absorb the match, or does the logic genuinely differ
per game (in which case a match, or per-game methods à la Phase 11, is
correct and matching it further would be the wrong move).

### Phase 12: Three more things that could actually move ✅ COMPLETE

The user pushed a third time on `ui/renderer/` — asked for an itemized
audit rather than another general defense. Went through all 1073 lines of
`ui/renderer/*.rs` and split them into genuinely irreducible (constructing
`GameSession` itself, `menu_system.goto_page` navigation, `fbuf`/
`DrawTarget` hardware bridging, `Persisted<T>`'s edit/cancel + flash-queue
machinery — all real crate-boundary reasons, not laziness) versus three
things that just hadn't had the Phase-10-style treatment applied yet:

1. **Arduventure's tick bypassed `GameRequest` entirely** — `tick_arduventure`
   called `game.take_exit_request()` then did `self.session = None;
   self.menu_system.goto_page(...)` directly, instead of the game emitting
   an intent. `GamePlugin::tick` only returned `bool`, unlike
   `handle_input`'s `(bool, GameRequest)`. Widened `tick`'s signature to
   match (updated all 9 impls — 8 are a mechanical `(x, GameRequest::None)`
   wrap), and `ArduventureGame::tick` now returns `GameRequest::Quit`
   when its own in-game menu's exit is requested. `tick_arduventure`
   collapsed to a 4-line request interpretation, calling `GamePlugin::tick`
   for real instead of the game's inherent `advance`/`take_exit_request`
   directly.
2. **Block Dude's won-state input was still hand-rolled in supren-core** —
   the "any button advances the level, or (none left) go to the menu"
   check. Added `GameRequest::OpenMenu` (generic: "return to this game's
   own `GameMenu` page", the standard-game counterpart to `Quit`'s "leave
   to the games list" for self-managed games) and moved the won-state
   branch into `BlockDude::handle_input`. `blockdude_input` shrank to
   interpreting `OpenMenu` and recording progress — both genuinely
   framework-side (page nav, flash queue).
3. **`Pico8State` lived as a sibling field on `GameSession::Celeste`/
   `Celeste2`, not inside `CelesteGame`/`Celeste2Game`**, despite being a
   plain-data games-crate type already. Moved it in. Real complication:
   `draw`/`init`/`advance` all take `p8: &mut dyn Pico8` as an *external*
   parameter (the caller needs continued access to the same screen
   afterward, e.g. to draw a pause overlay on top of `draw()`'s output
   without a fresh call) — so naively borrowing `&mut self.pico8` to build
   a screen and then calling another `&mut self` method on the same game
   hits the identical borrow conflict Phase 11 hit with `ui`. Fixed with a
   copy-out/copy-back: `Pico8State` is `Copy` and ~25 bytes, so `let mut
   pico8 = game.pico8; /* build screen from &mut pico8, use it */
   game.pico8 = pico8;` sidesteps the conflict for free. Added
   `CelesteGame::tick`/`Celeste2Game::tick` (self-contained — nothing else
   needs the screen after a tick, unlike draw) using this pattern
   internally; `render_celeste_raw`/`render_celeste2_raw`/
   `celeste_title_input`/`celeste2_title_input`/`init_celeste_session`/
   `init_celeste2_session` apply the same pattern at their own call sites.
   `GameSession::Celeste`/`Celeste2` lost the `pico8` field.

Net: not a line-count win (the copy-out/copy-back lines roughly offset
what moved) — the actual win is `GameSession`'s two PICO-8 variants
shrinking to 3 fields each (`game`, `save_ui`, `save_sel`, down from 4),
`tick_celeste`/`tick_celeste2` going from manual pico8-threading to a
single `game.tick(now_ms)` call, and Arduventure/BlockDude's tick/input
now going through the same `GameRequest`-mediated path as everything else
instead of being one-off exceptions. 366 tests passing, both targets clean
throughout.

### Phase 13: Push all remaining session bookkeeping into the game structs ✅ COMPLETE

Prompted by a direct challenge: "make all the logic live in the games
crate, even if we have to rewrite some things." Auditing every field
still left on `GameSession` after Phase 12 showed the same shape as that
phase's `Pico8State` finding: every field that wasn't the game struct
itself was plain data with zero hardware dependency —
`IncrementalRedraw<T>` (Snake/Uncle Worm's incremental-redraw
bookkeeping), Minesweeper's 6 tracking fields, Arduventure's
`needs_full`, Celeste/Celeste 2's `save_ui`/`save_sel`. Moved all of it
into the respective game struct in `games`, one game at a time
(mechanical, no self-borrow conflict this time — these are plain fields
read/written through a single `&mut` reference, not a screen borrowed
from a sibling field while calling another `&mut self` method):

- `IncrementalRedraw<T>` itself relocated from a private struct in
  `supren-core/renderer.rs` to `games/src/plugin.rs`, alongside
  `GameControls`/`GameRequest`/`SaveUiMode` — generic, no hardware
  dependency, shared by two games.
- Snake gained `pub redraw: IncrementalRedraw<(i8, i8)>`.
- Uncle Worm gained `redraw`, `prev_level`, `prev_apple`, `prev_complete`.
- Minesweeper gained `needs_full`, `post_game_moved`, `prev_cursor`,
  `prev_board_stamp`, `prev_timer_s`, `prev_flag_stamp`.
- Arduventure gained `needs_full`.
- Celeste and Celeste 2 each gained `save_ui: Option<SaveUiMode>`,
  `save_sel: usize` — `GameRequest::OpenSaveUi`'s handler in
  `celeste_title_input`/`celeste_pause_input` (and the Celeste 2
  equivalents) now writes `game.save_ui`/`game.save_sel` directly instead
  of re-matching `self.session.as_mut()` a second time.

Every `GameSession` variant collapsed to a plain `GameId(ConcreteType)`
tuple — Tetris/2048/BlockDude's shape from before, now uniform across all
9 games:

```rust
enum GameSession {
    Tetris(TetrisSession),
    Snake(Snake),
    Game2048(Game2048),
    UncleWorm(UncleWorm),
    BlockDude(BlockDude),
    Celeste(CelesteGame),
    Minesweeper(Minesweeper),
    Arduventure(ArduventureGame),
    Celeste2(Celeste2Game),
}
```

What stayed, deliberately — this is treated as a permanent, principled
boundary now, not the next target:

1. **Hardware framebuffer bridging** (`DrawTarget`, `RawFrameBuf`) —
   `games` must stay host-testable without a real display.
2. **App-wide page navigation** (`MenuState`, `menu_system`) — spans
   Settings/Calibration/ProfileSelect, not just games.
3. **Flash-backed persistent *values*** (the actual `CelesteSaveSlots`/
   `TetrisOptions` data) — must outlive any live session, since you can be
   on the options page with no game running at all.

Explicitly deferred, not part of this pass: the `Persisted<T>` wrapper
*type* (val/backup/pending) could itself move to `games` as a portable
utility even though the *fields* (`tetris_opts: Persisted<TetrisOptions>`)
stay on `UiRenderer` — smaller and more debatable than the rest of this
phase, worth a separate conversation.

Net: `GameSession`'s enum definition dropped from ~65 lines with six
struct-shaped variants down to 9 lines, all tuple variants;
`GameSession::game()`'s dispatcher is now 9 near-identical one-line arms
(a small `macro_rules!` to generate it would be low-risk now that every
arm has the same shape, unlike the heterogeneous per-game match arms
Phase 11 rejected macro-generating — flagged as optional polish, not
done here). 366 tests passing, `cargo xtask clippy` clean on every crate
(host and both embedded feature sets), both targets clean throughout.

### Phase 14 & 15: Drop matrix_gui from game rendering; pilot a self-contained `GamesHost` ✅ COMPLETE

Approved plan, not yet implemented (picking this up on another device).
Full plan also lives at `/home/quickflash/.claude/plans/sharded-spinning-meadow.md`
on the machine that planned it, but that path is local/ephemeral — this
section is the durable copy.

#### Context

Phases 1–13 pushed every piece of *game state* out of `supren-core` into
`games` — `GameSession` is now nine uniform `GameId(ConcreteType)`
tuples. The next round of discussion pushed further, on the two things
still splitting game logic across the crate boundary:

1. Standard games (Tetris/Snake/2048/UncleWorm/BlockDude/Minesweeper)
   still render through `matrix_gui::Ui`, unlike Celeste/Celeste2/
   Arduventure, which already own their drawing outright.
2. Every game's input/tick/render/persist glue is still hand-duplicated
   across nine `supren-core/src/ui/renderer/*.rs` files, each translating
   `UIControls`→`GameControls`, matching `GameSession`, and reaching into
   `self.menu_system`/`self.<game>.saves` directly.

The chosen mechanism for (2) is a wrapper struct living entirely in
`games` — one enum of concrete game states, called via a couple of plain
data-in/data-out methods — rather than a hardware trait injected into
games (which would force `dyn`-safety compromises: byte-level storage, no
generic methods, function-pointer dispatch tables). Two research passes
grounded exactly how big each half is:

- **matrix_gui is barely load-bearing today.** `Ui::draw()` does nothing
  but forward to the wrapped `DrawTarget`
  (`matrix-gui-0.3.0/src/ui.rs:890-897`, `436-439`); `free_form_region!`
  is a zero-cost `const fn` macro (`region.rs:213-257`), not runtime
  state. Every per-game render file (`games/src/{blockdude,game2048,
  minesweeper,snake,tetris,uncleworm}/{render,menu,options_page,theme}.rs`
  — 22 files) and the three shared per-game chrome pages in supren-core
  (`game_scores.rs`, `game_pause.rs`, `game_initials.rs`) use `Ui` purely
  as this passthrough, with their own hand-rolled `usize` selection
  fields already (`pause_sel`, `tmenu_sel`, `gopt_sel` on `UiRenderer`) —
  not matrix_gui's `FocusState`. Real `FocusState` usage is exactly three
  files: `nav_menu.rs`, `settings.rs`, `games.rs` (main menu, settings top
  level, the games picker) — genuinely app-wide chrome, out of scope
  here. So removing matrix_gui from game rendering is a **mechanical
  type/call-site swap**, not new drawing-primitive design —
  `embedded_graphics` + `multi_mono_font` (already used for all actual
  text/rect drawing) work against any `DrawTarget`.
  - Confirmed API shape for the swap: `Ui::draw(&mut self, item: &impl
    Drawable<Color = COL>) -> GuiResult<()>` just calls
    `self.painter.draw(item)` (`ui.rs:890-897`); `Ui::new(drawable: &mut
    DRAW, bounds, widget_states, style)` (`ui.rs:629-644`) wraps a plain
    `DRAW: DrawTarget`. So every `ui.draw(&item)` call site inverts to
    embedded-graphics' native `item.draw(target)?` against the
    already-existing `DRAW` the caller passes in today — no new type
    needed.
- **Persistence already flows as typed values**, not bytes:
  `PendingGameData` (an enum of concrete per-game option/save types) and
  `Persisted<T>` already exist in `supren-core/ui/renderer.rs`, drained by
  the display task into `try_queue_flash_write`/`store_item`
  (`storage.rs`). Since `GamesHost` is a concrete struct, not a `dyn`
  trait, there's no reason to flatten this to bytes — it can hand back the
  same typed values.
- **Celeste/Arduventure already prove "own logic, borrow a destination
  buffer only when drawing."** Neither owns a full private RGB565
  framebuffer (240×320×2 = 150 KB — infeasible to duplicate per game
  alongside the display's own double buffer); `Pico8Screen`/`ScreenTarget`
  and `Framebuffer::blit_to_rgb565` both take a caller-supplied
  destination at draw time. So `GamesHost` can be pure data in/out for
  **input and logic**, but `draw()` keeps taking a destination reference —
  this is not new, it's generalizing what already ships.

Two independent changes fall out of this, sequenced by risk: a broad,
mechanical, low-risk sweep (matrix_gui removal, all six standard games at
once, since it's the same swap everywhere) before a narrow, novel,
higher-risk pilot (the `GamesHost` wrapper pattern, proven on Snake only
before touching the other eight).

#### Phase 14 — Drop matrix_gui from per-game rendering

Mechanical, no behavior change, no new abstractions.

**Scope:** the 22 files under `games/src/{blockdude,game2048,minesweeper,
snake,tetris,uncleworm}/{render,menu,options_page,theme}.rs`, plus
supren-core's three shared per-game chrome pages (`game_scores.rs`,
`game_pause.rs`, `game_initials.rs`). Celeste/Celeste2/Arduventure's
render code already has zero matrix_gui dependency — untouched. App-wide
chrome (`nav_menu.rs`, `settings.rs`, `games.rs`, `main_menu.rs`,
`profile_select.rs`, `settings_group.rs`, `about.rs`, `calibration.rs`) is
**out of scope** — not games, `matrix-gui` stays a `supren-core`
dependency for these regardless of anything else in this plan.

**Change, per file:** swap the `ui: &mut Ui<'_, D, Rgb565>` parameter for
the caller's underlying `D: DrawTarget<Color = Rgb565>` directly (no new
type needed — confirmed above that `Ui` added nothing but the
passthrough), and invert each `ui.draw(&item)` call to
`item.draw(target)?` (embedded-graphics' native `Drawable::draw`
convention — behaviorally identical, since that's what `Ui::draw` was
already doing underneath). Replace `matrix_gui::free_form_region!` block
declarations with plain `const fn`/`Rectangle::new(...)` constants. At
each supren-core call site, stop constructing `Ui::new(d)` and pass the
real framebuffer target straight through.

**Payoff:** `matrix-gui` drops out of `games/Cargo.toml`'s `render`
feature entirely (it was the only thing pulling it in there).

**Verify:** `cargo check`/`cargo test -p supren-core -p supren-games`
(366 passing, unchanged — pure signature/call-site mechanics), `cargo
check -p supren --target thumbv8m.main-none-eabihf`, `cargo xtask
clippy`. Since this touches every standard game's render path, also do a
manual on-device pass (`cargo xtask build-release-deploy`) clicking
through each of the six games' board, HUD, menu, options, pause, and
scores screens to confirm pixel-identical output.

#### Phase 15 — `GamesHost` pilot (Snake only)

New pattern, deliberately scoped to one small game before deciding
anything about the other eight.

**New file:** `games/src/host.rs` (or similar). Shape:

```rust
enum ActiveGame {
    Snake(Snake),
    // other 8 variants intentionally NOT added yet — see "Deferred" below
}

pub struct GamesHost {
    active: Option<ActiveGame>,
}

pub struct UpdateOutput {
    pub redraw: bool,
    pub request: GameRequest,           // unchanged shape for now
    pub pending_save: Option<PendingGameData>, // relocated from supren-core, see below
    pub game_over: Option<ScoreEntry>,
}

impl GamesHost {
    pub fn select(&mut self, ctx: SessionContext, opts: &SnakeOptions);
    pub fn handle_input(&mut self, c: GameControls) -> UpdateOutput;
    pub fn tick(&mut self, now_ms: u64) -> UpdateOutput;
    #[cfg(feature = "render")]
    pub fn draw(&mut self, target: &mut impl DrawTarget<Color = Rgb565>, best: u32);
}
```

`PendingGameData` (currently private to `supren-core/ui/renderer.rs`) and
`Persisted<T>`'s *shape* (not its flash-writing behavior — that stays put)
move to `games`, since they're plain per-game-typed data with zero
hardware dependency — same category of move as Phases 1–13. `SaveKey`/
score-submission types already exist (`ScoreEntry`, `GameId`) — reused as
is.

**supren-core side:** `UiRenderer` gains one `snake_host: GamesHost`
field. `ensure_session`/`snake_input`/the inline Snake tick arm/
`render_snake_gameplay` in `renderer.rs` and `renderer/snake.rs` are
replaced by three calls on `snake_host` for the `GameId::Snake` case
specifically — `GameSession::Snake(_)` and its dispatch arms are deleted.
The other eight games' `GameSession` variants and per-game
`renderer/*.rs` files are **untouched** — they keep working exactly as
today, on the pre-Phase-15 path, alongside the new Snake path. Score
submission (`handle_game_endings`→`pending_initials_entry`/
`pending_score`→display task's `take_pending_score`) and options
persistence (`take_next_pending_game_data`→`PendingGameData::SnakeOptions`
→ `try_queue_flash_write`) keep their existing flash-write mechanism
(`storage.rs`) — only the *source* of these values moves, from
`self.session`/`self.snake.options` to `snake_host`'s `UpdateOutput`.

**Explicitly deferred, not part of this pilot:**
- The other eight games moving into `ActiveGame`/being retired from
  `GameSession` — decide after the pilot proves out, not before.
- Snake owning its own pause/options/scores UI internally (shrinking
  `GameRequest`/`MenuState`'s game-related pages) — Snake keeps using the
  existing shared `GameMenu`/`GameOptions`/`GamePause`/`GameScores`/
  `GameInitials` pages via `MenuState`, unchanged. This pilot proves the
  wrapper + persistence + draw contract only, not the "games own their
  menus" idea — that's real scope on its own, revisited once this
  contract is validated.
- Any change to `matrix_gui` for app-wide chrome.

**Verify:** `cargo check`/`test -p supren-core -p supren-games`, `cargo
check -p supren --target thumbv8m.main-none-eabihf`, `cargo xtask
clippy`. Because this changes the actual flash-persistence code path for
real (not just render mechanics), do a manual on-device round trip
specifically: play Snake to a qualifying score, submit initials, power
cycle, confirm the score persisted; change a Snake option, back out,
power cycle, confirm it persisted.

---

### Phase 16+: Self-Contained Games Architecture ✅ COMPLETE (all 9 games)

Phase 15 proved GamesHost can own a game's session, input, tick, and
render lifecycle.  The next step is a deeper shift: **each game owns its
entire user-facing flow** — menu, options, pause, scores, initials —
internally.  The renderer's role shrinks to "a game is active → delegate
everything to GamesHost" plus "game quit → back to games list."

#### Design Principles

1. **Games are self-contained state machines.**  Each game manages its own
   `GameState` enum (Menu / Options / Play / Pause / Scores / Initials)
   internally.  The renderer never navigates `MenuState::GameMenu`,
   `GameOptions`, `GamePause`, `GameScores`, or `GameInitials` for games
   managed by GamesHost.

2. **Lightweight shared UI library.**  Common widgets live in
   `games/src/ui/` — menu buttons, option rows, score tables, initials
   entry, pause overlay.  Games pull what they need; fully custom games
   (Celeste, Arduventure) ignore them.  This is *not* a framework that
   forces a layout — just a kit of reusable drawing primitives.

3. **Persistence through GamesHost.**  Games queue writes (options, scores,
   saves) via `GamesHost`, which batches them for the display task.  Games
   never touch flash directly.

4. **Incremental migration.**  Snake first, then one game at a time.
   Non-migrated games keep the legacy `GameSession`/`MenuState` path until
   they're moved.

#### GamesHost ↔ Renderer Contract

```rust
pub struct UpdateOutput {
    pub redraw: bool,
    pub request: HostRequest,
}

pub enum HostRequest {
    /// No action needed.
    None,
    /// Game wants to return to the games list.
    Quit,
}
```

Renderer flow:
- User picks a game from the games list → `games_host.start_game(id, now_ms)`
- While a game is active: `games_host.handle_input()`, `.tick()`, `.draw()`
- On `HostRequest::Quit` → navigate back to `MenuState::Games`
- `games_host.wants_single_buffer(id)` for display mode
- Display task drains `games_host.take_pending_game_data()` for flash writes

#### Per-Game Internal State Machine

Each game wraps its gameplay struct plus all chrome state:

```
Menu  ──→  Options (edit / cancel / save)  ──→  Menu
  │
  ├──→  Scores (view high-score table)  ──→  Menu
  │
  └──→  Play  ──→  Pause (resume / restart / quit)  ──→  Play or Menu
           │
           └──→  GameOver  ──→  Scores (with "your score")
                                  └──→  Initials (if placed)  ──→  Menu
```

Each game owns: `Persisted<Options>`, `HighScores`, gameplay state,
menu/pause/scores/initials selection state, and all rendering for each
sub-page.

#### Shared UI Widgets (`games/src/ui/`)

Move/extract from `supren-core/ui/pages/` into the games crate:

| Widget             | Source                    | Notes                           |
|--------------------|---------------------------|---------------------------------|
| `menu_button`      | `game_theme.rs`           | Already in `games/src/ui/`      |
| `option_row`       | `game_theme.rs`           | Already in `games/src/ui/`      |
| `pause_overlay`    | `game_pause.rs`           | Extract as reusable widget      |
| `score_table`      | `game_scores.rs`          | Extract as reusable widget      |
| `initials_entry`   | `game_initials.rs`        | Extract as reusable widget      |
| `fill`, `draw_*`   | `game_theme.rs`           | Already in `games/src/ui/`      |

#### Persistence

`GamesHost` holds per-game `Persisted<Options>` and `HighScores`.
Games queue writes through the host:

```rust
impl GamesHost {
    pub fn take_pending_game_data(&mut self) -> Option<PendingGameData>;
    pub fn set_snake_options(&mut self, opts: SnakeOptions);  // flash load
    pub fn set_snake_scores(&mut self, scores: HighScores);   // flash load
    // ... same pattern per game as they migrate
}
```

`PendingGameData` stays in `renderer.rs` as the unified enum the display
task consumes — `GamesHost` returns raw typed data that the renderer wraps
into the appropriate variant.

#### Migration Steps (Snake pilot)

**Step 1 — Shared UI widgets.**  Move `pause_overlay`, `score_table`, and
`initials_entry` rendering into `games/src/ui/` as standalone widget
functions that any game can call.  The supren-core pages become thin
re-export shims (same pattern as Phase 2's snake rendering move).

**Step 2 — Snake internal state machine.**  Create `games/src/snake/session.rs`
(or expand the existing plugin) with a `SnakeSession` struct that owns:
- `GameState` enum (Menu / Options / Play / Pause / Scores / Initials)
- `Snake` (gameplay)
- `HighScores`
- `Persisted<SnakeOptions>`
- Selection / cursor state for each sub-page
- Internal `handle_input()`, `tick()`, `draw()` dispatching on `GameState`

**Step 3 — Wire through GamesHost.**  `GamesHost::start_game(Snake)` creates
`SnakeSession`.  Input/tick/draw delegate to it.  `HostRequest::Quit`
replaces the old `GameRequest::Quit` / `MenuState::GameMenu` navigation.

**Step 4 — Remove renderer Snake paths.**  Delete:
- `MenuState::GameMenu / GameOptions / GamePause / GameScores / GameInitials`
  handling for Snake (the `if games_host.manages()` checks become the only
  path)
- `set_snake_options` on UiRenderer (flash load goes directly to GamesHost)
- `PendingGameData::SnakeOptions` still exists but is populated from
  `GamesHost::take_pending_snake_options()`

**Step 5 — On-device test.**  Verify full Snake flow: menu → options →
play → pause → game over → scores → initials → persistence across
power cycles.

#### After Snake

Migrate remaining games one at a time, reusing the shared widgets:
1. Standard games (Tetris, 2048, UncleWorm, Minesweeper, BlockDude) —
   they use the shared menu/options/pause/scores widgets
2. Self-managed games (Celeste, Celeste2, Arduventure) — these already
   own most of their flow; just move their state into `ActiveGame` variants

Once all 9 are migrated:
- Delete `GameSession` enum entirely
- Delete `MenuState::GameMenu`, `GameOptions`, `GamePause`, `GameScores`,
  `GameInitials`
- Delete the per-game `renderer/*.rs` submodules
- `MenuState` collapses to: `Games` + `GamePlay` (+ non-game pages)

#### Completing the migration: Celeste, Celeste 2, Arduventure

The standard games (Tetris, Snake, 2048, UncleWorm, Minesweeper,
BlockDude) landed on another device — `games/src/host.rs` and each
game's `session.rs`/`lifecycle.rs` were already in place, `GameSession`
had shrunk to 3 variants (`Celeste`, `Celeste2`, `Arduventure`), and
`renderer/{celeste,celeste2,arduventure}.rs` were the only per-game
`supren-core` files left. This pass ported those last three:

- **`games/src/{celeste,celeste2}/session.rs`**: unlike the standard
  games, these don't get shared menu/options/scores/initials widgets —
  the PICO-8 game already draws its own title screen and (via
  `SaveUiMode`) its own save/load picker. The wrapper is thin: it adds
  the one thing the game didn't manage itself (pause — a `paused: bool`
  flag, since Celeste's pause is an overlay drawn over the still-visible
  game, not a separate page) plus the `Persisted<SaveSlots>` flash round
  trip. Draw takes a `ScreenTarget` (already a plain, hardware-free
  `games`-crate type) instead of the `DrawTarget`-generic signature the
  standard games use — PICO-8 games write raw RGB565 bytes directly, not
  through `embedded_graphics` primitives, so they get their own
  `GamesHost::draw_celeste`/`draw_celeste2` methods rather than sharing
  the unified `draw<D: DrawTarget<...>>`.
- **`games/src/arduventure/session.rs`**: thinnest of the three —
  Arduventure already manages title/menus/save-load entirely internally
  (`GameState` enum, `take_pending_save`/`set_loaded_saves`), so the
  wrapper is just the live `ArduventureGame` plus a resident
  `ArduventureSaveSlots` cache kept in sync on each save. Its own
  in-game "confirm exit" is detected at *tick* time, not input time
  (`GamePlugin::tick`'s `take_exit_request` check) — the only one of the
  9 games where `GamesHost::tick` itself can return `HostRequest::Quit`,
  which required widening `tick`'s return type from `()` to
  `HostRequest` (the other 8 always return `None` from tick; Quit comes
  from `handle_input`).
- **Deliberate behavior change**: Celeste/Celeste2's pause used to
  trigger on Start/center-hold (a generic `handle_ui_controls` rule for
  `MenuState::GamePlay`, shared with the old pre-migration standard-game
  pause). `c.back` was unused by Celeste's own movement handling, so
  pause now triggers on `back`, matching the convention every other
  self-contained game already uses (Snake, Tetris, etc. all pause on
  `back`). Flagging this explicitly since it's a real, visible control
  change worth confirming on hardware, not just a refactor.
- **`GameSession` deleted entirely** — `supren-core/ui/renderer.rs`'s
  `session: Option<GameSession>` field, `ensure_session`, `game_input`
  and its Celeste/Celeste2/Arduventure-specific input methods, and the
  now-redundant renderer-local `Persisted<T>` (Celeste's saves route
  through `games::host::Persisted<T>` inside `GamesHost` now, same as
  every other game) are all gone.
  `renderer/{celeste,celeste2,arduventure}.rs` are deleted; the
  `renderer/` submodule directory is now empty.
- **What's deliberately *not* done here**: `MenuState::GameMenu`,
  `GameOptions`, `GamePause`, `GameScores`, `GameInitials` are still
  defined (nothing transitions to them anymore for *any* of the 9 games,
  but removing the variants means also auditing `ui/menu.rs`'s
  `handle_ui_controls` and every page that still pattern-matches on
  them) — left as flagged, genuinely dead code rather than bundling a
  broader `MenuState` cleanup into this pass. That collapse (`MenuState`
  → `Games` + `GamePlay` + non-game pages) is real, separately-scoped
  follow-up work, not done now.

366 tests passing, `cargo xtask clippy` clean on every crate (host and
both embedded feature sets), `cargo check -p supren --target
thumbv8m.main-none-eabihf` clean. Not yet verified on real hardware —
worth a full on-device pass (all 9 games, including Celeste/Celeste2's
now-`back`-triggered pause and a save/load round trip for all three
Group-B games) before calling this phase fully done.

### Phase 17: Move the Group-B raw-draw dispatch into `games`; enum-collapse `GamesHost`'s memory ✅ COMPLETE

Two follow-ups the user raised looking at the Phase 16 code: (1) the
Celeste/Celeste2/Arduventure raw-draw `match` still lived in
`supren-core`'s `render()`, one `GamesHost` method call per game instead
of one call total; (2) `GamesHost` held one full session struct per game,
all nine always resident — real RAM waste on a 520 KB-SRAM MCU, since
only one game is ever played at a time.

**Raw-draw consolidation.** `GamesHost` gained one `draw_group_b` method
covering all three PICO-8/mono-blit games, replacing the
`match self.active_game { Celeste => ..., Celeste2 => ..., Arduventure
=> ... }` that used to live in `renderer.rs`. The display-resolution
geometry (`page_celeste`/`page_ardu`'s `OX`/`OY`/`SCALE`/`CROP_X`
constants) stays in `supren-core` — those encode this specific board's
240×320 panel, not portable game facts — resolved once via each page's
`blit_params()` (mirroring the existing Arduventure convention, now
matched by a new `page_celeste::blit_params()`/`CelesteBlitParams`) and
handed into `draw_group_b` as plain numbers. `games` never sees the real
framebuffer type: `render()` extracts `&mut [u8]` + `stride_px` itself
via the (still `supren-core`-local) `RawPixelBytes` trait — moving that
trait into `games` was tried and reverted, since `RawFrameBuf` (the
concrete framebuffer type) is foreign to `supren-core` too (from
`lcd_async`), and Rust's orphan rule blocks implementing a foreign trait
for a foreign type regardless of which crate hosts the trait.

**Memory: `PersistedGames` + `ActiveGame` enum.** Every one of the 9
session structs already visually grouped its fields under a `//
── persistent state ──` / `// ── current page/gameplay/chrome ──`
comment boundary; this phase made that boundary real. Each game split
into:
- `*Persisted` (options/scores/save-slots) — nine small structs, always
  resident on `GamesHost` regardless of which game is active, since
  they're loaded once from flash at boot and polled by the display
  task's write-drain every frame.
- `*Live` (gameplay + chrome/menu-selection state) — moved into
  `ActiveGame`, an enum holding only the currently active game's live
  state, sized to its largest variant (`#[allow(clippy::
  large_enum_variant)]`, same reasoning as `GameSession` before it — no
  allocator to `Box` the gap shut) instead of the sum of all nine.
  Methods that used to touch both kinds of field in one struct now take
  an extra `p: &mut *Persisted` (or `&*Persisted` for read-only draw)
  parameter — e.g. `SnakeLive::handle_input(&mut self, c, p: &mut
  SnakePersisted)`. `GamesHost`'s dispatch methods match on
  `&mut self.active` and pass `&mut self.persisted.<field>` alongside —
  disjoint field borrows, no conflict.

**Behavior change, confirmed with the user first (`AskUserQuestion`)
before writing any code:** `enter_game` only reconstructs `ActiveGame`
when switching to a genuinely *different* game (`if self.active_game ==
Some(game) { return; }`) — re-entering the game you're already in is
still a no-op, identical to today. Switching to a different game now
discards whatever run was in progress (options/scores/saves are
unaffected, since they live in `PersistedGames`). This matches how
Celeste/Celeste2/Arduventure already behaved *before* Phase 16 (their old
`ensure_session` always rebuilt fresh on re-entry) — for the 6 standard
games it's a narrowing from Phase 16's behavior (which resumed any game
exactly where left, even mid-play, since all 9 stayed resident).

Arduventure needed one extra wrinkle: `ArduventureLive::new` takes
`p: &ArduventureSaveSlots` and pushes it into `game.set_loaded_saves`
once, at construction — under the old always-alive model, the boot-time
flash load could push straight into the (already-existing) live game;
under the enum model, there's no live game to push into until the
player actually enters Arduventure, so the persisted cache is consulted
lazily at that point instead.

366 tests passing, `cargo xtask pre-commit` clean (fmt + clippy on every
crate, both embedded feature sets, plus the GUI + license-header checks).
Pure state reshaping plus the one confirmed behavior change — no other
logic changed. Real hardware verification (from Phase 16) still open,
now also covering: switching between two different games mid-play
correctly resets the abandoned one, and Arduventure's save slots survive
a fresh boot.

### Phase 18: Collapse `MenuState`; delete the rest of the dead per-game pages ✅ COMPLETE

Two more follow-ups: (1) `MenuState::GameMenu`/`GameOptions`/`GamePause`/
`GameScores`/`GameInitials` — flagged as dead in Phase 16/17 but not yet
removed — plus every match arm referencing them; (2) a wider dead-page
sweep the deletions in (1) exposed.

**`MenuState` collapse.** Deleted the 5 variants (`MenuState` is now
`GamePlay` + `Games` + non-game pages), `page_id()`'s 5 mappings, and
every dead match arm in `ui/menu.rs`'s `handle_ui_controls` — including
`MenuState::GamePlay`'s own arm, which turned out to be equally dead
(`self.games_host.active_game_id().is_some()` in `Renderer::handle_input`
already returns early for `GamePlay` before `handle_ui_controls` is ever
called, so the arm's "held center / Start presses pause" logic hadn't
fired since Phase 16). It now falls through to the generic catch-all
like every other page. Three `renderer.rs` call sites collapsed
similarly: the `back_page_ws` `PageRenderState` match, the "keep the
session alive" match in `update()`, and a `MenuState::GamePause`-gated
border-redraw branch that was pure dead code (Celeste's pause is a
`self.paused` flag now, never a `MenuState` transition).

**Dead-page cascade.** Deleting the pages those 5 variants existed to
serve (`game_pause.rs`, `game_scores.rs`, `game_initials.rs`) exposed a
second, pre-existing dead layer that predates this cleanup: `game_decor.rs`
(per-game menu decoration dispatch, only caller was the pages just
removed) and all six per-game `*_theme.rs` files (`blockdude_theme.rs`,
`game2048_theme.rs`, `minesweeper_theme.rs`, `snake_theme.rs`,
`tetris_theme.rs`, `uncleworm_theme.rs` — `game_decor.rs`'s only callees).
`game_theme.rs` (the shared arcade block kit — beveled blocks, block-letter
words, menu buttons, palette cycling) shrank from ~240 lines to the one
function (`fill`) still used, by Celeste/Arduventure's raw-draw letterbox
borders; `display.rs`'s `rgb565()` helper, in turn only used by the
deleted `cell_shades`, went too.

That wasn't the only dead layer. `ui/pages/mod.rs` still declared
`blockdude.rs`, `blockdude_art.rs`, `blockdude_levels.rs`,
`blockdude_menu.rs`, `board.rs`, `game2048.rs`, `game2048_menu.rs`,
`minesweeper.rs`, `minesweeper_menu.rs`, `minesweeper_options.rs`,
`snake.rs`, `snake_menu.rs`, `snake_options.rs`, `tetris.rs`,
`tetris_menu.rs`, `tetris_options.rs`, `uncleworm.rs`, `uncleworm_menu.rs`,
`uncleworm_options.rs` — 19 files, every one an 8-line `pub use
supren_games::X::Y::*;` re-export shim left over from before Phase 16
(when standard games' rendering routed through supren-core's per-game
`renderer/*.rs` dispatch files, since deleted). None of these showed up
as `dead_code` warnings, because their re-exported items are `pub`
(crate-public-API visible, so the compiler can't prove non-use) rather
than `pub(crate)` like `game_decor`/`game_theme` were — confirmed dead
anyway by grepping for cross-file usage: nothing outside each file's own
immediate cluster (e.g. `blockdude_menu.rs` importing `blockdude.rs`)
referenced any of them, and `renderer.rs`'s own `use crate::ui::pages::
{...}` list never named them. Deleted all 19.

**`PendingGameData` moved into `games`.** The last meaningfully
per-game-repetitive thing left in `renderer.rs`: an 8-branch `if let
Some(v) = self.games_host.take_pending_X() { return Some(PendingGameData
::X(v)) }` chain, wrapping typed values `GamesHost` already exposed.
Since `PendingGameData`'s variants are entirely `games`-crate types
already (`TetrisOptions`, `SnakeOptions`, ..., `BlockDudeProgress`,
`CelesteSaveSlots`, ...), moved the enum and the drain loop into
`games/src/host.rs` as `GamesHost::take_next_pending_game_data()`;
`renderer.rs`'s copy is now `pub use supren_games::host::PendingGameData;`
plus a one-line delegating method. `display.rs`'s `use supren_core::ui::
renderer::PendingGameData;` needed no change — the re-export keeps the
same import path working.

**What's left in `renderer.rs` that still names individual games** (not
touched, and not further reducible without a larger redesign):
- The 8 typed `set_X_options`/`set_X_saves` setter methods — Rust's
  static typing means a setter for `TetrisOptions` and one for
  `CelesteSaveSlots` can't share one generic method without type erasure
  or a trait-object redesign; these mirror `PendingGameData`'s shape
  exactly, just for the load direction instead of the write direction.
- Three `GameId::Celeste | Celeste2 | Arduventure` vs `_` matches (dirty-
  row sizing, which-draw-path, and border-redraw gating) — genuinely
  necessary: those three games draw raw bytes instead of through
  `embedded_graphics`, a real hardware-rendering-path difference from
  the other six, already collapsed as far as Phase 17's `draw_group_b`
  goes without moving this display's resolution-specific geometry
  constants into `games` (rejected then for a real reason — orphan-rule
  and hardware-boundary, not laziness).

366 tests passing, `cargo xtask pre-commit` clean (fmt + clippy on every
crate — host and both embedded feature sets — plus the GUI build and
license-header checks). Pure deletion + one type relocation; no behavior
change.

### Phase 19: Remove the last per-game knowledge from `renderer.rs` ✅ COMPLETE

Phase 18 concluded the 8 typed setters and the 3 `GameId::` raw-draw
matches were "necessary" and couldn't move further. Wrong — flagged
directly: *"there are still calls to celeste and other games in
renderer.rs, this should not be the case. supren-core should not know
about any specific game."* Both were reducible; the earlier reasoning
had the direction of the fix backwards (assumed the display's own
resolution had to be computed in `supren-core` to stay out of `games`,
when it could just be a parameter into `games`, same as any other value
`games` doesn't need to hardcode to use).

**Raw-draw geometry + borders moved into `games`.** `ui/pages/celeste.rs`
and `ui/pages/arduventure.rs` held the PICO-8/Arduboy-native-canvas →
240×320-display fitting math (`fit_geometry`: crop enough native columns
off each side so the upscale lands exactly on `display_w`, center the
height, letterbox top/bottom) and the border-fill (`render_borders`, via
`embedded_graphics`/`matrix_gui`). Neither actually needed to live in
`supren-core` — the fitting math only needs the *display's* resolution as
a plain `i32` parameter, which `supren-core` already has and can just
pass in; it doesn't need to be a `games`-crate constant. Moved:
- `fit_geometry(display_w, display_h) -> FitGeometry` into
  `games/src/celeste/renderer.rs` (native 128×128, shared by Celeste and
  Celeste 2) and `games/src/arduventure/session.rs` (native 128×96) —
  same formula, verified to reproduce the old hardcoded constants exactly
  (`crop_x = (128*2-240)/(2*2) = 4`, matching the deleted `CROP_X`).
  Arduventure's version also bakes in its own quirk: `blit_to_rgb565` has
  no separate crop parameter, so cropping is achieved by shifting the
  blit origin off-screen (`blit_origin_x`) rather than passing a crop
  value — `FitGeometry` exposes both the visible viewport origin (for
  border placement) and the shifted blit origin (for the draw call).
- Border-drawing reimplemented as raw RGB565 byte fills
  (`draw_letterbox_borders` in `games/src/host.rs`) instead of
  `embedded_graphics`/`matrix_gui` `Rectangle`s — it only ever wrote flat
  black rects into the framebuffer, so this is a straight port with one
  simplification: no more `Ui` borrow, so it runs in the same raw-byte
  pass as the game's own pixel draw instead of a separate `Ui`-scoped
  block.

**`GamesHost::draw_group_b` → `draw()` (now returns `bool`) + `draw_raw`.**
`draw()` (the six `DrawTarget`-based games) now reports whether it
handled the frame; `renderer.rs` tries it first and falls through to
`draw_raw` when it returns `false`, instead of pre-deciding via a
`GameId` match which path to take. `draw_raw(dst, stride_px, display_w,
display_h, needs_full_repaint, back_idx) -> Option<(i32, i32)>` resolves
which raw-draw game (if any) is active entirely internally (`match
&mut self.active`, a `games`-crate-local enum), draws its borders once on
`needs_full_repaint`, blits it, and returns the changed row band — one
call replaces the old four-part dance in `renderer.rs` (a pre-render
`GameId` match sizing `dirty_rows`, a `game_rendered` match choosing the
draw path, a border-redraw match, and the final `draw_group_b` call with
9 geometry params threaded through by the caller).

**8 typed setters → `load_game_data(PendingGameData)`.** Added
`GamesHost::load_game_data`, matching `PendingGameData`'s 8 variants to
the existing per-game setters (the setters themselves stay — this is one
new dispatcher, not a retyping). `UiRenderer::load_game_data` is now the
one method `display.rs` calls at boot for every game's persisted
options/saves/progress, wrapping each value in its `PendingGameData`
variant instead of calling `set_tetris_options`/`set_celeste_saves`/etc.
by name.

**`active_game: GameId` field deleted.** It duplicated
`games_host.active_game_id()`; the `MenuState::Games` picker handler now
just calls `self.games_host.enter_game(game)` directly.

**`RawPixelBytes` relocated, not deleted.** Still has to live in
`supren-core` (orphan rule — `RawFrameBuf` is foreign, from `lcd_async`,
so only a locally-defined trait can be implemented for it here) — moved
from the now-deleted `ui/pages/celeste.rs` into `ui/display.rs`, next to
`DISPLAY_WIDTH`/`DISPLAY_HEIGHT`, since it's about the real framebuffer
type, not any game.

**Deleted:** `ui/pages/celeste.rs`, `ui/pages/arduventure.rs`,
`ui/pages/game_theme.rs` (its one surviving function, `fill`, had no
callers left once borders became raw-byte fills). `ui/pages/mod.rs` now
declares no per-game modules at all.

Net result: `grep -rn "GameId::Celeste\|GameId::Arduventure\|page_celeste\|page_ardu"` across
`supren-core/src/` returns nothing. The only remaining `GameId::`
variant-matching anywhere in `supren-core` is `ui/pages/games.rs` — the
games-list picker menu, which inherently has to enumerate every game to
build a selectable list; that's a different concern from dispatch/
rendering logic and was never part of this complaint.

366 tests passing, `cargo xtask pre-commit` clean (fmt + clippy on every
crate — host and both embedded feature sets — plus the GUI build and
license-header checks). Pure relocation of geometry/dispatch logic +
API collapse; no behavior change (verified the fitting formula reproduces
the old hardcoded constants exactly).
