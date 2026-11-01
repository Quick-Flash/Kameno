<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# NES speed after the 2026-10-30 rebase

The local `emulation` work (RAM consolidation, NES on the emulator task) was
rebased onto upstream `14792a4`. Upstream's `c3f75d4` had two speed changes
that conflicted with our design, and both were left out at first:

1. **NES hot code in SRAM.** Upstream copied `.nes_ramfunc.*` into the
   shared `.gb_session` overlay at session start. The
   [RAM consolidation](../ram-consolidation-plan.md) removed that overlay,
   so the NES ran from XIP flash.
2. **Line jobs composed off the emulating core.** Upstream's core emitted line
   jobs and a core-1 task composed them. Our `nes::runner` composed whole
   lines on the emulator task.

This note records what was measured and what fixed it. Status: done, NES at
60 fps on the measured ROMs.

## Results

`cargo xtask nes-play-device '<rom>#profile#input' 40`, probe-release with
diagnostics, steady state. `core` is the emulator's time per frame (budget
16.6 ms).

| Build | Punch-Out!! | SMB3 |
| --- | --- | --- |
| A: upstream `14792a4` | 60 fps, `core` 13.6–14.2 ms | 60 fps, 12.9–13.0 ms |
| B: rebased, before this work | 42–44 fps, 22.3–23.3 ms | 47 fps, ~20.8 ms |
| B + line jobs | 42–44 fps, 22.4–23.6 ms | |
| + out-of-line hooks, hot code in SRAM | **60 fps, 15.4–15.8 ms, 0 deadline misses** | **60 fps, 14.1–14.2 ms, 0 misses** |
| + NES image trimmed to 27 KB | 60 fps, 15.9–16.2 ms | 60 fps, 14.9 ms |
| + display-paced runner | | 60 fps, 15.6 ms incl. ~1.2 ms waiting for the queue (14.4 ms emulating), 0 stale rows |
| + mapper special cases off the hot paths | | 60 fps, 14.9 ms incl. ~1.5 ms waiting (13.4 ms emulating; upstream 12.95) |
| + jobs built in their queue slot | | 13.26 ms emulating |
| + runner yields instead of spinning | | 13.30 ms, no waiting (`core` is now pure emulation) |
| + separate CHR row fast path in the ROM cache | | 13.13 ms |
| + cache slow paths resident, MMC3 banking and `PpuHook` in the NES image (final) | **14.0 ms** (upstream 13.6–14.2) | **13.0 ms** (upstream 12.95) |

Game Boy check on the final build: Link's Awakening DX 59 fps, average
4.9–5.3 ms (5.8–6.1 ms in the 2026-10-24 sweep).

## What mattered, in order

1. **Code placement (about 6 ms).** In B, 91% of PC samples were in NES code
   running from XIP flash. The hot code (about 58 KB then) is far larger than
   the 16 KB XIP cache. With it in SRAM, `core` dropped from 22.7 to about
   16.6 ms.
2. **Hook dispatch size.** The mapper hook enums' `call` methods were
   `#[inline(always)]`, so every hook site inlined a `match` over all mappers,
   often with the mapper bodies too. `nes_opcode` grew from 13.5 KB
   (upstream) to 28.1 KB, and `nes_write_cpu` from 0.9 to 6.9 KB. With
   `#[inline(never)]` (one call per hook, as upstream's function pointers
   were), they are back to 13.5 and 1.8 KB, and the whole hot set fits in RAM.
3. **`step_scanline` inlined into flash.** Without `#[inline(never)]` it was
   inlined into `supren_games::nes::runner::step`, which lives in `.text`,
   so its link section was ignored.
4. **Line jobs (no `core` change).** `NesHost` now accepts line jobs
   (`LINE_JOBS = true`): the queue carries `LineJob`s and `draw_raw`
   composes them on the display's core. `core` didn't move, because the
   expensive part is the tile fetch (`nes_background_line::<true>`), which
   stays on the emulator. It still moves composition (about 6 ms per frame)
   off the emulator core, and the display's queue wait dropped from about
   17 to 7 ms per frame.

The line queue's spinning (cleanup-debt item 8) was not a cost: the display
waits on its own core, the emulator never waited, and no wait timed out.

## Session RAM code

The mechanism is described in [docs/ram-code.md](../ram-code.md); this
section records how it came about.

RAM was the constraint: resident `.data` couldn't hold both the GB code
(29 KB) and the NES code (44 KB) while keeping the 32 KiB core-0 stack
reserve. Games that never run together now share one RAM region. See
`supren/crates/games/src/ram_code.rs` and `supren/memory.x`:

