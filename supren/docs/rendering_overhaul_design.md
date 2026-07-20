# Cached Strip Renderer — Design Document

## Status

**Phases 0-4 implemented and verified** (all six `DrawTarget` games —
Tetris, Snake, Game2048, UncleWorm, Minesweeper, Block Dude — now
render through the command pipeline) — see [Section 20, Migration
Plan](#20-migration-plan) for the full phase list.

**Phase 5, a glyph ink-coverage cache (Section 22.1), done across the
whole alt UI — confirmed CPU-neutral on real hardware, not yet the
actual performance payoff.** User's explicit choice — Section 20's
"Phase 5" is the strip-buffer/DMA mechanism (a RAM/DMA-overlap change),
which doesn't touch the accepted Phase-3 CPU-cost regression; glyph/row
caching does, so it was tried first. `supren-render/src/glyph_cache.rs`
(new module, `multi-mono-font` now a real dependency of that crate) —
caches ink-pixel *coverage offsets* keyed by `(font_id, char)`, not
rendered pixels, because every alt-UI page draws text over a
full-screen photo background that a baked-pixel cache can't handle (see
that module's doc comment for the full reasoning, discovered while
actually building this, not anticipated when Section 22.1 was written).
Wired into every alt-UI page (`alt_settings_group`, `render_list` and
its three callers, the About page, `alt_main_menu`, `alt_profile_select`)
and verified byte-identical throughout, including under realistic
cache-eviction churn.

**Real finding after flashing hardware: CPU load was unchanged.** The
cache removes the font's RLE-decode cost (confirmed real by reading
`multi_mono_font`'s source) — but that was never the same cost as the
regression's actual named cause (Phase 3's own finding: the
`CommandSink`-build-then-`render_strip`-walk double-pass, which costs
roughly the same regardless of how cheaply a command's content was
computed). That double-pass is only supposed to be amortized once
literal Phase 5 (Sections 5-6, real per-window DMA overlap) exists;
without it, "build a list, then consume it once" has nothing to
amortize against. So the honest characterization of this detour: a
small RAM cost (+13KB, one 32-slot cache), CPU roughly a wash, in
exchange for architectural consistency across the alt UI — not yet a
performance win.

