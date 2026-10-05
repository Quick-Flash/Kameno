# Source audit — first milestone

Run `python3 FOSS-games-source/todo/pico8-mario/audit_source.py` from repo root.
`SOURCE_AUDIT.json` records input hashes, function lists, and payload comparisons.
Audit preserves literal whitespace and escapes. `source_bytes.py` now
decodes known PICO-8 glyphs and Lua byte escapes strictly; unknown input
fails. It does not execute Lua. Verified assets now replace old runtime data.

Both inputs are valid UTF-8. Function declaration lists match. Level offsets
(`dx`) and entity-definition literals (`dq`) match exactly. Object definitions
(`dg`), spawn patterns (`id`), music (`d_`), and SFX (`tq`) contain differences.
Readable source contains mojibake sequences. Reversing mixed Latin-1 and
Windows-1252 character decoding once reconciles spawn patterns with generated
and named source. Object definitions and some audio still differ. Named
source contains literal tabs at many positions where readable/generated
source contains spaces. Do not convert those spaces back to tabs by guessing.
This establishes input differences, not author tooling history.

After strict decoding, all 18 named-cart SFX are exactly 68 bytes, matching
one complete PICO-8 SFX memory record. Readable SFX 10 is 74 bytes; SFX 17 and
18 are 83 bytes each. Generated counterparts are 86, 113, and 113 bytes.
Several music banks/pattern lists also differ in length. Primary readable
source remains logic reference. `PAYLOAD_RESTORATIONS.json` records nine
explicit corrections with input/output hashes and 65 byte edits.
`restore_payloads.py` applies only those corrections and fails on new input
or unrecorded differences. Original Lua remains unchanged. Restored audio
contains complete 68-byte SFX and four-byte music pattern records.