- A function joins a game's image with
  `#[cfg_attr(target_os = "none", unsafe(link_section = ".<game>_ramfunc"))]`.
  The images are `.gb_ramfunc` (supren-gb), `.nes_ramfunc` (supren-nes and
  `NesHost`) and `.drone_ramfunc` (the drone sim's renderer).
- `memory.x` links them in one `OVERLAY` (same run address, one flash
  image each, stored after `.end_block`). The region is as large as the
  largest image.
- Each session's `init_session` calls `ram_code::load(RamCode::…)` before
  running any of its RAM code.
- Code that runs outside its session (menus, tasks, interrupts, `Ink`) stays
  in `.data.ramfunc`, which is resident.
- Compiler builtins (`memcpy`, `memset`, division) are resident in
  `.ram_text`, which is copied at boot with `.data`.

**Linker thunks.** LLD reuses any long-branch thunk within range and doesn't
know about overlays. On the first device run, resident `adc_poll_once` called
`__aeabi_memclr4` through a thunk inside an overlay image and hard-faulted
before any game started. The NES image also called the GB image's `memcpy`
thunk. Two changes rule this out:

- `.data` and `.ram_text` come before the overlay, so resident callers
  create their own thunks first.
- The builtins live in RAM, so no image needs a thunk to them.

`supren_build::ram_code::check` runs after every firmware build and fails it
if any image branches into another image's code, or resident code branches
into the region. The fix it suggests is to make the shared callee resident.
It reads function starts and thunk ranges from `memory.map`, so the stripped
release ELF is checked too.

The region is as large as the largest image, so the NES image was trimmed
to the per-instruction and per-scanline code (27 KB, under GB's 29.5 KB).
The APU, mapper code, setup and the display-core composition
(`render_line_job`, `nes_render_sprite_line`) run from flash. With the full
52 KB NES image, release RAM was 453 KB; trimmed, it is **431 KB** (about
440 KB before this work). The trim cost about 0.5–0.8 ms per frame.

The panic prover already handled overlays. Its domain table is now one
list (`no_panic::OVERLAY_SECTIONS`) that includes `.drone_code`.

## Every mapper vs upstream's seven

Upstream's firmware compiled only mappers 0, 1, 2, 3, 4, 7 and 9; this branch
compiles all of them. On the host both cores run at the same speed (both
use `mapper-all` there), so the gap only showed on the device. Code that only
`mapper-all` compiles sat on paths every cartridge runs:

- `nes_read_cpu` checked for mapper 235 on every fetch-cache hit (redundant:
  235 never fills the cache), and `nes_read_cpu_inner` built mapper 31/235
  arguments for every PRG read. Those two mappers now take a `#[cold]`
  `nes_read_prg_special` (about 0.5 ms per frame).
- The background tile loops carried MMC5 extended attributes, non-VRAM
  nametables (`name_bank_read_other`) and host-less CHR (`inline_chr_row`)
  inline. That code never runs on the radio, but its registers made the
  loops spill. Now they're `#[cold]` out-of-line functions (about 0.5 ms).

Moving `MapperState` (64 KiB) to the end of `nes` made no difference, and
neither did putting the hook dispatchers in RAM. The remaining ~0.4 ms gap
to upstream is spread across the core.

## Later trims

- **Jobs built in place.** `BusHost::line_job_slot` / `commit_line_job`:
  the core captures each visible line's tiles, palette and sprites straight
  into its `LineQueue` slot (`reserve`/`commit`) instead of `nes.line_job`
  plus a ~190-byte copy. That field is gone; unqueued lines use a stack job.
- **No spinning.** The runner steps the core line by line and returns when
  the queue is full; the next poll carries on mid-frame (`IN_FRAME`, which
  also keeps `prepare_draw` from requesting a second frame). About 1.5 ms per
  frame of the emulator's core is free for other tasks.
- **Flash hot spots.** A profile of all of flash (4 KB buckets, then zoom)
  showed the ROM cache's `read_rom_slow`/`read_rom_row_slow` (~5.6% of
  samples), `nes_apu_frame` and MMC3 banking still running from flash. The
  two cache slow paths (shared by both emulators, 278 B) are now resident
  `.data.ramfunc`. `mapper4_update_banks` and `PpuHook::call` (MMC2's
  per-tile latch, Punch-Out!!) joined the NES image, which stays under the
  Game Boy's, so RAM is unchanged at 431 KB.
- **CHR row fast path.** `SectorCache` keeps `row_page`/`row_at` for
  `read_rom_row` apart from `last_page`, so CPU and pattern reads stop
  evicting each other's resident sector.

## Frame pacing: the rolling-picture bug

With the runner on its own 60.1 Hz timer and the display on its own clock,
real play broke the picture: rows jumped and rolled. My scripted runs never
triggered it, and they were bit-exact with the host. Recording the device's
buttons and per-frame hashes while playing, then replaying them on the host,
showed the game state never diverged. Only whole frames came out wrong, and
always in windows with stale rows. The cause: after a level-start SD stall,
the runner ran 2 frames back to back to catch up and got ahead of the
display. It then filled the 64-line queue, timed out and dropped the rest of
each frame, for about 10 s. In the first version, a newer frame at the queue
head also made `draw_raw` stop popping, so it never recovered.

Fixes (`nes/runner.rs`, `nes/live.rs`):

- **The display paces the runner.** It asks for the next frame when it
  receives the current frame's last line, so the emulator runs while the
  display sends the frame to the panel but can't get ahead. `prepare_draw`
  restarts the runner if that line never came. The runner polls the request
  every 250 µs while playing, because waking the emulator task from the
  display's `#[no_panic]` path isn't provable. The timer, `CATCH_UP` and the
  per-region frame period are gone.
- **`draw_raw` moves on to a newer frame** at the queue head instead of
  blocking on it.

Asking at the start of each display frame instead serialized the emulator
with the panel flush and ran at 51 fps.

Upstream never had this, because its display ran the emulator itself.

## Not done

- The remaining gap to upstream is 1.5–2 ms per frame. Remaining
  flash-resident NES code (14% of samples): the hook `call` dispatchers, the
  mapper bodies and the APU. Moving the dispatchers of the hooks a ROM uses
  into `.nes_ramfunc` is the next step if more speed is wanted. Each costs
  region size only if NES stays the largest image.
- The drone sim was started over USB without a fault; on the device it runs
  at 30 fps (checked by hand). Its 48 s bench wasn't run.
- The GB symbolizer in `gb_play_device.rs` resolves addresses through DWARF,
  which can't tell overlapping images apart. GB profiles may name NES or
  drone functions for GB samples.