**Literal Phase 5 (real strip buffers, Sections 5-6): built for all
alt-UI pages, on-device confirmation still outstanding.**
`render_strip` (Section 12) was already fully window-shaped since
Phase 0 — the real gap was `render_via_commands` always hardcoding the
whole screen as one window. Fixed additively:
`render_via_commands_windowed` (new sibling fn, `render_via_commands`
now a thin wrapper over it, zero behavior change for every existing
caller) accepts a real `(window_y0, window_height)`; a new
`StripBuffer<WIDTH,HEIGHT,BYTES>` type provides the small window-sized
backing storage; the display task ping-pongs two of them
(`STRIP_BUF_A`/`STRIP_BUF_B`) the identical way it already ping-pongs
`FRAMEBUF_A`/`FRAMEBUF_B`, just re-scoped to 20 real 16px windows with
the same `embassy_futures::join` overlap. **Deviated from this
section's own literal text on purpose, with the user's explicit
sign-off**: rather than persisting one full-frame `DrawCommand` list per
frame (Section 7's literal recommendation), pages keep their existing
small per-item `CommandSink` calls exactly as before and skip an item
when its already-computed Y-position doesn't overlap the current
window — avoids ever holding a large persisted list, matching the
small-transient-`CommandSink` discipline every other phase already
established (see Section 3's two crashes). Verified via the
load-bearing property "stitching N window-renders reproduces one
full-height render exactly," both generically (synthetic shapes) and on
the real About page (real background, title, glyph cache) — both pass.

**Strip expansion (Phase 5 continued)**: all seven alt-UI pages now
have strip-mode entry points — Menu, Settings, Games, About,
MainMenu (CPU Usage), ProfileSelect, and SettingsGroup. The display
task's `wants_strip_render()` now matches all alt-UI pages (gated on
`alt_main_menu`), and `render_strip_window()` dispatches to each
page's `render_strip` based on `current_page`. New windowed helpers
added to `alt_common`: `draw_translucent_bar_windowed`,
`draw_selection_bar_windowed`, `render_list_strip`,
`draw_monospace_via_commands_windowed`. Animated list pages (Menu,
Settings, Games, ProfileSelect, SettingsGroup) use `should_render()`
for dirty detection — animation, stale buffer, and continuous-render
cases (CPU usage, settings editing/cursor blink) are all handled.
The old `about_strip_shown` flag (only meaningful for the static About
page) was replaced by the existing `should_render()` mechanism. RAM
+15KB (two `StripBuffer<240,16>` statics, unchanged), FLASH +1KB.
All clippy + 85 supren-core tests + 30 protocol tests pass. **Not yet
confirmed on real hardware** — this phase touches genuine DMA/timing
behavior no host test can exercise. Games and non-alt-UI pages still
use the framebuffer path — Phase 6 (Balmung) is next. See
`project_rendering_overhaul` memory for the full round (a real gating
bug was caught and fixed before shipping: the strip path must be gated
on `alt_main_menu`, same as the existing dispatch, or a user on the
old widget UI would see the alt-UI's content instead of their own).

**Correction, found mid-Phase-4 (superseding the finding below that
`RoundedRectangle`/`Circle` cost one command per pixel)**: reading
`embedded-graphics-0.8.2/src/primitives/common/scanline.rs:140-154`
directly showed `Scanline::draw()` calls `target.fill_solid(&Rectangle
::new(...), color)` **once per row**, not once per pixel — so
`CommandSink`'s existing `fill_solid` override already catches these,
making `RoundedRectangle`/`Circle` just as cheap as Tetris's plain
rectangles. The originally-planned `Blit`+`PatchCache` mechanism for
Snake/Game2048/BlockDude was abandoned in favor of the same simple
per-item `render_via_commands` batching Tetris used. `Image::draw`
(Block Dude's sprite blits) remains genuinely per-pixel (raw image data
isn't scanline-fillable), but at 16×16=256px this was confirmed cheap
without any caching. Full per-game details, real measured command
counts, and every bug found while measuring are in this project's
`project_rendering_overhaul` memory file (not duplicated here).

**Scope decision for Phase 3 (explicit, from the project owner)**: only
the alt-UI pages were migrated — the old widget UI (`nav_menu.rs`,
`settings.rs`, `settings_group.rs`, etc.) was deliberately left
untouched, since it's expected to be retired later. This resolves
Section 19/20's earlier "open decision" about whether both UI systems
need to migrate before Phase 9 can drop `FRAMEBUF_A`/`FRAMEBUF_B` — they
don't both need to; the plan is to retire the old one, not migrate it.

- **Phase 0**: the `supren-render` crate (`supren/crates/render-engine/`)
  — `DrawCommand`, `render_strip`, `PatchCache`, `CommandSink`. Dead
  code, zero integration, at the time it landed.
- **Phase 1**: `supren-core`'s `ui::command_pipeline::render_via_commands`
  — the opt-in integration point targeting the *existing* shared
  framebuffer. Nothing called it until Phase 2.
- **Phase 2**: the About page (`alt_common::render_static`) is the one
  page migrated — its title text now routes through
  `render_via_commands`; the background blit stays a direct raw-byte
  copy, unchanged. Verified byte-identical output against the old
  direct-draw path (`alt_common.rs`'s
  `render_static_matches_direct_draw_pixel_for_pixel` test).
  **On-device confirmation is still outstanding** — per this section's
  own established discipline (end of Section 20), a clean build has
  already been proven insufficient twice; this phase isn't "done" done
  until it's been seen correct on real hardware.

**A real finding from actually doing Phase 2, not just planning it**:
measuring the About page's title against Phase 0's original
`DrawCommand::Blit` shape (pixel data owned inline as `[u16; 64]`)
found "ABOUT" alone produces ~250 individual `DrawCommand::Pixel`s
(`Text::draw` never hits `fill_solid`), and because a Rust enum sizes
to its largest variant, every one of those cost ~138 bytes regardless —
about 34KB for one five-letter title, landing squarely in the exact
size range that crashed real hardware twice before (Section 3). Fixed
at the source: `Blit` now borrows `&[u16]` instead of owning it,
shrinking `DrawCommand` to 32 bytes (the same 247 commands now cost
under 8KB) — and this also better matches how `PatchCache::get` already
returns a borrowed reference, so a real cache hit was always going to
be referenced, not copied. This is exactly the kind of thing Phase 2
was supposed to surface before Balmung (Phase 6) ever depends on this
crate's sizing assumptions.

**Two more real findings from Phase 3** (migrating `render_list` —
shared by `alt_nav_menu`/`alt_settings`/`alt_games` — plus
`alt_main_menu`, `alt_profile_select`, `alt_settings_group`):

1. **Batching a whole page's text into one `CommandSink` call
   reintroduces the same danger class Phase 2 had just fixed, just from
   having more total content rather than one big command.** The 12-item
   GAMES list, drawn as a single `render_via_commands` batch (title +
   every label), measured ~1666 commands — ~52KB at 32 bytes each.
   Fixed by calling `render_via_commands` once *per label* (and once for
   the title) instead of once per page, bounding the transient stack
   cost to the single largest item rather than the page's total. Even
   per-item, one case (`alt_profile_select`'s selected line, up to 20
   characters at `FONT_LARGE`) still measured ~988 commands (~31KB) as
   a whole string — fixed by splitting *that* further, one character at
   a time (`alt_common::draw_monospace_via_commands`), which bounds the
   cost to the single densest glyph instead (a couple hundred bytes).
   `alt_settings_group`'s dynamically-built title (group name + optional
   category suffix, unlike every other page's short fixed title) needed
   the same per-glyph treatment for the same reason.
2. **`embedded_graphics::text::Text`'s real `Alignment::Center`/`Right`
   formula is `(width - 1)`, not `width`.** Discovered because the
   per-glyph splitter has to resolve Center/Right into a single
   left-aligned starting column itself (once split, only left-aligned
   single-character draws are meaningful) — using plain `width` shifted
   every centered/right-aligned split string 1px off from the
   pre-migration direct-draw output, caught by the byte-identical
   regression tests, not by inspection. Confirmed against
   `embedded-graphics-0.8.2/src/text/text.rs:122-136`.

Both are captured as permanent code comments (not just this doc) at
`alt_common::render_list`/`draw_monospace_via_commands` — read those
before adding a new migrated page's text drawing rather than
re-deriving either lesson from scratch.

**Migration principle: additive, not replace-in-place.** Every phase
below adds a new, opt-in code path alongside the existing one — it
never modifies or removes an existing game's rendering path as a side
effect of building the new system. A game only starts using the new
pipeline when it's explicitly switched over, one game at a time, and
every other game keeps running through the exact code it uses today,
untouched, for the entire migration. The one genuinely subtractive
step — removing `FRAMEBUF_A`/`FRAMEBUF_B` to actually reclaim RAM —
is deliberately the *last* phase, done only once nothing still depends
on them. This costs the immediate ~280KB RAM win Section 3 describes
(it isn't available until the final phase), but given this exact class
of change has already crashed the firmware twice this session, the
ability to build, test, and bail out of each step independently — with
every already-working game staying completely unaffected until it's
deliberately migrated — matters more than reaching the RAM payoff
quickly.

**Scope: this has to include the settings/menu UI, not just games, or
it never pays off.** The settings/menu pages draw into the exact same
`FRAMEBUF_A`/`FRAMEBUF_B` every other game does (Section 2.7) — as
long as *any* UI page is still drawing into them, the final cleanup
phase can never actually remove them, regardless of how many games
have migrated. See Section 2.7 for the UI-specific architecture and
Section 20 for where UI phases sit in the plan. A genuinely useful
discovery while researching this: the settings UI already draws
through `embedded_graphics::DrawTarget` — the exact same trait the six
"cheap" games use (Section 2.5) — which means one shared adapter
(Section 21) can plausibly bring UI *and* those six games onto the new
pipeline for close to the cost of building it once, not twice, and
this reshapes the recommended phase *order*, not just the phase
*scope* — see Section 20.

This document exists because two attempts this session to shrink
`Balmung`'s per-tile render cost via a 32KB precomputed RGB565 cache
both **crashed the firmware on boot** — once as a struct field, once
as a bona-fide `static`. That second failure is the reason this
document exists: it ruled out "where the memory lives" as the
variable and left "how much memory exists to spend" as the suspect.
Section 3 explains why that's almost certainly correct, and why the
fix is architectural, not another cache attempt at the same scale.

---

## 1. Goal

Build a rendering pipeline for this project's RP2350 target that:

* Does not require two full 240×320 framebuffers (currently ~300KB —
  see Section 3).
* Keeps the SPI/DMA bus continuously busy instead of alternating
  "render everything, then transmit everything."
* Lets all ~11 games (and the settings/menu UI) share one rendering
  system instead of each owning its own draw path into a shared raw
  buffer.
* Makes per-frame CPU cost bounded and measurable, rather than
  "however long today's visible content happens to take."
* Frees enough RAM that a real sprite/tile cache — the thing that
  actually would have fixed Balmung's `map_blit` cost — becomes
  affordable without threatening firmware stability.
* **Coexists with the current pipeline throughout the migration.**
  Every existing game keeps working, unmodified, on the code path it
  uses today until the moment it's individually, deliberately switched
  over — see the Status section above and Section 20.

The target behavior is closer to a small tile/sprite GPU than a
framebuffer you draw into and then ship over a wire.

---

## 2. Current Architecture (as of this session)

This section is the actual, verified state of the pipeline today —
not the target design. Every fact below was checked directly against
the code, not assumed.

### 2.1 Hardware

* MCU: RP2350 (dual-core Cortex-M33), 512KB SRAM (`memory.x`:
  `RAM: ORIGIN = 0x20000000, LENGTH = 512K`).
* Panel: ST7789, 240×320 native, RGB565, driven at `Rotation::Deg180`
  (mounting orientation only) via the `lcd_async` crate.
* Bus: SPI, **100MHz**, TX-only (write-only display, no MISO read-back),
  DMA-backed (`embassy_rp::spi::Spi::new_txonly` handed a DMA channel
  directly — not polled/blocking).
* Transfer stack: `embassy_rp::spi::Spi` (DMA) →
  `embedded_hal_bus::spi::ExclusiveDevice` (chip-select) →
  `lcd_async::interface::SpiInterface` (D/C line + command framing) →
  `lcd_async`'s `Display<ST7789>` driver, which exposes
  `show_raw_data(x, y, w, h, bytes)` — sets a CASET/RASET address
  window for exactly that sub-rectangle, then DMA-streams only those
  bytes. Partial-rectangle transmission **already exists** at the
  driver level; the display task just doesn't use it as aggressively
  as it could (see 2.4).

### 2.2 The two full framebuffers

`src/tasks/display.rs`:

```rust
const FRAMEBUF_SIZE: usize = DISPLAY_WIDTH as usize * DISPLAY_HEIGHT as usize * 2; // 153,600
static mut FRAMEBUF_A: [u8; FRAMEBUF_SIZE] = [0u8; FRAMEBUF_SIZE];
static mut FRAMEBUF_B: [u8; FRAMEBUF_SIZE] = [0u8; FRAMEBUF_SIZE];
```

240 × 320 × 2 bytes = **153,600 bytes each, 307,200 bytes for both** —
confirmed via `llvm-nm` on the built binary. **These two buffers alone
are ~79% of this firmware's entire static RAM footprint.** Total
static RAM usage measured this session (`cargo xtask build-debug`,
repeated many times): **~376KB / 512KB, 73.55%**, leaving roughly
**136KB** of headroom for stacks, task futures, and everything else —
before a single game-specific cache is added. This is the number that
matters: not "512KB total," but "136KB free, shared with every task's
stack."

This is the direct explanation for both cache crashes this session:
adding 32KB anywhere in static memory — whether as a struct field or a
genuine `static` — eats into that same ~136KB shared margin. See
Section 3.

### 2.3 Render/transmit overlap (already exists, at full-frame scale)

The display task ping-pongs the two buffers via `embassy_futures::join`
(`src/tasks/display.rs`, the `should_render(...) || input_received ||
cache_changed` branch):

```rust
let (tx_result, new_dirty_rows) = embassy_futures::join::join(
    async { /* DMA-transmit pending_dirty_rows band of the FRONT buffer */ },
    async { /* render into the BACK buffer, return its own dirty band */ },
).await;
```

Every frame: the *previous* frame's dirty row band (front buffer) is
streamed over SPI/DMA **concurrently** with the CPU rendering the
*next* frame into the other buffer. Buffers swap at the end of each
pass. This is already the right idea (never let the bus sit idle
while the CPU works, never let the CPU wait on the bus) — just
applied at full-frame granularity with two 150KB buffers, not at
strip granularity with two tiny ones.

### 2.4 Partial transmission already exists

`renderer.render(...)` returns `Option<(i32, i32)>` — a dirty row
range — every frame. That range, not the whole 153,600 bytes, is
what's actually sent via `show_raw_data`. This session's own work on
Balmung (`content_dirty_rows`, the per-buffer `DirtyState` tracking in
`BalmungLive`) directly extends this same mechanism. The lesson
learned there, hard-won across several rounds, is directly relevant to
this redesign: **the returned dirty range is not a hint, it is what
physically reaches the panel.** A narrow-but-wrong range doesn't just
waste an optimization opportunity, it leaves stale pixels on the
physical screen, permanently, until something forces a wider range
again. Any strip/dirty system in the new design has to treat this as
a correctness-critical value from day one, not something to get
strict about later.

A second, separate optimization already in production is the ST7789
**hardware vertical scroll register** (`VSCRDEF`/`VSCSAD`,
`SCROLL_TFA`/`SCROLL_BFA`/`SCROLL_VSA`/`SCROLL_DIR` in
`src/tasks/display.rs`) — used only for the settings-list menu, not
games. Scrolling the list by a row rotates a hardware register instead
of re-rendering/re-transmitting the whole visible list. This is a
completely different mechanism from anything proposed below (it's a
panel-side ring buffer, not a CPU-side one) but it's worth remembering
this panel already has *some* native scroll-assist hardware, in case
a future revision of this design wants to lean on it for camera-scroll
games too.

### 2.5 The games layer

`GamesHost` (`crates/games/src/host.rs`) dispatches to whichever of 11
games (`GameId::{Tetris, Snake, Game2048, UncleWorm, BlockDude,
Celeste, Minesweeper, Arduventure, Celeste2, Ardynia, Balmung}`) is
active, through **two different draw paths**:

* `GamesHost::draw<D: DrawTarget<Color=Rgb565>>(...)` — for games
  drawing via `embedded_graphics`'s generic `DrawTarget`: Tetris,
  Snake, Game2048, UncleWorm, Minesweeper, BlockDude.
* `GamesHost::draw_raw(dst: &mut [u8], ...)` — for games writing
  straight into raw RGB565 bytes: Celeste, Celeste2, Arduventure,
  Ardynia, Balmung. Returns the `Option<(i32,i32)>` dirty band from
  2.4.

Both paths ultimately write into **the same shared framebuffer bytes**
handed down from `display.rs` — there is no per-game canvas. The
raw-draw games use a `ScreenTarget`-shaped struct (defined per-game,
structurally identical: `buf: &mut [u8]` — a reborrow of the shared
buffer — plus `stride_px`/`origin_x`/`origin_y`/`scale`) as a
letterbox/scale bridge into that shared buffer.

Two sub-styles exist among the raw-draw games, and this distinction
matters a lot for Section 8 and the migration plan:

* **Platform-trait style** — Celeste/Celeste2 (`celeste::pico8::Pico8`
  trait) and Balmung (`balmung::tic80::Tic80` trait) emulate a fantasy
  console's real drawing API (`spr`, `map`, `rect`, `print`, ...). The
  *game logic itself* (the ported Lua) only ever calls these trait
  methods — it has no idea it's writing RGB565 bytes into a shared
  buffer. This is the natural seam a command-based renderer would
  slot into: redirect the trait's method bodies to enqueue commands
  instead of writing pixels, and the game logic above it doesn't
  change at all.
* **Bespoke direct-draw style** — Arduventure and Ardynia have their
  own renderers with no platform-emulation trait; they call
  `blit_to_rgb565`/`draw` directly against raw bytes. No equivalent
  seam exists here; adapting these would mean touching their renderer
  internals directly, not swapping out a trait implementation.

### 2.6 Compile-time sprite data (Balmung, as an example of the existing asset pipeline)

Balmung's tile/sprite banks are `include_bytes!`-embedded 4-bits/pixel
TIC-80-native data (8192 bytes each, two banks), unpacked to 1
byte/pixel (palette index) **at Rust compile time** via a `const fn`
(`crates/games/src/balmung/data.rs`) — 16KB × 2 = 32KB, living in
flash (`.rodata`), not RAM. This is the existing pattern for "pay a
one-time cost to make the hot path cheaper" in this codebase, and it's
flash, not RAM — which is why it never ran into the RAM ceiling this
session's *RGB565* cache attempts did. Any tile/sprite cache in the
new design should default to flash-resident precomputation wherever
the data doesn't depend on runtime state (palette does depend on
runtime state — day/night, curse effects — which is exactly why the
RGB565 form couldn't just live in flash like this).

### 2.7 The settings/menu UI

Two parallel, **both actively maintained** UI systems exist side by
side — this is not an old-being-replaced-by-new situation, it's a
user-facing toggle (`GlobalSettings::alt_main_menu: bool`, an ordinary
editable setting, default `false`):

* **Old widget UI** (`crates/supren-core/src/ui/pages/{main_menu,
  nav_menu, settings, settings_group, profile_select, games, about,
  calibration, startup}.rs`) — built on the `matrix_gui` crate's
  `Ui`/`Widget`/`RegionId`/`FocusState` machinery.
  `Ui::new_fullscreen(fbuf, ...)` wraps the destination and dispatches
  widget draws down to it.
* **"Alt" UI** (`ui/pages/alt_{main_menu, nav_menu, settings,
  settings_group, profile_select, games, about}.rs`, plus shared
  helpers in `alt_common.rs`) — direct-draw, no widget framework at
  all; page functions take a generic `D: DrawTarget<Color = Rgb565> +
  RawPixelBytes` and draw straight into it.

**Both ultimately draw through `embedded_graphics::DrawTarget<Color =
Rgb565>`** — the *exact same trait* the six `DrawTarget`-based games
use (Section 2.5), just with `matrix_gui::Ui` as an extra dispatch
layer in front of it for the old system. Text in both goes through
`multi_mono_font::MultiMonoTextStyle`, which internally wraps the
target in a `MultiMonoFontDrawTarget` that forwards `fill_solid`/
`fill_contiguous` calls to the same underlying `DrawTarget` — meaning
glyph rasterization is not a separate system needing its own bespoke
adapter, it already arrives at the `DrawTarget` boundary as ordinary
fill calls, same as any rectangle/border. `UiRenderer::render`
dispatches to whichever system is active per-page (`renderer.rs`),
calling straight into `pages::*`/`alt_*::render(...)` with either a
raw `D`-shaped destination (alt) or a `Ui`-wrapped one (old) — both,
in the end, writing into the same shared `FRAMEBUF_A`/`FRAMEBUF_B`
bytes every game does.

**The ST7789 hardware VSCRDEF/VSCSAD scroll trick (Section 2.4) is
used by exactly one page**: the *old* `settings_group.rs`, and only
while `alt_main_menu` is off (`wants_hw_scroll()`,
`matches!(current_page, MenuState::SettingsGroup(_)) &&
!alt_main_menu`). It's a real, already-proven, effectively-zero-CPU
scroll mechanism (a register write moves the visible window; only a
newly-revealed row needs any redraw at all). The *alt* settings-group
page uses a completely different, software-only mechanism instead —
every visible item's Y position is computed from an eased scroll/
bounce animation every frame (`alt_common::AltMenuAnim`), with
off-screen items simply skipped; there's no hardware assist and no
ring buffer at all in the alt path.

**Both systems already do some form of partial-redraw/dirty-tracking**
— this isn't starting from "redraw everything every frame" the way
Section 11 warns games often effectively do:

* The old system tracks fairly fine-grained redraw bands (`settings_
  group.rs`'s `redraw_band`/`row_in_band`, `profile_select.rs`'s
  equivalent) and, for a plain selection move with no scroll, does an
  in-place **raw-byte row recolor** (`RowSwap`/`recolor_row` in
  `renderer.rs`) that swaps two rows' foreground/background colors
  directly in framebuffer bytes, skipping font rasterization
  entirely.
* The alt system computes a coarser `occupied_band` from wherever the
  animation currently is and only redraws/re-blits that band (plus a
  `force_full` fallback the first time a given ping-ponged buffer
  shows the page) — correct, but it re-rasterizes every visible row's
  glyphs on every animation frame while something is moving, since
  nothing caches a row's *rendered pixels* independent of its
  *position*.

That last point is the real remaining opportunity for UI specifically
— see Section 22.2.

---

## 3. Why This Needs an Architecture Change, Not Another Cache Attempt

Two attempts this session to add a 32KB precomputed RGB565 tile cache
to Balmung both crashed on real hardware:

1. **As a `Tic80State` struct field.** Diagnosed as: `Tic80State` is
   embedded *by value* through `BalmungLive` → `ActiveGame::Balmung` →
   `GamesHost` → `UiRenderer`, constructed via ordinary nested function
   calls that run on the real embedded stack regardless of final
   storage location; an unoptimized debug build doesn't reliably elide
   the intermediate 32KB copies through that chain.
2. **As a genuine module-level `static`**, specifically to rule out
   theory #1 — a `static` never moves, so it structurally cannot
   reproduce that exact failure mode. **It crashed anyway.**

The second failure is the important data point. The most likely
correct explanation: this target's linker layout allocates the stack
as "whatever's left after `.data`/`.bss`" (a common `cortex-m-rt`
pattern — stack grows down from the top of RAM, statics occupy the
bottom, no separate hard-reserved stack region). Under that layout,
**adding 32KB of *any* kind of static memory shrinks whatever stack
margin exists**, whether that memory is a struct field or a bona fide
`static` — because both draw from the same shared, apparently already
tight, ~136KB pool identified in Section 2.2.

**Conclusion driving this whole document**: this firmware does not
currently have ~32KB of spare RAM to spend on a single large cache,
independent of implementation shape. The two full framebuffers
(307,200 bytes) are the dominant, addressable cause of that scarcity.
**Shrinking those two buffers is the highest-leverage single change
available** — not because strip rendering is trendy, but because it
directly attacks the actual resource that blocked two independent,
carefully-reasoned optimization attempts this session.

That said, per the Status section's migration principle, this doesn't
mean the *first* thing built is smaller framebuffers — it means
smaller framebuffers are the eventual payoff the whole migration is
working toward, arrived at only after every game that needs to has
already moved off the old path (Section 20). Early phases instead
build the cache/command machinery in a way that doesn't require
touching `FRAMEBUF_A`/`FRAMEBUF_B` at all yet, so that machinery can
be sized up gradually and verified on hardware step by step, rather
than committed at 32KB in one shot the way both crashes were.

---

## 4. Design Philosophy

Today:

```
Game
 |
 v
Draw entire framebuffer
 |
 v
SPI/DMA transfer
```

Already partially true here (Section 2.3-2.4): rendering the *next*
buffer already overlaps transmitting the *previous* one, and the
transmitted range is already narrowed to a dirty band. What's missing
is doing this at a granularity small enough that the two 150KB
buffers can shrink to a few KB total, and doing it through an
abstraction all 11 games can eventually share instead of each game's
own `ScreenTarget` bridge.

Target:

```
Game/UI
 |
 v
Render Commands (Section 8)
 |
 v
Cached Renderer (Sections 9-11)
 |
 v
Strip Buffers (Section 5)
 |
 v
SPI DMA (already exists, Section 2.1/2.3)
 |
 v
Display
```

---

## 5. Strip-Based Rendering

Native panel geometry here is **240 wide × 320 tall** (not the
generic 320×240 landscape assumed in early sketches of this idea —
this display is portrait-native at the driver level; `Rotation::Deg180`
is a mounting-orientation flip only, it doesn't change the pixel
geometry `show_raw_data` operates on).

Strip height 16px, full 240px width:

```
240 x 16 x 2 bytes/px (RGB565) = 7,680 bytes per strip
```

Two strips (double-buffered, Section 6): **15,360 bytes total**,
versus today's **307,200 bytes** for `FRAMEBUF_A`/`FRAMEBUF_B` — a
**~95% reduction**, freeing on the order of **280KB** once the old
framebuffers can actually be removed. Per the migration principle
(Status section, Section 20), that removal is deliberately the last
step, not the first — strip buffers get introduced (Phase 5) and used
by whichever pages/games have migrated *while the old framebuffers
still exist* for everyone else, so the ~280KB isn't reclaimed until
Phase 9. It's still the number that ultimately justifies the redesign:
enough headroom that even a generous 64KB cache would leave far more free
space than exists today.

20 strips cover the full 320px height (`320 / 16`).

**Framing note (added after an external design review of this
document — see Section 23 for what was and wasn't accepted): a
"strip" is one instance of a more general concept, a DMA window —
`{ y_start, y_end }` — not the design itself.** 16px is today's chosen
window height, not a load-bearing constant; nothing about `DrawCommand`,
`render_strip`'s Y-intersection filtering, or the double-buffer swap in
Section 6 depends on that specific number. If profiling on real
hardware later shows 8px, 24px, or 32px windows behave better (less
CPU overhead per window vs. less DMA-transfer latency per window is
the actual tradeoff), that's a tuning change to one constant, not a
redesign. Keep calling the concrete type `StripBuffer`/`STRIP_HEIGHT`
in code (no need to rename working code for a framing change alone),
just don't design *future* pieces (Section 7's command list, any
per-window cache) around the assumption that the window is always
16 rows.

Related reframing worth keeping in mind through the rest of this
migration: the eventual `StripBuffer` pair is **DMA staging memory,
not a framebuffer** — it never holds a complete frame, only whatever
one window's worth of pixels is in flight to the panel right now. The
goal isn't "replace two framebuffers with smaller ones," it's
"stop needing a framebuffer-shaped concept at all" — Phase 9's
`FRAMEBUF_A`/`FRAMEBUF_B` removal is the point where that becomes
literally true, not just a size reduction.

---

## 6. Double-Buffered Strip System

```rust
struct StripBuffer {
    pixels: [u16; DISPLAY_WIDTH as usize * STRIP_HEIGHT],
    state: BufferState,
}

enum BufferState {
    Free,
    Rendering,
    DmaActive,
}
```

Operation, per strip:

```
CPU:  render strip N       (into buffer A)
DMA:  send strip N-1        (from buffer B, via show_raw_data)
swap
```

This is the same `embassy_futures::join`-style overlap already
proven out in `display.rs` today (Section 2.3), just re-scoped from
"one full frame" to "one 16-row strip" — the concurrency primitive
doesn't need to be invented, only re-targeted.

---

## 7. Render Command System

The game does not write pixels. It emits commands:

```rust
enum DrawCommand {
    Sprite { id: SpriteId, x: i16, y: i16, flags: u8 },
    Tile { id: TileId, x: i16, y: i16 },
    Rectangle { color: Rgb565, rect: Rect },
    Text { font: FontId, position: Point, string: &'static str },
}
```

The game does not know about RGB565 packing, SPI, DMA, or the panel's
rotation/letterboxing — exactly the same boundary `Pico8`/`Tic80`
already draw today (Section 2.5), just terminating in a command queue
instead of an immediate pixel write.

**This is the part of the plan with a real, non-cosmetic engineering
challenge, and it needs to be said plainly**: Balmung and Celeste
don't render top-to-bottom in scanline order. `draw_game` clears/blits
background across the *entire* visible region first, then draws
depth-sorted mobs/player/projectiles/effects at whatever Y positions
they currently occupy (scattered across the full height), then HUD
elements fixed at the top. A pure strip pipeline — "compute strip N
once, DMA it, move on" — assumes the opposite: that everything
belonging to a given strip is knowable and cheap to gather before
moving to strip N+1. Making that true for Balmung/Celeste means either:

* Re-deriving each command list per strip (checking which of up to 64
  mobs/32 effects/24 projectiles intersect *this* 16px band) — more
  bookkeeping per frame, though likely still less than a full
  redundant background re-render per strip if commands are cheap to
  filter.
* Building one full-frame command list once per frame (not per strip)
  and having the strip renderer consume the *same* list once per
  strip, filtering by Y-intersection at consume time — this keeps
  game logic exactly as it is today (one `draw_game` call per frame)
  and only changes what happens to the commands afterward.

The second option is very likely the right starting shape: it changes
"how commands become pixels" without changing "how games decide what
to draw," which keeps the blast radius of Phases 0-2 (Section 20) much
smaller.

### 7.1 Command Bucketing (a real cost, but not one that exists yet)

Consuming "the same full-frame list once per strip, filtering by
Y-intersection" (the option chosen above) means every window does a
linear scan of every command, checking `y_range()` intersection —
`render_strip`'s current implementation, exactly as measured in
`crates/render-engine/src/strip.rs`. For W windows and C commands
that's O(W×C) intersection tests per frame. At today's scale (a single
window spanning the whole screen — `render_via_commands` hasn't
introduced real multi-window strips yet, Phase 5 is what does) W=1,
so this cost doesn't exist yet; it only becomes real once Phase 5
actually renders strip-by-strip. Once it does, and once a scene
produces enough commands for this to matter (Balmung's up to ~64
mobs/32 effects/24 projectiles, not the alt UI's tens of commands per
page), the fix is a once-per-frame bucketing pass: for each command,
compute which window index range it can possibly intersect (from its
`y_range()` and the fixed window height) and append its index into
that window's own small list, so each window's actual render step
walks only the commands that could touch it instead of the full list.
This is a Phase 5 implementation detail to build *when the real
per-window loop exists*, not something to retrofit onto the current
single-window `render_via_commands` — there's nothing to bucket yet
when there's only one window.

---

## 8. Sprite Cache

Purpose: avoid repeating palette resolution, flips, and scaling for
sprites drawn every frame — this is precisely the cost this session
measured as `map_blit_us` (~6.6ms/frame, ~69% of Balmung's total
render time): a palette-index lookup and a separate RGB565 repack, per
pixel, with no caching at all today.

```rust
struct SpriteCacheKey {
    sprite: SpriteId,
    flip_x: bool,
    flip_y: bool,
    palette_generation: u32, // bumped whenever poke()/day-night changes any palette byte
}
```

Position is deliberately not part of the key — a cached sprite/tile's
pixels are the same wherever it's drawn. `palette_generation` (rather
than trying to diff individual palette bytes) is the cheap way to
invalidate the whole cache atomically the instant *any* palette byte
changes (day/night, curse effects, `PaletteAdjust`) — matching the
`poke()`-triggers-a-dirty-flag pattern already prototyped (and
reverted) this session, just scaled to whatever cache budget Section
5's savings actually free up, not 32KB in one shot.

**Decision (post external review, Section 23): merge with Section 9
into one `ImageCache`.** Sprites and tiles are the same thing from the
cache's point of view — a compile-time-known pixel source resolved
through a palette/flip/rotation transform, keyed by *content identity*,
not position. Rather than building `SpriteCache`/`TileCache` as two
parallel types with the same shape, build one generic cache keyed by:

```rust
struct ImageCacheKey {
    image_id: ImageId,       // sprite id or tile id — same id space, or a small enum distinguishing them if the id spaces overlap
    palette_generation: u32,
    flip_x: bool,
    flip_y: bool,
    rotation: Rotation90,     // if Balmung/a future game ever needs it; unit-variant today if not
}
```

Both `SpriteCache`/`TileCache`'s described behavior below stays
correct under this merge — it only removes the duplication of
maintaining two structurally identical cache types. Build this when
Balmung (Phase 6) actually needs the first real image cache; don't
build two types now and merge them later.

---

## 9. Tile Cache

Same idea, keyed by tile id instead of sprite id, populated from the
same `TILES_UNPACKED`/`SPRITES_UNPACKED` compile-time-unpacked source
data (Section 2.6) already in flash. Given the RAM lesson from Section
3, this should be sized conservatively and *proven on real hardware*
before scaling up — start with a fraction of the tile set (the most
frequently visible ids, or a small LRU/direct-mapped cache) rather
than caching all 256 tiles up front the way both crashed attempts did.

Per Section 8's merge decision, this and Section 8 become one
`ImageCache` type in practice — kept as separate sections here only
because the *purpose* (pixel/palette resolution) is worth describing
once each way (sprite framing, tile framing), even though the
*implementation* is unified.

### 9.1 Visible Tile-ID Cache (a different cache, a different problem)

**This addresses a cost Section 8-9's pixel cache does *not* touch,
and which this document previously underweighted (flagged by the same
external review, Section 23).** Section 8's `map_blit_us` measurement
is the cost of resolving a tile id's *pixels* (palette lookup + RGB565
repack) — but before that can even happen, something has to answer
"which tile id is at world position (x, y)?" for every visible cell,
every frame. Today that means re-deriving the visible tile-id list
from the world map array from scratch each frame — a second, separate
cost from pixel resolution, and one an `ImageCache` (keyed by
already-known tile id) can't do anything about, because it only starts
working *after* the id is known.

The fix is a small, separate cache: not of pixels, but of **which tile
ids are currently visible**, indexed by screen-relative grid position
(not world position):

```rust
struct VisibleTileIds {
    ids: [[TileId; VISIBLE_COLS]; VISIBLE_ROWS], // e.g. 40x30 = 1200 bytes at 1 byte/id
    origin: (i16, i16), // world tile coordinate this cache's [0][0] currently represents
}
```

**Sub-tile scrolling** (Section 10) doesn't touch this at all — the
same ids are still visible, just at a shifted pixel offset, so nothing
in `VisibleTileIds` changes.

**Tile-boundary crossing** (Section 10) shifts `origin` by one tile and
only needs to fill in the single newly-revealed row or column (a world
map lookup for `VISIBLE_COLS` or `VISIBLE_ROWS` cells, not the full
grid) — the rest of `ids` is already correct, just needs its own
position reinterpreted relative to the new `origin`.

Rendering then becomes a fixed pipeline that never touches the world
map array directly: `VisibleTileIds` (screen-relative ids) →
`ImageCache` (id → resolved pixels) → command list → strip/window
render. This is the piece that actually removes the "re-derive the
visible list from the map every frame" cost Section 8's `map_blit_us`
measurement doesn't explain by itself — worth building *before* the
pixel-level `ImageCache`, not after, since it's what feeds it and is
the larger of the two costs on a per-frame basis for an open-world
game with a scrolling camera.

---

## 10. Visible Scene / Camera Scrolling

Distinguish two kinds of camera movement, since they cost differently:

**Sub-tile (pixel) scrolling** — camera moves within a tile boundary.
No data moves; only the world-space lookup changes
(`world_x = screen_x + camera_x`), same as today.

**Tile-boundary crossing** — when the camera crosses a full tile,
only the newly-revealed column/row of tiles needs fresh commands;
everything else is unchanged content, just at a shifted screen
position. This is conceptually the same "what actually needs to be
recomputed" question this session already spent several rounds on for
Balmung's `content_dirty_rows`/`bg_rows` narrowing — carry that
experience forward rather than re-deriving it:

* Any "is this actually dirty" narrowing must account for **every**
  independent source of change, not just camera position. This
  session found the hard way (a full revert was required once) that
  missing *any one* of camera movement, animated tiles, or day/night
  palette drift as a "background changed" signal produces a
  regression, not just a missed optimization — stale pixels
  physically stuck on the panel.
* A **separate**, unrelated bug this session (`depth_sort` physically
  reordering the mob array in place, silently invalidating a stored
  array index) is worth calling out explicitly here even though it's
  not a rendering-pipeline bug per se: any new design that hands out
  "stable" identifiers into a list that later gets reordered for
  draw-order purposes needs those identifiers to survive the
  reorder — sort a list of *indices*, never the backing array itself,
  if anything outside the sort holds onto a position.

---

## 11. Dirty Tracking

Useful for: menus, static UI, dashboards — content that's mostly
unchanged frame to frame (the existing hardware-scroll trick in
Section 2.4 is one specialized instance of this already in
production).

Much less useful for: full-screen camera movement in an open-world
game like Balmung, where animated water/lava tiles and continuous
player/mob motion mean the visible scene is essentially never
byte-identical frame-to-frame even when the camera itself is
stationary — this was confirmed directly this session (round 5's
investigation into Balmung specifically) before any dirty-tracking
work started, and remains true for whatever renderer eventually
replaces this one.

```rust
struct ObjectState {
    old_rect: Rect,
    new_rect: Rect,
}
```

Invalidate the union of `old_rect` and `new_rect` — covers both "this
object moved away from here" and "this object is now here."

---

## 12. Rendering a Strip

```rust
fn render_strip(commands: &[DrawCommand], y: i32) {
    clear_strip_buffer();
    draw_tiles_intersecting(commands, y);
    draw_sprites_intersecting(commands, y);
    draw_ui_intersecting(commands, y);
}
```

Per Section 7, `commands` is the *same* full-frame list for every
strip in a given frame — only the Y-intersection filter changes per
strip, not the list itself.

---

## 13. Performance Model

Target invariant:

```
CPU time to render a strip  <  DMA time to transmit the previous strip
```

At the confirmed **100MHz** SPI clock (Section 2.1), and treating the
bus as roughly 12.5MB/s of usable payload throughput (100MHz / 8 bits,
ignoring command/address overhead — a conservative estimate, real
throughput needs an actual on-device measurement once this is built,
not assumed):

```
Full frame:      153,600 bytes  →  ~12.3 ms to transmit
One 16px strip:    7,680 bytes  →  ~0.6 ms to transmit
```

For comparison, this session's own measured Balmung numbers (real
hardware, current full-framebuffer architecture): `tile_clear=1311us
map_blit=6595us entities=1358us hud=290us`, ~9.55ms total CPU render
time for one **entire** frame. Under a strip model, that same total
CPU work would instead need to fit within *however many strip
transmit windows* it's spread across (20 strips × ~0.6ms ≈ 12ms of
available overlap window for the whole frame) — meaning the
per-strip CPU budget is roughly 12ms / 20 ≈ **0.6ms per strip** if
work is evenly distributed, which it will not be (background-heavy
strips cost more than mostly-empty ones). This is exactly why Sections
8-9's caching matters here: without it, filtering/redrawing tile data
per-strip risks costing *more* total CPU than today's single whole-
frame pass, even though the RAM footprint drops.