Character mapping reference:
[Shrinko8 source](https://github.com/thisismypassport/shrinko8/blob/main/pico_defs.py).
Memory layout reference:
[PICO-8 manual](https://www.lexaloffle.com/dl/docs/pico-8_manual.html).

Source paths to trace next:

| Payload | Consumer | Role |
| --- | --- | --- |
| `dg` | `dc`, `ord` | Object header and four-character definitions |
| `dx` | `dc` | Level nibble offsets |
| `dq` | `s` | Entity behavior functions and property defaults |
| `id` | `tp` | Spawn pattern IDs and coordinate pairs |
| `d_` | `nf` | Alternating music data and pattern strings |
| `tq` | `f` | SFX strings written into selected sound channel slots |

`_init` additionally copies cart memory, constructs `el` from addresses
8192 through 12501, runs `dh` for map/sprite reconstruction, and copies flags.
Readable Lua alone does not supply those initial memory bytes in an obvious
standard cartridge section. `cart_memory.py` now verifies every initial byte
from 0x2000 through 0x42ff between named text cart and PNG, including packed
data stored in music/SFX sections. It follows initialization copy/decode order
and reconstructs 109x14 lookup tiles, 128x128 graphics, flags copied from
0x4200, and 8,620 level nibbles. `MEMORY_AUDIT.json` records hashes.
Background mappings, level offsets, and spawn patterns match readable source.
Original author build-tool history and whole-game runtime parity remain
unverified; validated level/data correspondence does not establish them.

Generate isolated artifacts and previews:

```sh
PYTHONDONTWRITEBYTECODE=1 python3 FOSS-games-source/todo/pico8-mario/cart_memory.py --output /tmp/supren-mario-assets
PYTHONDONTWRITEBYTECODE=1 python3 FOSS-games-source/todo/pico8-mario/level_audit.py --output /tmp/mario-level-audit.json --preview /tmp/supren-mario-assets/world-1-1.png
PYTHONDONTWRITEBYTECODE=1 python3 FOSS-games-source/todo/pico8-mario/verify_level_lua.py
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s FOSS-games-source/todo/pico8-mario -p 'test_*.py' -v
PYTHONDONTWRITEBYTECODE=1 python3 FOSS-games-source/todo/pico8-mario/build_assets.py --output supren/crates/games/src/mario
cargo xtask fmt
```

Decoder rejects truncated streams, invalid dimensions/symbols, and invalid
symbol indices. Old decoder clamps indices and silently reads missing bits
as zero; those behaviors cannot validate corrupted inputs. Preview shows
reconstructed Mario sprites. Level audit also produces complete world 1-1
terrain preview, without entities or gameplay. Old runtime graphics and flags
differed because extraction saved pre-initialization cart memory; replaced.

Old extractors and obsolete generated outputs retired. Asset builder verifies
81 cases against original named-source decoder executed in local host Lua,
then generates Rust data and reference fingerprints. Rust tests compare every
decoded map and ordered spawn list against those references. Host Lua check
converts glyph strings, floor division, and compound assignment syntax only;
it is independent decoder execution, not a PICO-8 runtime.

All 43 records decode; all 38 maps compose with repeated backgrounds.
Verified bounds: 480 stored columns, 14 rows, 37 spawn points per map.
Maximum total entities described by one map is 81; this is not simultaneous
live-entity capacity. Tile storage preserves block metadata in low four bits.
Rust rejects invalid lookups and capacity overflow instead of truncating.

Custom font at source's `!5700` write matches both source variants exactly:
744 bytes, ASCII glyphs starting at character 32. Asset builder also reads
normal level mapping and initial timers from development source. Rendering
uses original font and composed draw/display palettes. HUD/title whitespace
in readable source differs from named cart, so explicit positions reproduce
named layout rather than executing damaged text spacing.

Small/big-player land movement uses signed 16.16 coordinates/velocities. Decimal
literals round to nearest representable value; multiplication shifts signed
64-bit products by 16. Tile probes use floor division, including negative
coordinates. `sgn(0)` returns 1. Spawn's `grnd=0` is truthy in Lua and therefore
initializes Rust grounded state to true. Initial X/Y tables come from readable
source and are checked against named source. Numeric rules follow
[PICO-8 manual](https://www.lexaloffle.com/dl/docs/pico-8_manual.html);
product/division behavior also checked against
[z8lua fixed-point implementation](https://github.com/samhocevar/z8lua/blob/zepto8/fix32.h).

| Readable symbol | Named source | Rust phase |
| --- | --- | --- |
| `ia` | `player` | `Player::step`, small/big-player land controls/animation |
| `d1` | `_gravity` | gravity before terrain collision |
| `t0` | `_mapcol` | `Player::collide`, ordered center/left/right probes |
| `tg` | `update_entities` | position update after collision |
| `tu` | `update_game` | `Player::scroll`, forward camera and player clamp |
| `nl` | `init_level` | generated start-position tables and level reset |

`player_reference.py` executes named `player`, `_gravity`, and `_mapcol` in
host Lua. Nine 120-frame input cases produce 81 checkpoints checked by Rust:
walking, running, short/held jump, reversal/friction, big movement, crouch
sliding, and crouched jumps. Animation tables match readable source exactly.
Enemy collision, block
effects, audio, pipes/vines, and transition calls are explicitly stubbed.
Host Lua arithmetic is floating-point: positions/velocities allow 1/16 pixel
drift, while grounded state, facing, and animation must match exactly.
This validates selected source branches, not full PICO-8 runtime parity.
`build_assets.py` regenerates these checkpoints alongside binary assets.

Block/coin phase maps readable `fi` to head hits, `d3` to coin rewards, `t8`
to bouncing/restoring blocks, `iz` to coin popups, `im` to floating numbers,
and `f0` to multi-coin timer. Map changes occur inside each player collision
probe, preserving coin removal and temporary fractional-only block cells.
Coin rewards add 200 raw score bits; source `v >> 16` stores points in
fractional bits and `tostr(score, 2)` displays those bits as unsigned integer.
Coin rewards pass `0` to suppress floating score creation: Lua zero is truthy.

Source entity count is captured before player updates. New block/coin/item
actors start updating next frame; removal follows whole update loop. Block
sprite stays zero on hit frame and takes `v1` next frame. Countdown 9 restores
block on ninth update. Multi-coin timer rewrites sprite 3 to `6.6875` while
alive. Item countdown 935 changes layer/movement when it reaches 900. Star
sets bounce velocity rather than jumping immediately on emergence.

Definitions for nine block-spawned actors come from readable `dq` and match
named definitions exactly. All composed maps contain at most eight persistent
item/timer blocks. Small-player phase capacity is therefore 9 bumps + 24 coins
+ 48 floating numbers + 8 persistent actors = 89. Overflow returns explicit
error. Enemy/debris phases need their own bounds before sharing storage.

`block_reference.py` executes original `_hitblock`, `_getcoin`, actor functions,
and complete `update_entities` in host Lua. Fourteen cases cover bricks, coin
blocks, mushroom/star/life/vine blocks, multi-coin timer, coin above brick,
and mushroom/flower selection at release time, including hp change after
head hit. Powered brick cases cover big/fire players, four shards, removal,
50-point reward without popup, ordered sounds, and coin above broken brick.
224 checkpoints compare map cells, counters, actor ordering, positions,
velocities, sprites, countdowns, layers, age, and ordered SFX channel commands.
Enemy collisions and audio playback are stubbed; position/velocity tolerance
is 1/16 pixel because host Lua uses doubles. Packed score is reported in raw
points. Builder regenerates checkpoint files. Actor drawing uses source
layer/reverse order, and draw_game clears four top/bottom screen rows.

Readable `t8` color literal contains expanded whitespace inside quotes.
Explicit block color table uses named-source layout, like earlier HUD text
layout restoration; original source is unchanged. Enemy interactions and
audio playback remain unfinished. SFX commands are retained
per frame for future audio integration, not played yet.

Powerup phase maps `tn` to ordered predicted-overlap checks, `p` to floating
scores/life/packed score rewards, `m` to growth timer, `nd` to star timer, and
`ty` to end-frame countdowns. `d7` player palette samples timer values before
countdowns. Mushroom/flower collection shifts small player's center up four
pixels and writes height 16 before terrain probes. Growth freezes player and
ordinary actors for 60 frames including collection frame; floaty actor 43
continues updating. World timer and animation clock pause; star/global timers
continue. Mushroom/flower sounds play even when hp already sufficient.
1up has zero score but creates popup; star lasts 720 frames and restores level
track at timer 1. Logical music IDs and ordered SFX are recorded; packed audio
playback and tempo changes still need integration.

Source chooses animation table before overlap changes hp. Simultaneous mushroom
then flower can reach hp 3 while retaining small sprite through pause; reverse
order only reaches hp 2. Preserve both outcomes. Bump actor 16 uses source flag
64 and checks powerups before block function; launches with dy=-2 and reverses
dx when signs match, including positive zero sign. Floaty score strings draw
across width 16; player sprite strings draw vertically across width 6.

`powerup_reference.py` executes original player, `_entcol`, `_mapcol`, actor
functions, `update_entities`, `run_timers`, and player palette selection in
host Lua. Fourteen scripted placements give 266 checkpoints, including exact
horizontal edge exclusion, one fixed-point unit inside edge, predicted vertical
overlap, simultaneous pickup order, frozen actors, popup motion, star expiry,
and block/powerup collision. Palette comparisons draw RGB565 color swatches;
movement tolerance remains 1/16 pixel. Full/strip redraw matches during growth
and star flashing, including two-part score popups.

Lua harness ALL/DEL permits deletion during iteration, following
[manual DEL example](https://www.lexaloffle.com/dl/docs/pico-8_manual.html#DEL).
Consumed items are removed after captured-count update, so eight collectible
items can coexist temporarily with eight new popups. Powerup-phase actor capacity
adds eight slots to small-player bound: 97. Growth blocks new head hits, so
extending lifetimes does not increase concurrent bump/coin bound. Enemy phase
needs additional bounds; current debris/fireball bounds appear below.

Powered brick phase preserves readable `fi` behavior: invisible bump restores
zero, then four actor-45 shards spawn at source offsets/velocities. Source `p(1,0)`
adds 50 packed score bits without popup. Sounds follow source order (7/channel 0,
7/channel 1, 18/channel 0), with coin rewards inserted before shards when needed.
Actor `iq` supplies level-specific debris colors. Shards use ordinary gravity,
ignore terrain, stop horizontal movement at y>=128, and disappear beyond y=255.

Fire controls in `ia` require hp 3, button-5 edge, previous `i8` count below 3,
and no crouch. Vine controls remain pending. Source facing chooses x offset
and dx before movement. Actor 33 waits one captured-count frame, caps dy at 1.6,
and bounces at -1.15 using previous grounded state. `nm` chooses world-clock
sprite and increments cached count even if cdt is already zero. Firing changes
animation table for eight global frames, including airborne frames and growth
pauses. Terrain wall probes can spawn multiple actor-41 explosions; store each
probe's position in order. `t6` selects explosion sprite using its own age.
Entity overlap includes other fireballs and bump actors, even those already
marked for removal. Generic bump/enemy defeat branches remain pending.

`fireball_reference.py` reuses original-Lua runtime from powerup oracle and
adds 13 scripted cases (312 checkpoints): right/left firing, non-fire form,
crouch, repeated shots, cached-count gate/expiry delay, jump/firing order,
growth freeze, right/left wall probes, lifetime, camera pruning, moving/facing
changes, and fireball-to-fireball collisions. All current actor definitions
and optional bounce values come from readable `dq` and match named source.
Builder reproduces ten binary/reference files byte-for-byte.

Pool expands from 97 to 1,013 slots for current phase: prior bound plus four
shards per head hit for 138 active updates, four cached-count projectiles,
and explosion space for four projectiles contacting three wall probes, nine
bumps, and three other projectiles across five updates/birth/removal. Slowest
legal shard (y=2, dy=-2.4) exits after 136 fixed-point active updates; bound
includes birth and removal margin. Stress repeats one brick break per active
frame, including growth pause; no overflow, shards remain within lifetime bound.
Growth freezes shards but also prevents new head hits. Enemy/damage phase must
revisit count limits, especially cached-count reset during growth with existing
projectiles. Current bound does not establish capacity for all source enemies.

Host debug DWARF reports `MarioGame` 62,768 bytes, `Blocks` 48,848 bytes, and
`Actor` 48 bytes. In-place construction remains required before embedded
registration; host layout is not ARM stack/RAM verification. Debris/fireball
full-frame rendering matches strip redraw. Original compressed audio payloads
are untouched; new sound commands await playback integration.

Spawn scheduling now uses 48 packed patterns from restored readable `id`,
byte-verified against named `entity_obs`. Offsets remain unsigned source bytes;
groups retain origin center, velocities, and member index. Scheduler matches
893 ordered Lua attempts at 541 event checkpoints across 38 composed maps.
Camera sweeps test integer boundaries plus/minus one fixed-point bit, repeated
positions, and return to origin. Source type-9 near-camera exception and castle
384-pixel range remain exact. Attempt counts persist even when later actor
creation rejects a member. Maximum 81 attempts derives from complete-map groups;
this does not bound simultaneous live actors. Builder now emits eleven assets.
Scheduler remains separate from live game until actor creation gates and enemy
interactions are implemented; no unsupported entity is silently substituted.

Goomba phase now implements source spawn speed scaling (normal 0.25 px/frame),
gravity/map collision, approach-only overlap avoidance, level palettes, and
eight-frame X-flip animation. Block/fireball defeat clears flags immediately,
sets Y flip and falling motion, and keeps Goomba function active. Water defeat
uses dy=-0.25, gravity=0.2, countdown=500; ordinary defeat uses dy=-1, gravity=1,
countdown=99. Source-ordered score, explosion, and sound calls remain observable.
Independent host Lua comparison covers 572 checkpoints across 26 cases: all
12 palettes, both walls, falling, approaching/receding enemies, strict overlap
edges and one-bit interior, growth freeze, normal/quest movement speed,
block/water defeat, projectile-first/enemy-first update order, and pruning.
Actor definitions now include Goomba from readable `dq`; builder emits twelve
assets. Actor pool adds 81 possible map attempts plus score/explosion each,
for 1,256 slots in this phase. Sound pool reserves two calls per defeated
Goomba. This does not establish capacity for remaining enemies or player
damage/regrowth. Bump-to-other-flag-64 generic defeat remains pending.
Rendering uses actor X/Y flips and remains deterministic across strip redraws.
Live Goomba activation awaits player stomps/damage/death; menu remains disabled.
Latest host DWARF sizes: `MarioGame` 79,784 bytes, `Blocks` 65,864 bytes,
`Actor` 52 bytes. These supersede preceding phase sizes; embedded layout and
in-place session construction remain unverified. Release build passes with
2.00 MB flash (24.97%) and 394.02 KB RAM (76.96%), excluding Mario registration.
All twelve generated assets reproduce byte-for-byte in separate staging output.

Player/Goomba combat now matches 768 independent Lua checkpoints across 24
cases. Stomps use strict source height/predicted-velocity overlap, bounce -1.5,
floor enemy X, flatten sprite 123 for 48 updates, and score via stomp chain.
Ground contact resets chain; chain index 12 grants life. Star defeat clears
enemy damage flags immediately. Damage takes fire form directly to small,
keeps pre-collision animation table, sets height 8/hit timer 60, and freezes
player hit timer during 60-frame shrink. Global hurt timer 48 keeps running,
with source SFX 4 at timer residues 15. Crouch overrides invisible hit sprites.
Powerup/enemy order remains one captured collision loop, including multiple
kill calls after first death; source can reduce lives below zero when enemies
overlap. Track queue now reserves all 81 death calls plus eight pickups/two
global tracks. Stress verifies repeated deaths and frozen enemies.

Death sets sprite 117 on following player update, dy=-2, gravity=0.6; enemy
death freezes other actors, while pit/timeout death keeps them updating.
World timer pauses during death transition. Death transition is 400 frames
with 150-frame life screen, or 600 with 350-frame game-over screen. Music 7
is recorded at game-over timer 350. Draw snapshots precede global countdown.
Combat references stop at frame 349; separate reload/cycle references below
cover transition completion.
Shrink, invulnerability, and game-over rendering agree across strip redraws.

Death comparison exposed Lua harness ID mismatch: source player spawns with
string ID "1", other actors with numeric IDs. Numeric player IDs made source
prune remove player after Y>255. Harness now preserves string player ID and
normalizes helper comparisons; combat harness asserts player remains in list.
All preceding twelve generated assets remain byte-identical after correction.
Builder now reproduces thirteen assets, including combat reference.

Damage/regrowth requires larger projectile bound: growth clears cached count
while existing projectiles freeze. Four baseline shots plus at most eight map
items gives twelve shots. Across six active explosion updates, count twelve
existing shots, six active-frame births, and eight possible freeze-entry births;
26 unique projectiles bound wall/bump/projectile explosion events. Pool now
reserves 1,866 actors, 462 sounds, and 91 logical track calls. This bound covers
current Goomba/item/debris/projectile phase, not remaining enemies, transitions,
or live spawn integration. Latest host sizes: MarioGame 112,024 bytes, Blocks
98,104 bytes, Actor 52 bytes. These supersede preceding phase sizes; embedded
layout/session RAM and in-place construction remain unverified.

Checkpoint reloads and game-over restart match 210 additional original-Lua
checkpoints. Direct resets cover below/at/above thresholds for all 38 maps,
25 death exit maps, and restart. Five complete death cycles verify 400/600-frame
transitions, restored terrain, retained death sprite/grounded/hit state,
negative lives, preserved top score, source-ordered music, and music(-1) on
restart. Reload resets actors, time, checkpoint position, camera, growth,
star/fire timers, and info screen; source hurt timer and stomp chain persist.
Water case covers dead motion/reload only; living swimming remains unimplemented.
Builder now reproduces fifteen binary/reference assets. All 1,577 game tests,
clippy, licenses, and release build pass after this phase.

Next: world 1-1 Koopa/piranha/flags and source-ordered live spawn activation. Title demo and
whole-game reference screenshots, original author build instructions, audio
playback parity, and hardware performance remain pending. Mario code compiles
and is host-tested; menu registration remains disabled until playable.


World 1-1 enemy extension: ground Koopa (entity 3) and pipe plant (entity 12)
now match 2,339 source checkpoints: 728 Koopa movement/shell/revival, 651 plant
cycle/proximity/freeze/defeat, and 960 player collision cases. Source shell
stomps stop walking Koopas without increasing Goomba chain; stationary kicks
and shell stomps preserve score/sound order. Fast shells defeat flag-2 enemies
with their own chain. Revival starts at age 420 and uses quest speed/direction.
Plants remain invisible in world 1, reject emergence within 13 pixels, clamp
position before moving, and retain their function after water defeat. Land
plant defeat removes immediately. Actor sprite grid now places second sprite
above bottom sprite for narrow actors and includes source height//15 offset.

Plant oracle exposed two host arithmetic gaps. PICO-8 max(x) supplies zero
for omitted second operand; shared harness now does likewise with assertions.
Water plant gravity multiply is quantized to 16.16 before original source
floor-division branches; ordinary doubles crossed one branch one frame early.
Other arithmetic remains host Lua double precision. These comparisons do not
replace true PICO-8 runtime validation. MAX shorthand reference:
https://www.lexaloffle.com/bbs/?pid=125167

All 1,580 game tests and clippy pass. Eighteen assets reproduce byte-for-byte.
Finish flags/live spawning remain next; menu stays disabled.


Flag finish flow now matches 4,151 original-Lua checkpoints across twelve
complete cycles: six score bands with inclusive boundary probes, small/big/fire
forms, fractional times, one/three/six fireworks, and next-world reload. Source
flags are now full 16.16 values; .25 preserves finish actors during enemy clear.
Pole/castle flags, score actor, fireworks, climb/turn/walk/hide sprites, score,
time bonus, music stop, sounds/tracks, camera, info screen, and reload order
match. Finish advances world at remaining timer 150, reloads at 1, preserves
form/sprite/grounded state, and resets transition elapsed time.

Source quirk: named lvltime calls addscore(1,x), readable calls p(1,f5); neither
suppression variable is assigned. Thus time bonus creates invisible point-1
floaty after clear_entities. Its origin follows final player collision target,
including moved floaty from previous frame even after removal. Port snapshots
that target before clear and emits source birth/score/sound order. Fireworks
use eight-update sprite phases rather than projectile explosion's two.

Actor pool includes flag score, six fireworks, and one post-clear time-bonus
actor. Source bound now 1,874 actors. All 1,581 game tests pass. Mario remains
unregistered; live world spawning is next.


Live world 1-1 scheduler now runs before captured-count entity update. Fresh
actors update on birth frame; map reload resets spawn counts. Ground Koopa
factory rejects world 2-3 source gate; unknown actor IDs return explicit errors.
Plant center comes from spawn-point center rather than actor Y. Six integrated
input scripts match 1,545 source checkpoints: running, jumping, powered
bricks/fire, live Goomba/Koopa/plant/flag births, repeated deaths/checkpoints,
game-over reset, and small/fire-form flag completion. Separate scripted death
oracles intentionally clear spawn points because their Lua omits spawning.

Integrated oracle quantizes numeric strings, player velocity arithmetic and
gravity to 16.16, plus map collision edge literal. This prevents ordinary Lua
doubles making walking-animation threshold 3/abs(dx) cross early at dx=1.
Original source routines and update order remain intact; other arithmetic uses
doubles and coordinate tolerance stays 1/16 pixel. Fast shell wall contacts now
emit source bump sounds; two additional shell references raise Koopa total to
784. Direct pipe/subarea traversal, other enemy IDs, title demo, swimming,
castle/ending paths, playback, session construction/integration, and true
PICO-8/hardware comparison remain incomplete.

All 1,582 game tests, clippy, licenses, and release build pass. Twenty assets
reproduce byte-for-byte. Latest host sizes: MarioGame 120,040 bytes, Blocks
106,080 bytes, Actor 56 bytes; current registered GamesHost 58,504 bytes.
Release RAM 394.02 KB (76.96%), flash 2.00 MB (24.96%); Mario remains excluded
from registration, so these do not establish integrated RAM or stack safety.

## Spawn gates and pipe transitions

Factory checks cover all 55 source definitions across quest on/off, levels 1, 7,
19 and 32, and both fractional single-spawn states: 880 original-Lua cases.
Allowed, unimplemented actor types still return explicit errors. Pipe table
contains 51 routes across 32 levels; destination columns use u16 because source
includes columns 259 and 266. Source/named route text must match during generation.

Original update/player/pipe functions produce 5,151 checks across 108 cases:
all destinations in small/big form, vertical entry, horizontal coin-room exit,
world 1-2 automatic interstitial, minus-world entry and return. NPC spawning
is disabled only in this isolated fixture. Integrated world 1-1 fixture now
includes live coin-room trip: eight collected coins, preserved timer, and
return to original map. Seven scripts produce 1,800 integrated checkpoints.

Pipe transitions preserve hidden player layer, entry limits, reload ordering,
source timer and animation retention. Multiple assignment `aframe,pipetimer,p.grnd=2,0`
sets grounded to nil. Later `dest` test reads global nil, since destination
variable is local only inside timer-80 branch. Both source quirks retained.
World HUD now shows actual level suffix; interstitial hides time.

`cargo xtask test` passes 1,584 game tests. All 20 asset Python tests pass.
PICO-8 runtime/hardware comparisons, playable menu registration, live swimming,
remaining NPCs/platforms/vines/castles/ending and audio playback remain pending.

Pipe milestone also passes `cargo xtask fmt`, `clippy`, `check-licenses`, and
`build-release`. All 22 generated binary/reference assets reproduce byte-for-byte.
Host `MarioGame` is 120,080 bytes, `Blocks` 106,088 bytes and `Actor` 56 bytes.
Release reports RAM 394.02 KB (76.96%) and flash 1.99 MB (24.88%); Mario remains
unregistered, so these firmware numbers exclude Mario session RAM.

## Koopa variants

Red walkers, red flying source definition, green flying/hopping Koopas and Buzzy
Beetles now use original shell routine. Five variants match 1,840 motion
checkpoints plus 4,800 player combat checkpoints. Cases include ledge turns,
walls, wings, shell stops/kicks/revival, quest speed, stars, powered collisions
and fire immunity. Source's malformed ID 5 definition is retained: height 0,
layer -1, initial dy 6, countdown -2 and no bounce field. Negative draw layer
requires signed layer storage. Wings retain source animation/order.

Original defeat routine chooses shell sprite from attacker ID rather than
defeated actor ID; this quirk is preserved. Castle levels 16, 28 and 32 now
retain source's horizontal-pruning exceptions. `cargo xtask test` passes
1,586 game tests. Platform, swimming, remaining NPCs/vines/castles/ending,
audio playback and embedded session integration remain pending.

## Moving platforms and world 1-2

Horizontal/vertical oscillation, wrapping elevators, sinking platforms, and
contact-activated horizontal platforms match 1,548 motion checkpoints. Actor
width follows source's 24/16-pixel selection by level type, number and quest.
Player carry follows source collision order, including contact-activated dx
change before player position update. Ride/jump/departure checks across small
and big forms match 1,476 additional checkpoints. Scales (ID 28) remain pending.

Eleven live world scripts now match 8,108 source checkpoints. New scripts cover
world 1-2 automatic entry, deaths/game-over, active plants, red Koopas, both
elevator directions, underground exit, outside flag bonus/fireworks and
world 1-3 reload. Actor spawning remains active in these integrated scripts.

`cargo xtask test` passes 1,588 game tests. Host Actor grows to 60 bytes for
mutable source width/load state; MarioGame is 127,584 bytes. Firmware session
registration remains disabled; released build RAM excludes Mario state.

## World 1-3 live checks

Fifteen live scripts now pass 14,546 checkpoints across worlds 1-1, 1-2 and
1-3. Added scripts cover red walkers, malformed ID 5 source actor, both
oscillating platform types, deaths/game-over and world 1-3 flag completion
through world 1-4 reload. Lua factory now carries all 55 original definitions
before spawn gates; unknown active routines fail explicitly, while gated
actors can be skipped by original factory. World 1-3 cannon frenzy is correctly
skipped below level 19 outside quest mode.

Platform milestone passed fmt/clippy/licenses/release and all 20 Python tests;
30 generated assets reproduce byte-for-byte. Release RAM remains 394.02 KB
(76.96%) with Mario unregistered. Scales, springs, castle hazards/Bowser/ending,
swimming, remaining NPCs, vines, title demo, audio playback and session
integration remain pending.


## Firebars and castle/Bowser milestone

Rotating firebars 34–38 match 3,450 motion snapshots and 960 combat checks.
Spawn center, group radius, and direction remain separate from current position.

Eighteen live scripts now match 17,964 checkpoints. Castle script includes live
firebars, Bowser, death/reload, and source camera lock. Two isolated axe scripts
cover both boss-alive and boss-defeated routes through next-world reload.
Bridge tiles are checked by a rolling hash of affected map rows. These isolated
scripts intentionally clear map spawn points to isolate transition behavior.

Bowser and projectile definitions 31/39/40 bring supported actor definitions
to 38. Nine scripted runs match 8,100 source frames, including RNG state,
movement/jumps, fire breath, late-world hammers, bridge fall, and five-fireball
defeat. Host Lua oracle uses explicit PICO-8 RNG lo=0/hi=1; this does not claim
original PICO-8 default seeding parity. Arithmetic remains the documented
partially quantized host Lua approximation. Four-sprite Bowser rendering and
source defeated-form draw mutations are applied without mutating strip draws.

`cargo xtask test` passes 1,591 game tests; 20 Python tests pass; all 33 generated
assets reproduce byte-for-byte. fmt/clippy/license checks pass. Embedded session
remains disabled. Ending/second quest and castle text still remain; scales,
springs, swimming, remaining enemies, vine/sky routes, maze/warp behavior,
title demo, packed audio playback, and firmware/hardware checks remain pending.

Castle milestone release build passes: flash 2.00 MB (24.94%), RAM 394.02 KB (76.96%). RAM excludes unregistered Mario session.


## Scales and springs

All platform types 23–29 and spring 30 now implemented. Source player movement
finishes before NPC spring compression/bounce alters player velocity. Scale
partners use actual source list adjacency and group index; loaded/platform
motion order, damping, breakaway gravity, score popup, and rope draw positions
are preserved. Motion/contact fixtures cover 64 scripts and 1,965 checkpoints,
including 242 spring checks and 247 paired-scale checks with 494 rope/score
snapshots. `cargo xtask test` passes 1,591 game tests; fmt/clippy/licenses pass;
all 33 generated assets reproduce byte-for-byte. Forty actor definitions now
supported. Host DWARF reports MarioGame 172,600 bytes and Mario Actor 84 bytes.
Embedded session remains unregistered; state/pool sizing needs integration
review before enabling Mario. Water is next milestone.


## Swimming and water enemies

Player strokes, underwater acceleration/gravity/speed, swim animation tables,
surface limit, crouch release, whirlpool carry, and bubble age/RNG behavior now
match 8,640 source frames across all three water types and small/big/fire forms.
Map spawns are disabled in these isolated movement fixtures. Bloopers and Cheep
variants 50–54 match 1,880 motion/defeat/fireball checks. Source's harmless and
star-immune Blooper variant flags remain unchanged. Multi-sprite rendering
retains visible second tile when first tile is zero. Forty-six actor definitions
supported at this milestone. All 1,593 game tests and 20 Python tests pass;
fmt/clippy/licenses pass; 35 generated assets reproduce byte-for-byte.
Source default RNG/runtime screenshot and hardware verification still pending.
