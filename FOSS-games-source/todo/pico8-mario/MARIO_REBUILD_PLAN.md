# Mario rebuild plan

Status: old implementation retired. New Rust decoder and assets compile;
43 records and 38 composed maps match independently executed Lua decoder.
Twenty asset-tool tests pass. Nine payload restorations recorded explicitly.
Title selection, intro timing, font, palettes, and repeatable rendering added;
60 Hz frame loop uses exact phase accounting. Small-player land movement,
terrain collision, animation, and forward camera scrolling implemented.
Small-player block hits, coin pickup/popups, multi-coin timers, item emergence,
item terrain movement, and vine growth added. Big-player land collision,
crouch/release input order, and two-part sprite drawing added. Mushroom/flower
collection, growth freeze, star/1up rewards, flashing palettes, floating score,
and bump/powerup interaction added. Powered brick breaking, shard motion,
fire controls/animation, fireball gravity/bounce/collision, and explosions added.
Enemy simulation,
death/exit transitions, swimming, title demo,
audio integration, and menu registration remain unfinished.
See `SOURCE_AUDIT.md`, `PAYLOAD_RESTORATIONS.json`, and `MEMORY_AUDIT.json`.

Validation (2026-09-29): formatting, full host tests, Clippy, license checks,
and release firmware build pass. Twenty-seven Mario Rust tests pass, including
224 checkpoints against original Lua actor update loop and 81 independently
executed host-Lua movement checkpoints (small/big walking, jumping, crouch
sliding, and crouched jumps). Animation tables checked against readable source;
full/strip rendering checked for title, intro, big, crouched, growth, and star
player. Additional 266 original-Lua checkpoints cover ordered collection,
strict overlap bounds, growth timing, world-timer freeze, flashing palettes,
score/lives, popup motion, star expiry, and bump/powerup interaction;
312 original-Lua fireball checkpoints cover control gates, facing, shooting
animation, cached counts, growth pause, wall probes, explosions, bounce,
fireball-to-fireball collision, expiry, and pruning. Debris pool stress and
full/strip rendering checks cover powered brick/fireball effects;
host Lua uses doubles, so those numeric comparisons allow 1/16 pixel drift.
PICO-8 fixed-point runtime comparison remains pending. Twenty asset-tool
tests pass. Firmware reports 1.99 MB flash and 394.02 KB RAM; Mario remains
unregistered, so these totals do not establish its live-session memory cost.
No device deployment or PICO-8 runtime comparison performed.
Host debug type sizes: `MarioGame` 62,768 bytes, `Blocks` 48,848 bytes,
`Actor` 48 bytes. These are host layouts, not ARM stack or live RAM measurements.
Expanded pool reserves 1,013 actors; enemy phase must revisit bounds.

## Decision and evidence

Rebuild Mario-specific Rust code from `mario_readable.lua`, identified by
user as development source used to create `mario.p8`. Use generated cart
to verify compression-sensitive data and behavior, not to drive translation.
Keep shared PICO-8 renderer, input, audio, and game lifecycle infrastructure.

Discarded port contained 2,930 Rust lines with incomplete initialization,
update, drawing, spawn patterns, and block updates. Replacement module now
participates in compilation and host tests. Host menu registration stays
disabled until playable. Git history and historical port plan preserve
previous attempt; they are not evidence of working behavior.

`smbp8.p8` identifies version 1.04 and author jadelombax. It contains named
functions and variables. `mario_readable.lua` is primary development-source
reference; author tools reduce its code size to produce `mario.p8`.
Local readable Lua still contains short names; use explicit Rust symbol
mapping rather than switching source based on naming. `smbp8.p8` provides
secondary explanatory context only until its relationship to development
source is verified. Verify generated-cart and PNG correspondence before
using either for asset checks.
`picomap_smb.p8` is customized map editor; use it to
understand encoding, not as game runtime. Confirm source/cart equivalence
before combining assets from separate files.

## Rules

- Preserve original gameplay, update order, entity order, and data semantics.
- Use descriptive Rust names with verified mapping to development source
  and compressed-cart symbols.
- Port explicit behavior; no generic Lua interpreter or dynamic field system.
- Keep changes within Mario unless shared API lacks behavior source requires.
- Implement complete milestones and verify each before adding next feature.
- Keep source-reported glitches separate from port regressions. Source lists
  vine, blooper, spiny, and enemy spawning issues; fixes need separate scope.