**This section's numbers are estimates from known constants (SPI
clock, frame byte counts) and this session's own measured render
timings — not a measurement of the proposed pipeline itself, which
doesn't exist yet.** Real SPI throughput (protocol overhead, DMA setup
cost per transfer) and real per-strip CPU cost both need on-device
measurement once Phase 5 (Section 20) exists (strip buffers, first
adopted by simpler already-migrated content), and again once Phase 6
(Balmung on strips) exists, before later phases are sized.

---

## 14. Memory Layout (Illustrative)

Current (measured, this session):

```
SRAM (512KB total)
+------------------------+
| FRAMEBUF_A             |  153,600 B
| FRAMEBUF_B             |  153,600 B
| (everything else:      |
|  task stacks, async    |
|  task futures, other   |
|  static state)         |   ~69,000 B  (376KB used - 307KB framebuffers)
+------------------------+
| Free                   |  ~136,000 B
+------------------------+
```

Mid-migration (Phases 5-8, Section 20) — old and new systems resident
at once, by design; this is expected to be the *tightest* RAM point of
the whole migration, not the steady state:

```
SRAM (512KB total)
+------------------------+
| FRAMEBUF_A             |  153,600 B   (still used by every non-migrated page/game)
| FRAMEBUF_B             |  153,600 B
| Strip buffer A          |    7,680 B   (used by whatever's migrated so far)
| Strip buffer B          |    7,680 B
| Sprite/tile cache       |  TBD, small, grown incrementally through Phase 6
| (everything else, as    |
|  today)                 |   ~69,000 B
+------------------------+
| Free                    |  shrinks slightly vs. today, by however big
|                         |  the strip buffers + cache are at this point
+------------------------+
```

