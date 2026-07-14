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

## Open Questions

1. **GameSession as enum vs trait object**: The `GameSession` enum forces renderer.rs
   to know every variant. A `Box<dyn GamePlugin>` would be ideal but we're `no_std`
   (no allocator). Options: (a) keep the enum but auto-generate it via a macro from
   the game registry, (b) use a fixed-size `MaybeUninit` buffer + type-erased vtable
   (essentially manual trait objects), (c) keep the enum but make each arm a one-liner
   that delegates to the plugin trait.

2. **Rendering API abstraction**: Standard games need `Ui<D, Rgb565>` + widget types.
   PICO-8 games need raw framebuffer access. Arduventure needs its own mono framebuffer.
   The trait's render method signature needs to accommodate all three. Likely: a
   `RenderTarget` enum or separate optional trait methods.

3. **Options page rendering**: Currently each game has a bespoke options page with
   custom layout. With the trait, options could be described declaratively
   (`&[OptionDescriptor]` with name, type, range) and rendered by a generic template.
   Games needing custom layout can override.