- Preserve source attribution. Add MPL-2.0 headers to new project source files.

## 1. Establish source and reference

Record hashes of readable Lua, named game cart, minified cart, editor cart,
and PNG cart. Identify compression tools, versions, options, and input/output
relationships from available files or author build instructions. Do not infer
equivalence from matching version labels. Separate symbol renaming and
formatting from data packing, character conversion, and runtime decoding.
Reproduce author pipeline when available; otherwise record missing steps
and compare decoded tables and behavior before mixing source and assets.
Inventory game
functions, entity definitions, level offsets, object definitions, animation
tables, music, SFX, and memory writes. Replace old minified-name mapping with
small source-function-to-Rust mapping maintained during implementation.

Run verified runnable cart in PICO-8 when available. Capture title, world 1-1, jumping,
block hits, enemy interactions, death, and level exit. Record input frame
numbers and observable state for deterministic comparisons. If reference
runtime is unavailable, mark reference comparisons pending; source-derived
tests alone cannot establish gameplay parity.

Gate: development source inventoried; generated code/assets correspondence
checked; differences between source
variants documented; representative reference cases recorded or pending.

## 2. Replace asset pipeline, then retire old code

Mario uses source-defined asset/audio data for compression; conventional
P8 graphics, map, SFX, and music sections are not sufficient asset authority.
Trace source literals and tables through unpacking, memory writes, print
control sequences, and runtime changes to their final graphics/audio use.
Inventory each payload's origin, encoding, decoder, destination, and lifetime.
Treat conventional cart sections only as inputs where source actually uses
them. Do not reuse generic cart extraction assumptions from other ports.

Build one reproducible asset pipeline driven by `mario_readable.lua`;
cross-check output against corresponding generated cart.
Validate raw
bytes before translating PICO-8 character strings: Unicode glyph encodings
must not become accidental UTF-8 payload bytes. Compare decoded table
values between development source and shipped
cart. Preserve string escapes, embedded control bytes, signed addresses,
packed numeric values, and memory layout across tooling boundaries. Never
normalize encoding or rewrite binary-bearing strings without byte checks.
Extract all required tables,
not only graphics and partial level data. Verify PX9 decoding and `_init`
memory copies in source order. Prefer offline decoding for immutable data
when equivalent; retain runtime mutations game actually uses.
Validate reconstructed sprite/map data and audio banks after initialization,
then validate changes made during gameplay. Initial snapshots alone cannot
prove equivalence for data rewritten at runtime.

Checks: sprite packing, decompressed sprite remapping, flags after memory
copies, level offset bounds, all decoded maps, and spawn records. Produce
reviewable sprite and map previews. Compare generated output against source
and reference, not unchecked old binaries.

Once replacement data is verified, remove obsolete Mario Rust modules and
generated data through normal versioned edits. Git history preserves old
attempt. Remove obsolete extractors once replacement covers their roles.
Keep original carts and historical plan. Enable replacement module for
compilation/tests early; keep menu registration disabled until playable.

Gate: clean rebuild reproduces assets; every level decodes within bounds;
no guessed offsets, placeholder tables, or dependency on old port remains.

## 3. Build smallest working frame loop

Start with game state, level decoder, entity definitions, input, and rendering.
Add files only as responsibilities need separation. Reuse current GamePlugin
contract and shared frame clock where behavior matches required cadence.
Use fixed 60 Hz simulation; address 16 ms truncation explicitly rather than
silently running 62.5 Hz. Consume button edges per simulation frame and reset
timing on pause/resume.

Important: source `_update60` performs `update_game`, drawing, then
`run_timers`. `draw_game` changes title selection and starts gameplay;
`draw_infoscreen` also needs auditing. Move gameplay effects into explicit
once-per-frame phases at same source positions. Supren draw calls must be
repeatable and must not consume input, run timers, or mutate gameplay.
Audit renderer state separately so strip redraws preserve palette/camera.

Preserve fractional tile metadata: `build_level` stores block type as
`tile + fractbits`. A plain `u8` tile array loses behavior. Represent tile
identity and metadata explicitly. Audit zero versus nil, Lua truthiness,
one-based tables, floor division, signed shifts, and PICO-8 fixed-point
operations where source relies on them. Choose numeric representation from
those concrete uses; verify rounding-sensitive movement against reference.