Illustrative target *after Phase 9* (Section 20), once everything that
migrated no longer needs `FRAMEBUF_A`/`FRAMEBUF_B` and they're removed
or shrunk to whatever's still needed by anything that stayed on the
old path:

```
SRAM (512KB total)
+------------------------+
| Strip buffer A         |    7,680 B
| Strip buffer B         |    7,680 B
| Sprite/tile cache      |   TBD, sized incrementally, verified per step
| (any remaining old      |
|  framebuffer, only if   |
|  something never        |
|  migrated)               |   0 to 307,200 B, depending on Phase 3/8's outcome
| (everything else, as   |
|  today)                |   ~69,000 B
+------------------------+
| Free                   |  ~420,000 B +  (before any cache; less if a
|                         |  full-size legacy framebuffer had to stay)
+------------------------+
```

---

## 15. API Shape

The game side should look like an evolution of what Celeste/Balmung
already call, not a new alien API:

```rust
renderer.sprite(PLAYER, 100, 50);
renderer.tile(GRASS, 10, 5);
renderer.text("Altitude: 120m");
```

structurally close to today's `Pico8`/`Tic80` trait method calls
(`spr`, `map`, `print`) — the goal for those two games specifically is
that their trait *implementations* change (pixels → commands), not
their game-logic call sites.

