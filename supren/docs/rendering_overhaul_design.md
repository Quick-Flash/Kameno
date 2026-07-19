# Cached Strip Renderer — Design Document

## Status

Design-only. Nothing in this document is implemented. Do not begin
implementation until this plan is reviewed and a phase is explicitly
approved to start — see [Section 20, Migration Plan](#20-migration-plan)
for why this has to land in phases and where the real risk is.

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
step, not the first — strip buffers get introduced (Phase 3) and used
by whichever games have migrated *while the old framebuffers still
exist* for everyone else, so the ~280KB isn't reclaimed until Phase 6.
It's still the number that ultimately justifies the redesign: enough
headroom that even a generous 64KB cache would leave far more free
space than exists today.

20 strips cover the full 320px height (`320 / 16`).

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

---

## 9. Tile Cache

Same idea, keyed by tile id instead of sprite id, populated from the
same `TILES_UNPACKED`/`SPRITES_UNPACKED` compile-time-unpacked source
data (Section 2.6) already in flash. Given the RAM lesson from Section
3, this should be sized conservatively and *proven on real hardware*
before scaling up — start with a fraction of the tile set (the most
frequently visible ids, or a small LRU/direct-mapped cache) rather
than caching all 256 tiles up front the way both crashed attempts did.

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
measurement once Phase 3 (Section 20) exists, before later phases
are sized.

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

Mid-migration (Phase 3, Section 20) — both systems resident at once,
by design; this is expected to be the *tightest* RAM point of the
whole migration, not the steady state:

```
SRAM (512KB total)
+------------------------+
| FRAMEBUF_A             |  153,600 B   (still used by every non-migrated game)
| FRAMEBUF_B             |  153,600 B
| Strip buffer A          |    7,680 B   (Balmung only, so far)
| Strip buffer B          |    7,680 B
| Sprite/tile cache       |  TBD, small, grown incrementally per Phase 2
| (everything else, as    |
|  today)                 |   ~69,000 B
+------------------------+
| Free                    |  shrinks slightly vs. today, by however big
|                         |  the strip buffers + cache are at this point
+------------------------+
```

Illustrative target *after Phase 6* (Section 20), once every migrated
game no longer needs `FRAMEBUF_A`/`FRAMEBUF_B` and they're removed or
shrunk to whatever's still needed by any game that stayed on the old
path:

```
SRAM (512KB total)
+------------------------+
| Strip buffer A         |    7,680 B
| Strip buffer B         |    7,680 B
| Sprite/tile cache      |   TBD, sized incrementally, verified per step
| (any remaining old      |
|  framebuffer, only if   |
|  a game never migrated) |   0 to 307,200 B, depending on Phase 5's outcome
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
* Explicit render layers (background / objects / particles / UI) —
  Balmung already has an implicit version of this via
  `depth_sorted_indices` + a separate HUD pass; formalizing it as
  named layers would mostly be making an existing structure explicit.

---

## 18. Summary

```
              GAME
                |
                v
        Render Commands
                |
                v
       Cached 2D Renderer
          /            \
 Sprite Cache        Tile Cache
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

Result, if fully realized:

* No full framebuffer — ~95% less static RAM committed to display
  buffers than today.
* SPI stays busy continuously (extending, not replacing, the overlap
  pattern already in `display.rs`).
* A real sprite/tile cache becomes affordable, addressing the actual
  cause of `map_blit`'s dominance (Section 8) — not by finding a
  cleverer place to put 32KB, but by making 32KB (or more) genuinely
  free to spend.
* Games/UI share one rendering system instead of each owning its own
  `ScreenTarget` bridge into a shared buffer.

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
4. **`DrawTarget`-based games** (Tetris, Snake, Game2048, UncleWorm,
   Minesweeper, BlockDude) go through `embedded_graphics` today, a
   different abstraction entirely from the raw-draw path this whole
   document is framed around — folding them into the same command
   system, versus leaving them on a separate (already working,
   already small/cheap) path, is an open decision, not a foregone
   conclusion. These games are cheap today; forcing them through a
   new system for architectural purity alone may not be worth the
   risk/effort.
5. **The exact free-RAM number after Phase 6 needs a real
   `cargo xtask build-debug` measurement**, not the illustrative
   arithmetic in Section 14 — expect the actual number to differ from
   the estimate, and to depend on whether any game ends up staying on
   `FRAMEBUF_A`/`FRAMEBUF_B` permanently (Phase 5's "not planned" list).
6. **RAM usage temporarily increases, not decreases, during Phases
   3-5** (Section 14's mid-migration layout) — both the old
   framebuffers and the new strip buffers/cache are resident at once.
   Worth confirming via `cargo xtask build-debug` at each of those
   phases that this temporary increase doesn't itself eat too far into
   the ~136KB baseline margin from Section 2.2, especially early in
   Phase 2 while the cache is still being grown incrementally.

---

## 20. Migration Plan

Explicit instruction from the project owner: **stabilize the current
game first (done — see `project-balmung-port` memory for the round-by-
round history), this document is a plan only.** Nothing below starts
until a specific phase is explicitly approved. Explicit instruction
for the plan itself, given twice this session a "clean build" turned
out not to mean "works on hardware": **the new system is added
alongside the existing one and migrated into gradually, game by game —
never a replace-in-place cutover.** Every phase up through Phase 5 is
purely additive (new files, new opt-in code paths); nothing existing
is modified or removed until Phase 6, and Phase 6 only touches what
every remaining game has already stopped depending on.

**Phase 0 — foundation, dead code, zero integration.** Build the new
primitives as an isolated module (or crate): `DrawCommand`, the
command-consuming strip renderer (Sections 7/12), and a *small*
sprite/tile RGB565 cache (Sections 8-9) — not 32KB, something on the
order of a few KB to start. Fully unit-tested on host, the same way
every other module in this codebase is. **Nothing existing imports or
calls any of this yet** — it can't regress anything because nothing
depends on it. This is where the cache-sizing lesson from Section 3
gets applied for real: grow it in small steps, each one actually
built and run, rather than committing to a size up front.

**Phase 1 — one opt-in integration point, existing games untouched.**
Add a *new*, selectable rendering mode to the display task, alongside
the ping-pong and single-buffer/list modes that already exist
(Section 2.3-2.4) — defaulting to **off** for every game that exists
today. When off (the default, and the only state for every current
game at the end of this phase), behavior is bit-for-bit what it is
right now. Deliberately, this new mode still targets the *existing*
shared framebuffer, not new strip buffers — decoupling the CPU-cost
fix (commands + cache) from the RAM-reduction fix (strips) means the
cache can be validated against the current, already-understood memory
layout before also changing that layout. Strip buffers are introduced
later (Phase 3), once the command/cache path itself is proven.

**Phase 2 — Balmung opts in; the other 10 games do not change at
all.** Balmung is both the most expensive game today (Section 13) and
the one with the cleanest seam (the `Tic80` trait, Section 2.5) — flip
*only* its trait implementation to route through Phase 0/1's new path.
Celeste, Tetris, Snake, every other game keeps running through the
exact code it uses today, completely unaffected. Grow the cache size
in small increments here, each one built, flashed, and confirmed
stable **on real hardware** before growing further — this replaces
the single 32KB leap that crashed twice. If anything regresses,
reverting is a one-line flag flip back to the old path for Balmung
alone, not a multi-file rollback affecting other games.

**Phase 3 — strip buffers, still additive.** Once Phase 2 is stable,
introduce the actual strip-buffer DMA mechanism (Sections 5-6) as
*another* new, opt-in mode that Balmung (and only Balmung, so far)
switches to. `FRAMEBUF_A`/`FRAMEBUF_B` still exist and are still used
by every other game — total static RAM usage temporarily goes *up*
slightly during this phase (old framebuffers + new strip buffers both
resident at once), not down yet. That's expected and fine; the RAM
payoff is Phase 6's job, not this one's.

**Phase 4 — Celeste/Celeste2 opt in**, reusing whatever Phases 2-3
built for Balmung (same `Pico8`-shaped seam), one at a time, with the
same on-hardware-before-widening discipline.

**Phase 5 (optional, lower priority) — Ardynia/Arduventure.** No
existing trait seam; requires touching their renderers directly, not
a drop-in trait-body swap. Worth revisiting only once Phases 1-4 have
proven the approach's value, and only if these two games are actually
shown to need it (neither has Balmung's `map_blit`-scale cost problem
today).

**Not planned**: forcing Tetris/Snake/Game2048/UncleWorm/Minesweeper/
BlockDude onto this system. They're cheap today via `DrawTarget`; there
needs to be a concrete reason (not just consistency) before spending
effort moving them — and per the migration principle, they're free to
simply never move, staying on `FRAMEBUF_A`/`FRAMEBUF_B` indefinitely
if that's the right call once the rest has migrated.

**Phase 6 — cleanup, the only subtractive step.** Once every game
that's going to migrate has migrated (and an explicit decision is made
about which, if any, games are staying on the old path permanently —
see the "not planned" list above), remove or shrink
`FRAMEBUF_A`/`FRAMEBUF_B` to whatever's still actually needed by
whichever games didn't move. This is where the ~280KB RAM reclaim from
Section 5 actually materializes — deliberately last, not first, and
only once nothing still depends on the memory being removed.

Each phase gets the same verification discipline already established
in this project: `cargo xtask test`/`clippy`/`fmt`, a full
`cargo xtask build-debug` RAM/FLASH check, and — given this exact
class of change has now caused two real on-device crashes from a
passing build — **mandatory on-device confirmation before a phase is
considered done**, not just a clean build. Because every phase through
Phase 5 is additive and opt-in per game, a failure at any step is
contained to whichever one game most recently opted in — every other
game, including ones already successfully migrated in an earlier
phase, is unaffected and needs no re-verification.