Gate: title renders correctly; Mario/Luigi selection and start work;
repeated draws leave gameplay state unchanged; frame/input timing tested.

## 4. Complete world 1-1 vertical slice

Port player walking, running, jumping, gravity, terrain collision, camera,
ordered entity updates, spawn points, Goombas, block hits, coins, powerups,
damage, death/restart, HUD, scoring, and flagpole transition.

Preserve spawn/update/removal ordering. Derive entity, spawn, and map bounds
from decoded levels and gameplay requirements; overflow must be visible,
not silently discard entities. Avoid references invalidated by removal.

Gate: title through world 1-1 completion works. Frame-indexed input cases
cover jump arcs, walls, ceilings, block metadata, stomps, powerups, death,
and exit. Reference state/screens match at chosen checkpoints. Firmware
build reports session RAM and flash usage before broader port continues.

## 5. Add remaining gameplay by required dependency

1. Koopas, shells, fireballs, stars, Piranhas, pipes, checkpoints, subareas.
2. Moving platforms, springs, vines, and linked platform behavior.
3. Water movement, Cheeps, Bloopers, and underwater transitions.
4. Cannons, Bullet Bills, Lakitu, Spinies, Hammer Bros, and spawn frenzies.
5. Castle hazards, Bowser, axe/bridge sequence, ending, and second quest.

Each group gets representative level replay and focused interaction checks.
Inventory every source entity/function so nothing disappears behind apparent
completion. Verify all level entrances/exits, warp routes, and alternate
areas, including source's minus-world behavior.

Gate: all source gameplay paths covered; known source bugs documented;
no gameplay placeholders remain.

## 6. Audio, integration, and release checks

Inventory audio early in asset work. Add sound event plumbing with vertical
slice; complete music, SFX, channel behavior, and timer-driven changes using
shared audio engine. Decode source-defined audio payloads; do not assume
standard `__sfx__` / `__music__` sections contain complete playable banks.
Source writes music/SFX data through memory and print
control sequences; reproduce resulting data/events, not text rendering side
effects. Verify source's sped-up music path.

Register Mario through existing host macro only after playable gate.
Use existing pause/quit lifecycle and current score persistence conventions;
add no save slots or options absent from requirement. Check registry/storage
layout compatibility before adding persistent fields or changing game IDs.

Run `cargo xtask fmt`, `cargo xtask clippy`, `cargo xtask test`,
`cargo xtask check-licenses`, and `cargo xtask build-release` as applicable.
Games crate already participates in current xtask test implementation.
Verify host menu/render smoke tests, pause/resume, quit/reenter, audio,
render cadence, stack/RAM, and display performance on RP2350. Hardware
deployment follows explicit deployment authorization.

Gate: full level/transition checklist complete; relevant checks pass;
hardware observations and remaining reference gaps recorded accurately.

## First implementation task

Source inventory, verified decoder asset extraction, map previews, and old
implementation retirement completed. Title controls/rendering and map scene
implemented; reference PICO-8 screenshots still unavailable. Small-player land
movement and terrain collision in world 1-1 now implemented. Big-player controls
and powerup collection/growth now implemented and independently checked.
Spawn scheduling now matches 893 ordered original-Lua attempts across all 38
maps, including one-fixed-bit camera boundary probes. Actor creation gates and live world 1-1 activation now match source checks. Goomba movement, avoidance, palette/flip
animation, and block/fireball defeat now match 572 original-Lua checkpoints.
Player/Goomba stomps, star kills, shrink/invulnerability, pit/timeout death,
actor freeze rules, and death/info-screen timers now match 768 original-Lua
checkpoints across 24 cases. Checkpoint reloads/game-over restart now match
210 Lua checkpoints: all 38 checkpoint thresholds, 25 death exit maps, and
five full death cycles. Ground Koopa, shell combat/revival, and pipe plants now match 2,339 additional
Lua checkpoints. Finish flags, time bonus, fireworks, and next-world reload now match 4,151
source checkpoints. Live world 1-1 spawning/update order and coin-room return now match 1,800 integrated source
checkpoints. All 55 actor factory gates match 880 source cases. Pipe entry, all
51 destinations, small/big emergence, interstitials and minus-world routes match
5,151 source checkpoints. Koopa variants match 6,640 source checks. Six moving-platform types match 3,024 motion/carry checks.
Eleven live world 1-1/1-2 scripts match 8,108 source checkpoints, including
world 1-2 flag finish and world 1-3 reload. Next deliverable: world 1-3 live
checks and remaining scales/spring/platform controls, then swimming, remaining
NPCs, vines, castles and ending. Keep menu disabled until vertical slice
is playable. Large session construction needs in-place initialization before
embedded host integration.