The display-driver side keeps using exactly what already exists:

```rust
disp.show_raw_data(0, y, DISPLAY_WIDTH as u16, STRIP_HEIGHT as u16, strip_buffer);
```

---

## 16. Handling Cache Misses

Never block rendering waiting on a cache fill.

* **Immediate render** — cheap/rare misses: resolve now, populate the
  cache, continue.
* **Placeholder** — expensive misses: draw something acceptable this
  frame (a flat color, a lower-fidelity version), let the real
  version populate for next frame.

---

## 17. Future Extensions

* RP2350 PIO for sprite-copy/palette-lookup acceleration — unexplored
  in this codebase so far, worth a feasibility spike once the strip
  pipeline itself is stable, not before.
* **Wasted pins from PIO SPI migration** — the display moved from
  hardware PL022 SPI to a PIO SPI driver (`pio_spi.rs`), which only
  needs two PIO-capable pins (CLK + MOSI) on whichever SPI instance
  is selected.  However, `init_and_spawn` currently reserves **both**
  SPI bus-pin pairs before the pool sweep (`spi0_clk`/`spi0_mosi` =
  GPIO 22/23, `spi1_clk`/`spi1_mosi` = GPIO 10/11) to keep the typed
  `PioPin` tokens alive.  The unselected pair is dropped, wasting 2
  GPIO pins that could otherwise enter the `PinPool` for auxiliary
  use.  Fix: conditionally `take()` only the selected pair based on
  `hw.display.spi`, letting the other pair flow into
  `reclaim_into_pool!` as normal `AnyPin` GPIOs.
* Explicit render layers (background / objects / particles / UI) —
  Balmung already has an implicit version of this via
  `depth_sorted_indices` + a separate HUD pass; formalizing it as
  named layers would mostly be making an existing structure explicit.

---

## 18. Summary

```
       GAME (Tic80/Pico8)      UI (both systems)     6 cheap games
                |                     |                    |
                v                     v                    v
        Render Commands      DrawTarget Adapter (Sec 21) ---'
                |                     |
                v                     v
              Cached 2D Renderer (shared)
          /            \
 Sprite Cache        Tile Cache      (+ glyph cache, Sec 22.1)
                |
                v
        Strip Renderer
                |
                v
        Double Strip Buffer
                |
                v
     SPI DMA (100MHz, already exists)
                |
                v
              LCD
```

Result, if fully realized (Phase 9, Section 20 — the end state, not
the starting point):

* No full framebuffer — ~95% less static RAM committed to display
  buffers than today.
* SPI stays busy continuously (extending, not replacing, the overlap
  pattern already in `display.rs`).
* A real sprite/tile cache becomes affordable, addressing the actual
  cause of `map_blit`'s dominance (Section 8) — not by finding a
  cleverer place to put 32KB, but by making 32KB (or more) genuinely
  free to spend.
* **Everything** that puts pixels on this panel — both UI systems, all
  11 games — shares one rendering system instead of each owning its
  own `ScreenTarget`/`DrawTarget`-into-a-shared-buffer bridge. Getting
  there is one shared adapter (Section 21) plus one game-specific
  command path (Section 7), not two unrelated efforts.

---

## 19. Open Questions / Risks Not Yet Resolved

Listed honestly rather than glossed over, since this document's whole
premise is "think about this more carefully before building it again":

1. **Scanline-order mismatch** (Section 7) — Balmung/Celeste's
   existing draw order (background pass, then arbitrary-Y entity
   passes, then HUD) doesn't naturally decompose into "render strip N
   once, move on" without either re-filtering a command list per
   strip or restructuring the games' own draw calls. Needs a working
   prototype against Balmung specifically (the most render-cost-heavy
   game) before claiming this generalizes to all 11 games.
2. **Real per-strip CPU cost is unmeasured** (Section 13) — the
   estimate that per-strip work fits inside the per-strip DMA window
   assumes caching removes most of the redundant per-strip background
   work; if it doesn't, this could regress total frame time even
   while fixing the RAM problem.
3. **Direct-draw games without a platform-trait seam** (Ardynia,
   Arduventure) have no natural place to intercept "pixel write" and
   turn it into "command" — they'd need bespoke adaptation, not a
   drop-in trait-body swap like Celeste/Balmung.
4. **The `DrawTarget` adapter (Section 21) is unproven until Phase 2
   actually builds and ships something through it.** The reasoning
   that it can capture arbitrary `fill_solid`/`fill_contiguous`/
   `draw_iter` calls (including glyph rendering via `multi_mono_font`,
   Section 2.7) as generic commands is sound on paper, but a "one
   adapter serves both UI and six unrelated games" claim needs the
   first real page migrated (Phase 2) before it's more than a plan.
   If it turns out UI and games need meaningfully different command
   granularity, the "build once, reuse for free" premise behind moving
   Phase 4 earlier weakens, and the six `DrawTarget` games' migration
   should probably slip back to "not planned unless there's a concrete
   reason," as an earlier draft of this plan had them.
5. **Whether both UI systems need to fully migrate, or one gets
   retired, is an open product decision** (Section 20, Phase 3) — this
   document identifies the question but doesn't answer it. Until it's
   answered, Phase 9 can't assume only one UI system's worth of pages
   needs migrating.
6. **The exact free-RAM number after Phase 9 needs a real
   `cargo xtask build-debug` measurement**, not the illustrative
   arithmetic in Section 14 — expect the actual number to differ from
   the estimate, and to depend on the Phase 3/Phase 8 decisions about
   what (if anything) never migrates.
7. **RAM usage temporarily increases, not decreases, during Phases
   5-8** (Section 14's mid-migration layout) — both the old
   framebuffers and the new strip buffers/cache are resident at once.
   Worth confirming via `cargo xtask build-debug` at each of those
   phases that this temporary increase doesn't itself eat too far into
   the ~136KB baseline margin from Section 2.2, especially during
   Phase 6 while Balmung's cache is still being grown incrementally.

---

## 20. Migration Plan

Explicit instruction from the project owner: **stabilize the current
game first (done — see `project-balmung-port` memory for the round-by-
round history), this document is a plan only.** Nothing below starts
until a specific phase is explicitly approved. Explicit instruction
for the plan itself, given twice this session a "clean build" turned
out not to mean "works on hardware": **the new system is added
alongside the existing one and migrated into gradually, one thing at a
time — never a replace-in-place cutover.** Every phase up through
Phase 8 is purely additive (new files, new opt-in code paths); nothing
existing is modified or removed until Phase 9, and Phase 9 only
touches what everything remaining has already stopped depending on.
Scope now explicitly includes both UI systems, not only games (Status
section, Section 2.7) — without that, Phase 9 (the only phase that
actually reclaims RAM) can never happen, since UI shares the same
`FRAMEBUF_A`/`FRAMEBUF_B` every game does.

**Recommended ordering, and why it changed from an earlier draft of
this plan**: an earlier version of this plan put Balmung first, since
it's the highest-value target (Section 13's numbers are the reason
this document exists at all). Discovering that the settings UI and the
six `DrawTarget` games share one adapter (Section 21) changes that —
UI pages are lower complexity than Balmung (mostly rectangles and
text, already have *some* dirty-tracking, Section 2.7), and migrating
one is a much cheaper way to prove the strip/command pipeline actually
works end-to-end before spending effort on Balmung's harder scanline-
order problem (Section 7, Section 19 item 1). The plan below front-
loads that lower-risk validation, then applies the now-proven mechanism
to the higher-value, higher-complexity target.

**Phase 0 — foundation, dead code, zero integration.** Build, as an
isolated module (or crate), fully unit-tested on host, calling and
called by nothing existing yet:
* `DrawCommand` and the command-consuming strip renderer (Sections 7,
  12).
* A *small* sprite/tile RGB565 cache (Sections 8-9) — not 32KB,
  something on the order of a few KB to start; grown in later phases,
  never committed to a size up front (the direct fix for both crashes
  Section 3 describes).
* A generic `embedded_graphics::DrawTarget` adapter (Section 21) that
  translates ordinary `fill_solid`/`fill_contiguous`/`draw_iter` calls
  into `DrawCommand`s — this is what lets UI pages and the six cheap
  games join later without rewriting their own drawing code.

**Phase 1 — one opt-in integration point, nothing existing changes
behavior.** Add a *new*, selectable rendering mode to the display
task, alongside the ping-pong and single-buffer/list modes that
already exist (Section 2.3-2.4) — defaulting to **off** everywhere.
This mode still targets the *existing* shared framebuffer, not new
strip buffers yet — decoupling the CPU-cost fix (commands + cache)
from the RAM-reduction fix (strips) lets both be validated one at a
time against a memory layout that isn't also changing underneath them.

**Phase 2 — exactly one settings/menu page opts in.** Using Phase 0's
`DrawTarget` adapter, migrate the single simplest, most static page
(a good candidate: the About page, or a non-scrolling page with no
animation) to route through the new pipeline. Every other page, both
UI systems' remaining pages, and all 11 games are completely
unaffected. This is the first real, on-hardware proof that a command
list can become correct pixels through the new path at all, on the
lowest-stakes possible content.

**Phase 3 — remaining UI pages, one at a time, both systems.** Widen
to the rest of the alt-UI pages (the actively-developed direction,
Section 2.7), then the old widget-UI pages. **Open decision, not
assumed here**: since both UI systems are independently user-
selectable today and both actively maintained, either both need to
finish migrating before Phase 9 can drop `FRAMEBUF_A`/`FRAMEBUF_B`
entirely, or the project makes an explicit, separate decision to
retire one of them — that's a product decision this document doesn't
make on its own. The old settings-group page's hardware VSCRDEF/VSCSAD
scroll trick (Section 2.7) should be **preserved as-is, coexisting
with the new pipeline, not replaced by it** — it's already an
effectively-zero-CPU mechanism; routing it through a generic command
system wouldn't obviously improve it and risks losing that property.

**Phase 4 — the six `DrawTarget` games opt in.** Tetris, Snake,
Game2048, UncleWorm, Minesweeper, BlockDude, via the *same* adapter
Phase 2-3 already proved on UI — expected to be genuinely low-effort
at this point, unlike treating them as a standalone effort (an earlier
draft of this plan listed them as "not planned" for exactly that
reason; that changes once the adapter exists for other reasons).