## Current castle milestone

Worlds 1-1 through 1-4 now have live source checks. Firebars, Bowser movement,
jump/fire/hammer timers, fireball defeat, axe/bridge transition, and next-world
reload are implemented. Latest evidence: 17,964 live checkpoints, 8,100 seeded
Bowser/projectile frames, 1,591 passing game tests, 20 passing Python tests,
and 33 byte-reproducible assets. PICO-8 executable/hardware parity remains
unverified; menu remains disabled.

Next: scales and springs, then swimming/water enemies and remaining NPCs.
Finish vine/sky/maze/warp routes, castle messages/final ending/second quest,
title demo, source-packed audio playback, in-place firmware integration,
and hardware/memory/performance verification before declaring full 1:1 complete.


## RAM correction, 2026-09-30

Earlier RAM reservation was excessive, not evidence of completed memory parity.
Actor pool reserved 1,874 52-byte records (97,448 bytes). Explosion bound
incorrectly combined six frames of projectile births as simultaneous collision
targets. It also counted all item blocks as fire-power restoration opportunities.

Corrected bound limits projectile collisions to simultaneous fireballs and
uses generated maximum of four mushroom/flower blocks per composed map,
separate from eight total item blocks. Pool now reserves 1,250 records
(65,000 bytes). Audio queues shrink with projectile bound. Host MarioLive
size falls from 127,656 to 93,096 bytes; ActiveGame limit falls to 96 KiB.
Release firmware RAM falls from 472.76 to 439.02 KiB. Release build and
1,608 game tests pass; 43 generated files reproduce (Rust formatting ignored).

Memory work remains: 552 debris records still use loose one-break-per-frame
bound, and independent maxima across map populations remain conservative.
Do not call current reservation minimal or memory parity complete. Gameplay
checkpoint coverage does not prove pool bounds for every reachable input.


## Lossless RAM packing after transmitter play, 2026-09-30

User reports Mario runs on transmitter. No complete playthrough inferred.
Further memory pass keeps gameplay update order and exact fixed-point values:

- Actor records: 52 to 44 bytes. Four-bit xv/yv/group/HP fields and eight-value
  gravity table preserve all source bits. Asset builder and setters reject
  unsupported values; gravity shares existing boolean state byte.
- Level cells: 13,440 to 6,720 bytes. Byte codes index sorted immutable tile
  dictionary in flash; dictionary includes every source decoder write, even
  overwritten cells, runtime vine/bump mutations, and whirlpool collision family.
- Fireball bump collisions: nine to six. Distinct cells, fixed X, projected
  bump Y offset [-5,2], and 4x4 versus 8x8 collision geometry bound overlaps
  to two columns by three rows. Lifecycle/tile-lock and phase-skew tests added.
- Actor capacity: 1,250 to 1,196; 52,624 bytes total at 44 bytes per record.
- Separate sound/track/stop traces compile only in oracle tests. Firmware
  retains ordered audio command queue; playback behavior stays unchanged.
- ActiveGame regression limit: 96 to 72 KiB, including host test trace queues.

Final release RAM: 439.02 to 418.19 KiB, saving 20.83 KiB; 93.81 KiB free.
Release build, clippy, license check, 1,611 game tests, and 20 Python tests pass.
All 43 generated files reproduce (Rust formatting ignored). No firmware flashed.

Largest remaining reservation: 552 debris records (24,288 bytes). Source-valid
player hit cadence and per-map overlap bounds still need auditing before reducing
capacity. Do not shrink pool solely from observed playthrough peaks.


## Actor metadata and catchup audio packing, 2026-09-30

Release RAM falls from 418.19 to 409.85 KiB, saving another 8.34 KiB.
Free RAM: 102.15 KiB. Actor records shrink from 44 to 40 bytes without changing
actor capacity, captured update order, collision logic, or numeric precision.