**All six games done, Phase 4 complete.** Tetris was migrated first on
the (later corrected — see the Status section above) assumption that
Snake/Game2048/BlockDude's `RoundedRectangle`/`Circle`/`Image` draws
would be far more expensive per-shape than Tetris's plain
`Rectangle::fill_solid` blocks. Reading `embedded-graphics`'s own
source mid-Snake-migration showed `RoundedRectangle`/`Circle` fills
decompose into one `fill_solid` call *per row*, not per pixel — just as
cheap as Tetris's rectangles — so Snake, Game2048, and UncleWorm all
used the same simple per-item batching Tetris did, no special caching
needed. Minesweeper turned out to already be in Tetris's cheap category
(`draw_cell` is plain `fill_solid` only). Block Dude's `Image::draw`
sprite blits *are* genuinely per-pixel (raw image data isn't
scanline-fillable) but proved cheap at 16×16=256px without caching.
Every game followed the same discipline: per-logical-unit
`render_via_commands` calls (never per-frame, never per-pixel), a
verbatim pre-migration reference copy, byte-identical regression tests,
and measured (never guessed) `*_MAX_COMMANDS` constants — repeatedly
catching real undersizing bugs from measuring the wrong "worst case"
input (wrong size preset, wrong assumed-biggest value, digit *shape*
mattering more than digit *count*). Full per-game numbers and every bug
found are in this project's `project_rendering_overhaul` memory file,
not duplicated here. Final verification: `cargo xtask fmt`/`clippy`/
`test`/`build-debug` all clean, 716 `supren-games` tests passing, RAM
unchanged at 73.55% (every `CommandSink` here is transient per-call
stack, never static), FLASH 900KB/8MB (11.0%).

Required, additive infrastructure move alongside Tetris:
`RawPixelBytes`/`render_via_commands` relocated from `supren-core` to
`supren-render` (Section 21 already anticipated this — `supren-render`
is the shared foundation both `supren-core` and `supren-games` sit
above) so `supren-games` can reach the command pipeline without gaining
a dependency on `supren-core` (which already depends on it — the other
direction would cycle). `supren-core` re-exports both from their old
module paths, so no alt-UI call site needed to change.

**Phase 5 — strip buffers, introduced on already-migrated, low-
complexity content first.** Once Phases 2-4 have proven the command
path, introduce the actual strip-buffer DMA mechanism (Sections 5-6)
as another new, opt-in mode — adopted first by whichever migrated
UI page or cheap game is simplest, not by Balmung. `FRAMEBUF_A`/
`FRAMEBUF_B` still exist and are still used by anything not yet on
strips — total static RAM usage temporarily goes *up* slightly during
this phase and the two after it (old framebuffers + new strip buffers
both resident at once); that's expected, not a regression. The RAM
payoff is Phase 9's job.

**Phase 6 — Balmung opts in; every other game and all migrated UI
unaffected.** Now that the command/strip mechanism is proven on
simpler content, apply it to the actual motivating problem (Section
13): convert Balmung's `Tic80` trait implementation to emit commands
(Section 7's per-frame-list approach), consuming Phase 5's strip
renderer. Build the **visible tile-id cache (Section 9.1) before** the
pixel-level `ImageCache` (Sections 8-9's merged cache, Section 23) —
9.1 addresses "which tile is here" (re-derived from the world map every
frame today), 8-9 addresses "what does this tile's id resolve to in
pixels" (`map_blit_us`'s measured cost) — both real, but 9.1 is
upstream of and larger than 8-9 for an open-world camera-scrolling
game. Grow the `ImageCache` in small increments **verified on real
hardware at each step** — never a single large jump, the direct lesson
from Section 3's two crashes. This is also where the scanline-order
mismatch (Section 7, Section 19 item 1) has to actually get solved,
now informed by whatever Phases 2-5 learned about the mechanism's real
per-window CPU behavior on simpler content, and where Section 7.1's
command bucketing becomes worth doing if Balmung's real command counts
(up to 64 mobs/32 effects/24 projectiles) show the naive per-window
linear scan actually costing something.

**Phase 7 — Celeste/Celeste2 opt in**, reusing Phase 6's approach (same
`Pico8`-shaped seam), one at a time.

**Phase 8 (optional, lower priority) — Ardynia/Arduventure.** No
existing trait seam; requires touching their renderers directly, not
a drop-in adapter or trait-body swap. Worth revisiting only once
Phases 2-7 have proven the approach's value, and only if these two
games are actually shown to need it (neither has Balmung's
`map_blit`-scale cost problem today).

**Phase 9 — cleanup, the only subtractive step.** Once everything
that's going to migrate has migrated — both UI systems (or an explicit
decision to retire one, Phase 3), the six `DrawTarget` games (Phase
4), Balmung/Celeste/Celeste2 (Phases 6-7), and Ardynia/Arduventure if
pursued (Phase 8) — remove or shrink `FRAMEBUF_A`/`FRAMEBUF_B` to
whatever's still actually needed by anything that didn't move. This is
where the ~280KB RAM reclaim from Section 5 actually materializes —
deliberately last, not first, and only once nothing still depends on
the memory being removed.

Each phase gets the same verification discipline already established
in this project: `cargo xtask test`/`clippy`/`fmt`, a full
`cargo xtask build-debug` RAM/FLASH check, and — given this exact
class of change has now caused two real on-device crashes from a
passing build — **mandatory on-device confirmation before a phase is
considered done**, not just a clean build. Because every phase through
Phase 8 is additive and opt-in per page/game, a failure at any step is
contained to whichever one thing most recently opted in — everything
else, including already-migrated pages/games from earlier phases, is
unaffected and needs no re-verification.

---

## 21. A Shared `DrawTarget` Adapter — Unifying UI and the Six Cheap Games

The single biggest reason to include UI in this plan at all (beyond
"it has to migrate eventually or Phase 9 never happens"): **both UI
systems and six of the eleven games already draw through the exact
same trait**, `embedded_graphics::DrawTarget<Color = Rgb565>` (Section
2.5, Section 2.7). That trait has a small, fixed set of required
methods — `draw_iter` and (via a default `fill_solid`/
`fill_contiguous`) rectangular fill operations. Anything that already
calls these — old-widget UI via `matrix_gui::Ui`, alt UI directly,
Tetris/Snake/Game2048/UncleWorm/Minesweeper/BlockDude — never has to
change its own drawing calls at all if a *new implementor* of
`DrawTarget` sits in place of today's raw-framebuffer one and turns
those same calls into `DrawCommand`s instead of writing pixels
immediately:

```rust
struct CommandDrawTarget<'a> {
    commands: &'a mut Vec<DrawCommand, N>, // or similar bounded collection
}

impl DrawTarget for CommandDrawTarget<'_> {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where I: IntoIterator<Item = Pixel<Rgb565>> {
        // one DrawCommand per pixel run, or coalesce adjacent same-color
        // pixels into a single Rectangle command where cheap to detect
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        self.commands.push(DrawCommand::Rectangle { color, rect: (*area).into() });
        Ok(())
    }
}
```

Text rendering needs no special handling at all: `multi_mono_font`'s
`MultiMonoTextStyle::draw` already only ever calls `fill_solid`/
`fill_contiguous`/`draw_iter` on whatever `DrawTarget` it's given
(Section 2.7) — swap the target, and glyph draws arrive at the command
layer as ordinary rectangle/pixel-run commands automatically, with no
UI-specific "Text" command needed in practice (Section 7's
`DrawCommand::Text` variant may still be worth keeping for games that
want to skip the per-glyph overhead, but UI doesn't need it to work).

**This is why the six `DrawTarget` games moved from "not planned" to
Phase 4** in the current plan (Section 20): once this adapter exists
for UI's sake, it costs those games essentially nothing extra to also
use it — the earlier draft's caution ("not worth the risk/effort" for
architectural purity alone) was correct in isolation, but stops
applying once the adapter is being built regardless. Section 19 item 4
is the honest caveat: this is a reasonable bet, not yet a proven one,
until Phase 2 actually migrates one real page through it.

`matrix_gui::Ui` (the old widget system's wrapper, Section 2.7) is
itself generic over its `DrawTarget`, so the old UI system needs no
changes beyond handing it a `CommandDrawTarget` instead of a raw
framebuffer reference — the widget layer itself is untouched.

---

## 22. Further Optimization Ideas

Ideas beyond what a direct reading of the original sketch this
document started from would have produced, informed by researching
this codebase's actual UI architecture (Section 2.7) while extending
the plan to cover it.

### 22.1 A cross-cutting glyph cache, not a UI-specific one

Both UI systems and several games (Balmung has its own bitmap font,
Section 2.6-adjacent) render text every frame. Since Section 21
establishes that glyph draws arrive at the command layer as ordinary
rectangle/pixel-run commands, a single glyph-shaped cache — keyed by
`(font_id, glyph, foreground_color, background_color)`, storing the
rendered RGB565 pixel patch — could sit *underneath* both UI and any
game using the same font rendering path, rasterizing each distinct
glyph-in-a-given-style once and blitting the cached patch thereafter.
This is a smaller, more targeted version of Section 8-9's sprite/tile
cache, applied to the one asset class (text) that's common to
*everything* in this system, UI and games alike — worth building once
as a shared primitive rather than once per UI system and once per
game.

### 22.2 A UI row/widget content cache, distinct from position

Flagged at the end of Section 2.7: the alt UI's animation-driven list
rendering (`AltMenuAnim`) re-rasterizes every visible row's glyphs on
every single animation frame while a scroll/selection-change animation
is in flight, because nothing separates "what a row looks like" from
"where a row currently is." A small cache keyed by
`(row_content_hash, selected_state)`, storing the row's rendered
pixels independent of its Y position, would let the animation loop
become almost pure `memcpy`-to-a-moving-offset instead of re-running
the font rasterizer at 60fps for content that isn't actually changing,
only sliding. This is the UI-specific analog of Section 8's
`SpriteCacheKey` design (position deliberately excluded from the key,
for the same reason), and is a strong complement to — not a
replacement for — the old system's already-fine-grained row-band
tracking and the alt system's `occupied_band` mechanism (Section 2.7):
those decide *whether* to touch a region at all; this would decide
*how cheaply* to touch it once the decision is "yes."

### 22.3 Keep the hardware scroll trick as a permanent special case

Restated from Section 20 (Phase 3) because it's easy to lose sight of
amid a big rewrite: the old settings-group page's VSCRDEF/VSCSAD
mechanism (Section 2.4, Section 2.7) is *already* close to the
theoretical best case for a scrolling list — a register write, no
CPU-side re-render, no DMA transfer at all for the scroll motion
itself. Nothing in this design should try to replace it with a
software-generic mechanism; the recommendation is to leave it exactly
as-is, coexisting with whatever else migrates, and treat it as a
reminder that not every screen benefits from the same optimization —
matching each screen's actual redraw pattern to the cheapest available
mechanism (hardware scroll for a fixed-height row list; commands +
cache + strips for a camera-scrolling game; a plain static command list
for an About page that basically never changes) is more valuable than
forcing everything through one identical pipeline for its own sake.

---

## 23. External Design Review — What Was Accepted and Rejected

An external review pass of this document (a second AI, given the doc
and asked for architectural feedback) produced several suggestions.
Each was evaluated against this project's own established constraints
(the RAM-crash history of Section 3 above all) rather than adopted
wholesale — accepted where it genuinely improves the plan without
fighting those constraints, rejected where it would reopen a problem
already solved the hard way.

**Accepted, and folded into the sections above (not repeated here):**

- **DMA-window framing** — a "strip" is one instance of a general
  `{ y_start, y_end }` DMA window, height a tunable, not a fixed
  design choice (Section 5).
- **"Framebuffer is temporary" reframing** — the eventual `StripBuffer`
  pair is DMA staging memory, never a complete-frame concept; Phase 9's
  removal is "stop needing a framebuffer," not "use a smaller one"
  (Section 5).
- **Command bucketing** — grouping commands by which DMA window(s)
  they intersect, once per frame, instead of every window linearly
  rescanning the full command list. Real, but only once Phase 5's
  actual per-window loop exists — there is only one window today
  (Section 7.1).
- **Merged `ImageCache`** — one cache type keyed by
  `(image_id, palette_generation, flip, rotation)` instead of parallel
  `SpriteCache`/`TileCache` types with identical shape (Section 8).
- **Visible tile-id cache** — a small, separate cache of *which tile
  ids are currently on screen* (screen-relative, ~1200 bytes for a
  40×30 view), updated one row/column per tile-boundary scroll,
  sitting *upstream* of the pixel-level `ImageCache` and addressing a
  cost (re-deriving the visible list from the world map every frame)
  that Section 8's `map_blit_us` measurement doesn't cover by itself —
  correctly identified as underweighted in earlier drafts of this
  document (Section 9.1).

**Rejected:** replacing `DrawCommand`'s enum with a `RenderItem { bounds(), draw() }`
trait-object model (one dynamically-dispatched type per drawable kind,
rather than a closed enum). This document's `DrawCommand` being a
small, `Copy`, non-owning enum is not an oversight — it's the direct,
hard-won fix for two real firmware crashes (Section 3) caused by
oversized/unpredictable memory footprints, reinforced again when the
original owned-`[u16; 64]` `Blit` variant was found to cost ~138 bytes
per command regardless of which variant was actually in use (Section
20, Phase 2's real finding) and fixed by borrowing instead. A
trait-object model reintroduces exactly the size-unpredictability that
fix eliminated: `dyn RenderItem` needs either boxing (a heap this
project doesn't want) or an erased fixed-size storage buffer sized to
the *largest* possible implementor, which is the same "every variant
costs as much as the biggest one" problem the enum already solved,
just hidden behind a trait instead of stated as a `match`. The enum
approach — add a new `DrawCommand` variant when a genuinely new
primitive doesn't fit the existing three, exactly as `Blit` itself was
added — stays the design. Extensibility for circles/gradients/
particles/nine-patches/vector icons, if any of those are ever actually
needed, is a "add one more enum variant" problem, not a reason to
generalize away from the enum pre-emptively.

## Phase 7 — Glyph Blit: Direct-to-Buffer Rendering & Cache Structure Optimization

**Status: implemented, measured on hardware.** Two changes shipped together;
combined result on the hardware settings page (worst-case: ~15 items
scrolling, all 10 strips dirty) was **47 → 48.5 fps** (~1.5 fps gain).
The About-page benchmark (background blit + 5-char title, continuous
10/10 strips) was **cpu-neutral** — its CPU time is dominated by the
153 KB/frame background memcpy, not text rendering.

### 7.1 Direct-to-buffer glyph rendering

`draw_str_cached_direct` (new function in `glyph_cache.rs`, exported
from `supren-render`) bypasses the `CommandSink` → `render_strip`
pipeline entirely.  Instead of emitting 30–100 individual
`DrawCommand::Pixel` commands per glyph through a `CommandSink`, then
walking them in `render_strip` with per-command Y-intersection checks,
the cached ink offsets are written **directly** to the strip buffer as
RGB565 bytes — one `buf[off] = color_bytes[…]` per ink pixel.

Transparency is preserved naturally: only ink pixels are written; the
photographic background (already blitted into the strip buffer) is left
untouched, same as the uncached path.  No `DrawCommand::Blit` variant
was needed — `Blit` is opaque (Section 7) and would overwrite the
background.

All strip-rendering callers updated:
- `alt_common.rs` — `render_list_strip`, `render_static_strip`,
  `draw_monospace_via_commands_windowed` (now a thin wrapper over
  `draw_str_cached_direct`), new `draw_title_direct` helper.
- `alt_main_menu.rs` — `render_strip` (all text lines).
- `alt_profile_select.rs` — `render_strip` (title, "Back", all
  profile items; eliminated the selected/unselected CommandSink split
  since overflow is no longer a concern).
- `alt_settings_group.rs` — `draw_row_text_windowed` (both selected
  and unselected paths unified into one `draw_str_cached_direct` call).

Full-frame `render` functions (the non-strip path) were **not changed**
— they still use `CommandSink` + `render_via_commands`.  Only the
strip/DMA path was optimized.

### 7.2 Structure-of-arrays GlyphCache

The original `GlyphCache<32, 200>` stored entries as
`Option<(GlyphKey, [(i8,i8); 200], u16)>` — each slot ~410 bytes.
The `get` method did a linear scan through all 32 slots, striding
through **~13 KB** of interleaved key+data just to compare 5-byte keys.
On the RP2350 (Cortex-M33, no hardware data cache for RAM), this is
extremely expensive.

**Fix**: split into parallel arrays — `keys: [Option<GlyphKey>; SLOTS]`,
`data: [[(i8,i8); MAX_INK]; SLOTS]`, `counts: [u16; SLOTS]`.  The key
scan now touches only **~256 bytes** (32 × 8-byte `Option<GlyphKey>`),
and the heavy data array is indexed only on a confirmed hit.

Additionally, `draw_str_cached_direct` previously called `cache.get()`
**twice per character** (once to check for a miss, once to read data).
New `find_index` + `get_by_index` API reduces this to **one key scan
per character**: `find_index` returns a slot index, `get_by_index`
accesses the data array directly.  `insert` now returns `Option<usize>`
(the slot index) so a miss-resolve-insert path can immediately index
into the data without a second scan.

### 7.3 Remaining CPU bottleneck analysis

With text rendering now fast, the **background blit** dominates: 10
strips × 240×32×2 = 153,600 bytes of memcpy ≈ 5,300 µs (measured on
the About page, which is *just* background + title).  The hardware
settings page adds ~10,800 µs on top of that for item processing.

**Identified redundant work** (next optimization targets):

1. **`nth_writable(descs, group_id, i)`** — linear scan of the full
   descriptor table, called per visible item **per strip**.  The same
   item appears in 1–3 overlapping strips; each strip re-scans from
   scratch.  Should be computed **once per frame** and passed to each
   strip call.

2. **`fmt_value(desc, struct_bytes, &mut val)`** — formats each
   setting's display value from raw bytes, called per visible item
   **per strip**.  Same redundancy as above — the value doesn't change
   within a frame.

3. **Background blit for invisible strips** — `blit_background_rows_
   windowed` runs unconditionally for every dirty strip, even those
   that contain no visible items and no title.  Skipping these would
   eliminate pure-memcpy strips at the edges of the dirty band.

4. **STRIP_HEIGHT tuning** — currently 32 pixels.  Reducing to 16
   would halve per-strip blit cost and double the opportunity for
   dirty-strip skipping, at the expense of more SPI address-window
   overhead per frame.

These are the planned targets for Phase 8 (per-frame pre-computation
and strip-level culling).