One u32 stores eleven exact flag bits, ten countdown bits (offset by two to
retain source's -2 shell sentinel), five width bits, two layer bits, and two
Bowser upper-sprite states. Builder validates source definition ranges; setters
reject unsupported values rather than truncating. Source comparisons caught
and prevented loss of negative countdown sentinel during implementation.

Catchup audio queue stores one-byte command codes instead of three-byte enum
values, retaining original capacity and order. All 95 source command combinations
round-trip without collisions. Four-frame catchup test matches individual frame
audio delivery and rendered pixels over 800 gameplay frames. Test timestamps
use ceiling division so each single update advances exactly one frame and each
catchup batch stays within existing four-frame limit.

ActiveGame host-test size is 64,088 bytes, including oracle trace queues.
Regression limit tightens from 72 to 64 KiB. Final validation: release build,
clippy, license check, 1,614 game tests, 20 Python tests, and reproduction of all
43 generated files pass (Rust formatting ignored). Updated UF2 ready; not flashed.

Debris still reserves 552 actors, now 22,080 bytes. Ordinary jump timing alone
cannot prove lower capacity because swimming and enemy collisions also affect
upward velocity. Further capacity reduction requires source-valid reachability
bounds; compact debris storage must preserve mixed entity order and source's
last-target reference through finish transitions.


## Compact debris with ordered entity storage, 2026-09-30

Release RAM falls from 409.85 to 401.41 KiB, saving 8.44 KiB; free RAM is
110.59 KiB. Debris records now store only four exact Q16 position/velocity
words plus age and spawn attributes: 20 bytes instead of 40. Other source
properties derive from unchanged actor definition 45. Conversion asserts full
Actor equality so unsupported mutable state fails instead of disappearing.

ActorStore separates 552 compact shards from 644 ordinary actors (existing
non-debris bound) and retains shared 1,196-entry u16 index list. All source
indexing, captured update counts, reverse draw order, and last-target references
use that list. Stable pool compaction preserves mixed order. Scale partner
writes use copy/update/set, preserving original behavior even if source's
index arithmetic reaches a shard. Actor capacity failure remains explicit.
NPC-only mutable passes skip debris; their branches affect only matching NPC IDs.

Host ActorStore occupies 39,216 bytes; MarioLive occupies 55,448 bytes
(54.15 KiB). Host ActiveGame is 57,088 bytes, now larger than Mario; regression
limit returns to original 57 KiB budget. Embedded sizes differ from host sizes.

Final checks: release build, clippy, license check, and 1,617 game tests pass.
New tests compare mixed pool operations against flat Actor list over 500 cycles,
check independent pool rejection without corrupting order, and verify rejection
of unrepresented shard state. Existing source checkpoints, 552-shard stress
bound, cached rendering, in-place poisoned initialization, and catchup audio tests
pass. No Mario initialization frame exceeds 8 KiB in release stack report;
largest frame is existing SD/audio task at 24,704 bytes. No firmware flashed.

## Compact explosion storage, 2026-09-30

Explosion actor 41 now uses 24 bytes instead of 40. Record retains exact Q16
positions and velocities, age, spawn attributes, countdown, sprite, and state.
Remaining properties derive from original definition. Packing asserts complete
Actor equality; unsupported state cannot silently disappear.

Dedicated pool holds existing 288-projectile-explosion reservation. Ordinary
pool retains other 356 slots, including enemy explosion allowance; explosions
can use ordinary slots when compact pool fills. Shared ordered list and total
1,196 actor capacity remain unchanged. Stable compaction preserves representation
and source ordering, including overflow explosions stored as ordinary actors.

Host MarioLive falls from 55,448 to 50,848 bytes (49.66 KiB), saving 4,600 bytes.
Firmware RAM falls from 401.41 to 398.81 KiB, freeing 113.19 KiB. Shared largest
game storage limits system-wide benefit: native ActiveGame remains 57,088 bytes,
with PicoCheckmateLive at 57,080 bytes. Native Mario is smaller than Checkmate,
HotWax, and FissureBlade. Embedded sizes differ; release linker RAM is measured.

All 1,619 game tests, release build, clippy, format, and license checks pass.
Added flat-list comparison with explosions, overflow/compaction/order checks,
24-byte size assertion, and rejection of unrepresented state. Gameplay source
traces remain passing. Firmware rebuilt; no firmware flashed.
