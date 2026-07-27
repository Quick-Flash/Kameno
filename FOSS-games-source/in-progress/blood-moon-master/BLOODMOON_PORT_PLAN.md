# Port Bram: Blood Moon into Supren as GameId::BloodMoon

## Status (live — update as phases complete)

- ✅ **Fourth ultra-thorough audit pass — full re-read of every line of
  `blood_moon.p8` (all 1948 lines, all 16 `-->8` sections), cross-checked
  against the Rust port function by function.** This pass's method: read
  the source top to bottom in its own section order rather than jumping
  straight to areas flagged by prior passes, to force fresh eyes onto
  code already "known good" — most of it re-confirmed correct (main
  `_init`/`_update60`/`_draw`/`d_loop` loop, the base `object()`
  constructor/`update`/`draw`/`apply_col`/`apply_move`/`anim`, all of
  `ps_tab`/`ch_tab` including the 33-substep instant dash burst, `load_
  map`/`set_border`/`in_map_table`/`d_map`/`scroll`/`hud`/`transition_
  in`/`transition_out`, `int()`/`item_cut`/`cutscene()`, `boss()`'s
  shared death handler). Found one real, previously-missed bug:
  1. **`a_obj`/`explosion` (poof/explosion particles) drew at their
     *current* position instead of their *spawn* position, diverging
     during a room-scroll pan.** The source's `a_obj(x,y,sp)` builds its
     `draw` as a Lua closure over its own `x,y` *constructor parameters*
     (`o.draw = function(this) spr(this.sp+this.s_time%3,x,y) end`,
     `blood_moon.p8:909-911`) — not `this.x`/`this.y`. Those upvalues
     never change again, so if something *outside* the entity's own
     state machine moves its live position afterward, the sprite stays
     visually frozen at its original spawn spot. The only real place
     that happens is `scroll(...)`'s per-entity sweep during a
     room-transition pan (`blood_moon.p8:729-732`, `for e in all(earr)
     do e.x+=oxs; e.y+=oys end` — applied to *every* entity, poofs and
     explosions included). This port's `draw_a_obj` used the entity's
     live, current `x`/`y`, so a poof/explosion animation active during
     a room transition would incorrectly pan along with the scroll
     instead of staying pinned in place. Gameplay-relevant reads (hitbox
     checks, `des_tile`'s wall-break sampling) correctly stayed on live
     `this.x`/`this.y` in both the source and the port — this was purely
     a draw-position bug. Fixed by adding `spawn_x`/`spawn_y` fields to
     `EntityKind::Anim`/`Explosion`, captured once at construction and
     threaded into `draw_a_obj` instead of the entity's live position.
     Pinned as `draw::tests::a_obj_draws_at_its_spawn_position_not_a_
     later_moved_live_position` (renders twice, differing only in
     whether the live position was moved after construction; asserts
     pixel-identical output). Test count: 1148 → 1149.
  2. Also separately investigated (and closed out, no bug found) a
     playtesting report that plain-wander enemies ("slug" type, `n=3`)
     only moved left/right — traced the full direction-LUT/`rnd_dir`/
     RNG-distribution/collision-symmetry chain and ran a real
     deterministic simulation; the AI genuinely visits all 4 directions.
     Pinned as `entities::tests::enemy_wander_behavior_visits_all_four_
     directions_over_time` as a permanent regression guard. See that
     entry's own notes above for what's still an open question (room-
     specific geometry, or the `af=1` sprite's total lack of directional
     variance making vertical movement easy to miss by eye) if this
     report recurs with more detail.

- 🔍 **Investigated playtesting report: "the slug enemies (forest, near
  the candle) only run left/right, never up/down."** Likely candidate is
  enemy type 3 (`sp=146`, `s_idx=[1,2]`, `af=1`) — the only "plain
  wander" enemy whose `anim_lookup` has *zero* directional sprite
  variation (`af=1` looks identical facing any of the 4 directions,
  matching a squash-stretch blob with no left/right sprite flip), unlike
  type 1's `af=0` which does vary by direction. Traced the full chain
  line-by-line against the source and found no discrepancy:
  - `es_table[1]` (`blood_moon.p8:950-955`) drives `hsp`/`vsp` from
    `dir_offset_x`/`dir_offset_y[this.dir]` — verified LUT
    (`[1,0,-1,0]`/`[0,1,0,-1]`), matches port exactly.
  - `c_table[1]` (`blood_moon.p8:1113-1116`) re-randomizes `this.dir`
    via `rnd_dir()` every time an enemy *re-enters* state 1 — ported
    faithfully in `entities::enemy_ch`, called from `update_enemy`'s own
    `if e.state != starting_state` transition check, matching the base
    `object.update`'s `if (this.state != ms) this.c_table[this.state]
    (this)` (`blood_moon.p8:195`).
  - `rnd_dir()`'s underlying RNG (`XorShift64::float01`) — checked its
    output distribution directly (20k samples, 5 seeds): uniform across
    all 4 buckets, no low-bit xorshift bias (the classic xorshift
    weakness lives in `% power_of_two`, but `rnd_dir` multiplies a
    `%1_000_000` float instead, which doesn't hit that failure mode).
  - `apply_col`'s axis-separated collision (`player.rs:56`) — symmetric
    between the X and Y blocks, no swapped coordinates.
  - Ran a real, deterministic simulation (3000 frames, enemy type 1 in
    an open room) rather than just re-reading code: the wander AI
    visited all 4 directions and made real vertical position progress
    (y ranged over the whole room, not just a few pixels). Pinned as
    `entities::tests::enemy_wander_behavior_visits_all_four_directions_
    over_time` — a permanent regression guard, not a one-off diagnostic.
  - **No bug found.** Every piece of this chain — direction LUT, dir
    randomization trigger, RNG distribution, collision symmetry — is
    verified correct and matches the source. This doesn't rule out a
    room-specific cause (e.g. the actual forest room's tile layout
    happening to be a narrow horizontal band, which would be a map-data
    question, not an AI-logic bug) or a visual read (this enemy's sprite
    literally doesn't change orientation between directions, `af=1`,
    which could make vertical movement less obvious to notice at a
    glance even though the position genuinely changes). Needs more
    detail from a real playthrough (which room/coordinates, or ideally a
    screen recording) to dig further — logic-level auditing is
    exhausted for this report without new information.

- ✅ **Third ultra-thorough audit pass — found the most severe bug in
  the whole port so far.** This pass's method: grep every top-level
  global-variable assignment in the *entire* source (not just the
  functions already ported) and check each one is reachable from the
  corresponding Rust field, rather than re-reading function bodies one
  at a time. Turned up one genuinely game-breaking bug and one cosmetic
  one, plus confirmed a handful of other single-assignment globals
  (`sel`, `p_arr`, `atx` — already known) are truly dead/vestigial code,
  not gaps.
  1. **The candle became permanently unusable after its first use, for
     the rest of that save, until the process happened to add the
     "right" reset some other way (it didn't).** `ch_tab[6]`'s own `if
     not flame` guard reads like "candle-fire projectile still alive,
     can't relight" — but the source's *only* place that ever writes
     `flame = false` is `load_map`'s own trailing line
     (`blood_moon.p8:642`), completely unrelated to the candle-fire
     entity's lifetime. This port's own field doc comment even said
     "true while a candle flame projectile is alive" — a plausible-
     sounding but wrong inference that was never checked against the
     literal source, and no code anywhere ever set `game.flame` back to
     `false` at all. Once lit, the candle item would silently stop
     working forever. Fixed by adding the reset to `world::load_map`
     (which runs on every real room entry — boot, door teleport,
     room-to-room scroll — and periodically during `boss_1`'s own
     door-opening tile animation, matching every real call site).
     Pinned in `world::tests::load_map_resets_flame_so_the_candle_can_
     be_relit`, and corrected the misleading field doc comment on
     `BloodMoonGame::flame` to state the *real* reset condition.
  2. **The water-tile-flip/shadow-blink animation counter (`an`) wasn't
     reset at boot**, so it could start a fresh save mid-cycle instead
     of at `0` (`blood_moon.p8:66`, part of `_init()`'s own boot
     sequence) — purely cosmetic (the counter free-runs 0-20 regardless
     and self-corrects within 20 frames either way), but fixed for
     completeness and pinned as an added assertion on the existing boot
     integration test.

  **Running total after this pass: 1147 tests** (+1 from the flame fix's
  own test; the `an` fix extended an existing test rather than adding a
  new one). Clippy clean (host and both embedded defmt variants), fmt
  clean, embedded target builds, license check clean.

- ✅ **Second ultra-thorough audit pass** (explicitly requested as a
  repeat of the first, with even more rigor). This one went deeper into
  territory the first pass didn't fully scrutinize: the entire draw
  path re-read line-for-line against source (found nothing new —
  `draw_object_generic`/`d_map`/`d_loop`/`hud`/`draw_pause`/`draw_
  cutscene` all held up), the base `apply_col`'s exact tile-coordinate
  math, and `sec(x,y,be,sec)`'s own `s_table` closure re-read from the
  literal source rather than from an earlier paraphrase. **Two more
  real, confirmed issues found and fixed:**
  1. **`mget`/`fget` floor non-integer coordinates; this used plain
     `as i32` truncation instead — confirmed against the real PICO-8
     manual/community docs, not assumed.** For non-negative values floor
     and truncation agree, so this was invisible almost everywhere — but
     entities are only clamped to `x,y >= -5`, not `>= 0`, so a moving
     entity's pre-collision-check position can go a few pixels further
     negative than that. For small negative offsets (e.g. `-0.5`), floor
     gives tile `-1` (correctly off the map, no tile) while truncation
     gives tile `0` (incorrectly reads column/row 0's *real* tile) — a
     real, reachable discrepancy near a room's negative-coordinate
     edges, not a theoretical one. Fixed in `apply_col` (the collision
     resolver every moving entity goes through) and `des_tile` (the
     destructible-wall check), and applied the same fix to the *draw*
     side's own `spr()`/`circfill()` pixel-position conversions
     (`draw_object_generic`/`draw_a_obj`/`draw_boss1`/`draw_boss3`),
     since `spr()` floors its coordinates too — same class of bug, just
     cosmetic (a stray 1px draw offset) rather than gameplay-affecting.
     Pinned in `player::tests::apply_col_treats_a_negative_sub_tile_
     offset_as_out_of_bounds_not_column_zero`, which places a solid tile
     at column 0 and confirms an entity moving left from `x=-4` passes
     through freely instead of incorrectly snagging on it.
  2. **Secret gates kept re-evaluating their own trigger condition
     forever after already triggering, instead of stopping permanently.**
     `sec(x,y,be,sec)`'s own `s_table` (`blood_moon.p8:1441-1450`) does
     something easy to miss on a skim: once a gate triggers, it doesn't
     just set a "don't re-fire `run_secret`" flag — it literally
     **replaces `this.be` with a no-op function**
     (`o.be = function(this) end`), so `sec_tb[be]`'s own gate-check
     logic (this port's `sec_behavior`) never runs again for the rest of
     that gate's life. The port had `sec_behavior` running every single
     frame forever, gated only by the `run_secret`-latch flag. Verified
     this was *provably behaviorally invisible* for all 5 real gate
     types before treating it as done — each one's own side effects are
     either `!active`-guarded (key-door) or can only ever set `active`
     to `true`, never back to `false` (door/switch/blood-lock) — except
     the "enemies" gate (`be=2`), which *could* flip `active` back to
     `false` if new enemies existed after triggering, though even that
     can never un-fire `run_secret` (already latched). Fixed anyway for
     exact structural fidelity and to stop the perpetual full-entity-pool
     scan on an already-resolved gate — not a silent "close enough,
     leave it" call. Pinned in `world::tests::sec_gate_never_reruns_its_
     behavior_once_triggered`, using the one case (`be=2`) where the old
     behavior was actually observable in a test (spawn an enemy after
     triggering, confirm `active` doesn't flip back).

  Also re-confirmed (no changes needed, but worth recording so a future
  pass doesn't re-derive them from scratch): `es_table`'s all 13 real
  behaviors, `pickup()`'s full `n=1..15` branch structure, `ch_tab`'s 9
  state-entry actions, `boss_2`/`boss_3`/`boss_4`'s exact `s_table`/
  `c_table` bodies (including `boss_2`'s two states using a *different*
  statement order for `dec_st` vs. `calc_jump`/`base_move`, and
  `boss_4`'s state-5 discarding `f_clr_spot()`'s own `y` in favor of a
  fixed `16`) — all re-read directly against the port and matched
  exactly.

  **Running total after this pass: 1146 tests** (+2 from the two fixes
  above). Clippy clean (host and both embedded defmt variants), fmt
  clean, embedded target builds, license check clean.

- ✅ **Full function-by-function re-audit against the literal source**
  (requested explicitly: "go function by function, line by line"; ~100
  top-level functions plus every state table — `ps_tab`/`ch_tab`/
  `es_table`/`flag_tab`/`sec_table`/`du_tab`/`a_table`/every boss's own
  `s_table`/`c_table` — re-read directly against the Rust port, not from
  memory of earlier passes). Most of the port held up exactly (the full
  13-entry `es_table`, `pickup()`'s entire n=1..15 branch structure,
  `boss_2`'s two-different-argument-order `s_table` states, `boss_4`'s
  `f_clr_spot()`-then-override-y detail, all re-verified line-for-line
  with no discrepancies found). **Six more real, confirmed bugs found
  and fixed:**
  1. **Candle-fire lived 128 frames instead of 10.** `projectile(...)`
     always overwrites `s_time = 128` internally; the source re-sets it
     to `10` immediately after construction specifically for candle-fire
     (`blood_moon.p8:483`) — a much shorter-lived projectile than a
     normal one. The re-set line was missing from `ch_tab`'s state-6
     entry action. Fixed, pinned via the existing sword-lifetime test
     pattern.
  2. **The dungeon-name banner was never dismissed and never set its own
     flag — a real missing feature, not just a bug.** `sec_table[10]`'s
     trailing `repeat...until btnp(...); del(...); sv_dat[...]=true`
     (`blood_moon.p8:1297-1304`) is a genuine blocking wait, exactly the
     same shape as `boss_cut()`/`pause()`/`cutscene()` — but it was left
     as a bare spawn with a comment deferring the wait to "Phase 5,"
     and nothing ever came back to finish it even after Phase 5 was
     done. Found on this re-audit specifically because the deferred-work
     comment was still sitting there pointing at a phase that had since
     shipped. Fixed by adding `SecretEffect::ShowDungeonBanner` and a
     new `GameState::DungeonBanner { text_idx, resume }` — reusing
     `BossCutResume`'s exact 3-variant shape, since this wait is reached
     from the *same* 3 call sites (boot, room-scroll-arrival,
     door-arrival) `BossCut` already handles, with the same "resume
     whatever was going to happen after `load_secret()` returned"
     requirement. Without this fix, the banner would show every single
     time the room's secret re-triggered (since its own flag never got
     set) and would never go away (frozen forever, blocking nothing
     since nothing dismissed it). Pinned in `world::tests::sec_table_
     dungeon_name_reports_the_banner_instead_of_spawning_silently` and
     `state::tests::dungeon_banner_freezes_gameplay_until_dismissed_
     then_sets_the_flag_and_resumes`.
  3-6. **Four `print()` calls used the wrong text color.** PICO-8's
     `color()` sets a *persistent* default color subsequent argument-less
     `print()` calls inherit — this port's `screen.print()` has no such
     persistent state (every call takes an explicit color), so each
     unstyled `print()` in the source needs its correct inherited color
     hand-derived and hardcoded. Audited all 17 `print()` call sites in
     the source against whichever `color()` call last ran before each
     one executes. Four were wrong: `game_over()`'s "press to reload"
     (used `6`, should inherit `color(7)` set right before it,
     `blood_moon.p8:1209`); `pause()`'s "lv" and "hold start/esc..."
     (used `6`, should inherit `hud()`'s `color(3)` — the last real
     `color()` call before `pause()` ever runs, since `pause()` never
     calls it itself, `blood_moon.p8:748`); `cutscene()`'s "press to
     continue" (used `6`, should inherit `color(11)` set at `cutscene
     ()`'s own start, `blood_moon.p8:1923`). The other 13 print sites
     were already correct (title screen's 4 unstyled prints correctly
     used PICO-8's real *pre-any-`color()`-call* boot default, `6`,
     confirmed via the actual manual rather than assumed).

  **Running total after this audit: 1144 tests** (+3 from the dungeon
  banner's own tests). Clippy clean (host and both embedded defmt
  variants), fmt clean, embedded target builds, license check clean.

- ✅ **Sixth playtesting bug: enemies had no death animation.**
  `enemy(x,y,n).df` (`blood_moon.p8:1107-1111`) — the enemy-specific
  defeat handler — does two things: `add(earr,a_obj(this.x,this.y,
  160))` (a poof particle) *and* `spawn_pickup(this)` (the item-drop
  roll). Only the pickup half ever got ported to `state::
  update_all_entities`'s enemy-death branch; the poof spawn was missing
  outright, so a dying enemy had no visible death effect at all beyond
  occasionally leaving an item behind. Fixed by spawning `entities::
  a_obj(x,y,160)` alongside the existing `spawn_pickup` call, matching
  the source's own two-line order. (Bosses' own `df`, checked again
  while investigating, has no equivalent poof — its defeat sequence is
  a different, audio-gated blocking wait already handled correctly per
  the bosses/state-machine work; nothing to change there. Player's own
  `df` just calls `game_over()`, also already correct, no poof either
  — the 3 real `.df` overrides in the whole source were re-grepped
  directly to confirm this is the complete list, not assumed.) Pinned
  in `state::tests::a_dying_enemy_spawns_a_poof_animation_not_just_a_
  pickup`.

  **Running total after this fix: 1141 tests.** Clippy clean (host and
  both embedded defmt variants), fmt clean, embedded target builds,
  license check clean.

- ✅ **Fourth and fifth playtesting bugs: save statues didn't heal, and
  the title screen showed the wrong (un-tinted) colors.**
  1. **Statues not healing**: `save(slot)` (`blood_moon.p8:1172-1174`)
     always does `hp = mhp; pl().hp = hp` as its literal first two
     lines, *before* persisting anything — touching a save statue is
     supposed to fully heal, not just save, as an inherent part of what
     `save()` does, not a special case. `state::save_active_slot` (the
     `save_exit`-flag drain every save path — the `int()` statue touch,
     the blood pickup — funnels through) never did this at all, only
     copying whatever the player's *current* (possibly damaged) hp
     happened to be into the save struct. Fixed by healing the player
     to `mhp` there, matching the source's exact two-line order (heal,
     then persist). Pinned in `state::tests::touching_a_save_statue_
     heals_the_player_to_full`.
  2. **Title screen wrong colors**: `_init()`'s very first line
     (`blood_moon.p8:17`) is `npal()` — real PICO-8's palette persists
     for the rest of the cart session from that one call onward, so the
     title screen (drawn long before any room's own `set_pal` ever
     runs) relies on it for its ambient tone, same as everything else.
     This port's draw model has no such persisted state between calls —
     a fresh `Pico8State` starts at the identity palette — so the very
     first screen the game ever shows never got that one-time boot
     effect at all, rendering in bright, un-tinted colors while every
     other screen (which all go through `set_pal`/`npal` some other
     way) looked correct. Fixed by calling `npal()` explicitly at the
     top of `draw_title` every time it draws (idempotent, so calling it
     every frame instead of once at boot produces the identical
     persisted result). Pinned in `draw::tests::title_screen_draws_
     with_the_ambient_dark_palette_not_the_raw_identity_one`, which
     renders through the real screen and checks actual output pixels
     against both the correct and the old-wrong color.

  **Running total after these fixes: 1140 tests.** Clippy clean (host
  and both embedded defmt variants), fmt clean, embedded target builds,
  license check clean.

- ✅ **Third playtesting bug: every entity's `pl` never reached `bpl`,
  so everything drew with palette 0.** The base `object.update` (`blood_
  moon.p8:184`) does `this.bpl = this.pl` **unconditionally, every
  frame, for every entity** — `draw_object_generic`'s `set_pal(this.
  bpl)` is what actually selects the palette at draw time, not `pl`
  directly. This refresh was documented on `Entity::bpl`'s own doc
  comment (`game.rs`) but never actually implemented anywhere except
  the two hitstun-flash call sites that write `bpl` directly
  (`player.rs`/`entities.rs`'s `4 + s_time%2` blink) — meaning every
  entity's *real* palette (sword=14, per-enemy `lv`-tinted palettes,
  per-boss palettes, the armor-tinted player) silently never took
  effect; everything drew with whatever palette 0 happens to look like,
  all the time. The user reported this as "sword isn't colored
  correctly," but it's the same root cause for every entity in the
  game, not sword-specific — fixed with one line in `state::
  update_all_entities` (the shared per-entity dispatch every update
  already goes through), placed *before* each entity's own `s_table`
  dispatch to match the source's exact ordering (so a hitstun flash's
  own same-frame `bpl` write still applies afterward, un-clobbered,
  exactly like the source). Pinned in `state::tests::every_entitys_bpl_
  is_refreshed_from_pl_each_frame`. Also swept the rest of the palette/
  sprite-selection code once more while investigating (outline-remap
  range, `anim_lookup` frame math, `boss_3`'s own direct `this.pl` draw
  which correctly bypasses `bpl` entirely, `palt(0,false)`'s
  intentionally-never-reset persistence) — found nothing else wrong.

  **Running total after this fix: 1138 tests.** Clippy clean (host and
  both embedded defmt variants), fmt clean, embedded target builds,
  license check clean.

- ✅ **Phase 10 (save/flash integration) — verified done**, plus two
  real playtesting bugs found and fixed. `host.rs`/`storage.rs`'s
  `BloodMoonSave`/`BLOOD_MOON_SAVE_KEY` wiring turned out to already be
  complete from Phase 1 (every `PendingGameData`/`ActiveGame` match arm,
  `enter_game` constructing `BloodMoonLive` from `self.persisted.
  blood_moon` — the *loaded* save, not a fresh default — `load_all_
  pending_game_data`/`write_pending_game_data` both wired) — confirmed
  by reading every call site, not assumed from the plan's own "plumbing
  exists" note. Worst-case serialized size (`BloodMoonSaveSlots`, 3
  slots × ~49 bytes/slot ≈ 150 bytes) comfortably fits the 192-byte
  flash record budget (`GAME_DATA_MAX_SIZE`), so this isn't a
  silent-serialization-failure risk either. Full embedded-target
  clippy/check (covering `host.rs`/`storage.rs` directly, not just the
  games crate) passes clean.

  **Two real bugs found via actual playtesting, both fixed and pinned**:
  1. **Sword disappeared after exactly one frame instead of lasting the
     whole swing.** `entities::sword`'s `ref_s_time` (`dm`'s own `o.
     s_time = ref.s_time` read — the *owner's* `s_time` at construction
     time) was hardcoded to `0.0` instead of threaded through from the
     caller. Real source: `ch_tab[2]` always calls `base_it_st(this)`
     (which sets the player's own `s_time = 10`) immediately before
     `sword(...)`, so the sword should inherit `10`, not `0`. With
     `s_time=0`, `du_tab_1`'s `s_time<1` expiry check (checked *before*
     the decrement) was true on the sword's very first update, deleting
     it one frame after it appeared. `bomb`'s own identical-looking
     hardcoded `0.0` is fine — `bomb` immediately overwrites `s_time =
     120` right after construction, matching the source's own override
     — but nothing ever does that for `sword`, so this one had to be
     correct at construction time. Fixed by adding `ref_s_time` as an
     explicit `sword()` parameter (matching `projectile`'s existing
     shape) and passing `e.s_time` through from `ch_tab`'s call site.
     Caught no pinned test before this, since the existing sword test
     only checked bbox/typ, not persistence across ticks — added
     `player.rs::tests::sword_entity_survives_the_whole_swing_not_just_
     one_frame`, which drives `update_damage` directly and would have
     failed against the old code.
  2. **Colors looked visibly inconsistent ("off").** `npal()`'s ambient
     room-tone table (`base_palette_target`) is real PICO-8's *screen*
     palette (`pal(c,v,1)`) — confirmed via websearch against the actual
     manual semantics, not assumed from the literal `1` argument alone
     — a **second remap pass applied to the whole already-drawn frame at
     flip time**, composed on top of whatever the *draw* palette (`pal
     (c,v)`, no 3rd arg) already produced. `set_pal(n)`'s own 4-color
     room accent (`draw_palette`) is a *draw*-palette override. This
     renderer has only one palette table (no separate flip-time pass),
     so replicating the composition correctly requires computing, for
     each accent color, what its *own* ambient/dark-bank entry would be
     and setting that composed value directly — `set_pal` was instead
     just overwriting the palette entry with the *raw, uncomposed*
     accent value. Net effect: any room with a non-identity accent
     (`draw_palette(n,i) != i` — most rooms) showed colors 0-3 in their
     raw, undarkened form while every other color (4-15, untouched by
     the accent) correctly showed the ambient dark tone — a visibly
     patchy, inconsistent palette, exactly matching "colors are off."
     Fixed via a new `screen_pal_of(v)` helper that composes both
     stages, used both by `npal` (ambient only) and `set_pal` (accent,
     then its own ambient entry). Pinned in `draw::tests::set_pal_
     composes_the_room_accent_with_the_ambient_dark_palette`, which
     renders through the real `Pico8Screen` and checks the actual
     output RGB565 pixel against the correctly-composed color (and
     explicitly asserts it's *not* the old, wrong raw-accent color).

  **Investigated but not a confirmed code bug**: the title screen's
  quick "press 🅾️ to continue an existing save" path was reported as
  feeling like it "instantly overwrites" rather than showing a loading
  transition. Re-derived `state::title_update`'s exact branch logic
  against the source (`x_hold==60 or peek(slot)==0` gates `new_game`;
  a plain O-press on a real existing save takes the *other* branch,
  straight to `TransitionOut{BootRoom}`, the same 16-frame wipe used
  everywhere else) — this is correct as written, and has a pinned test
  (`title_o_press_on_an_existing_save_skips_the_intro_cutscene`)
  confirming it takes the `TransitionOut` path, not `new_game`. The far
  more likely explanation: the desktop/simulator environment this was
  played in may not be persisting flash writes across process restarts
  the way real hardware does (`supren-gui` itself is a build/telemetry
  panel, not a `GamesHost` simulator — confirmed by grepping its own
  source for `GamesHost`/`ActiveGame`, neither appears), which would
  make any existing save invisible on the *next* launch regardless of
  what the title-screen code does. Flagged rather than "fixed" since
  there's no code change to make without a concrete repro showing the
  decision logic itself picking the wrong branch.

  **Running total after this increment: 1137 tests** (up from 1135 at
  the end of the draw-path increment — +2 from the sword regression
  test and the palette composition test). Clippy clean (host and both
  embedded defmt variants, including `host.rs`/`storage.rs` directly),
  fmt clean, embedded target builds, license check clean.

- ✅ **Phase 9 (draw path) — done, completing Phase 9 in full** (new
  file `draw.rs`, ~550 lines). `BloodMoonLive::draw` no longer places a
  solid-color fill — it wires `Pico8Screen::with_target(...).with_gfx
  (data::GFX_DATA)` into `draw::draw`, which dispatches on `GameState`
  exactly the way `state::game_update` already does, and renders every
  screen: the base `object.draw` (3×3 black-outline silhouette + real
  sprite + ground shadow + the "standing on tile 17" indicator sprite),
  the 5 real per-entity `draw` overrides in the whole source (`a_obj`/
  `explosion`, `txt`, `boss_1`, `boss_3`, `int`'s literal no-op — grepped
  directly, not guessed at), `d_map`/`d_loop` (Y-bucket entity draw
  order, not a stable sort — ties break by pool index, matching the
  source's own `earr` iteration), `hud`, the title/pause/game-over/
  cutscene screens, and both transition wipes' diagonal-line animation.
  `celeste::renderer::Pico8Screen`'s own `map()` trait method turned out
  to be hardcoded to *Celeste's* static map data (confirmed by reading
  its implementation, not assumed) — every place the source calls
  PICO-8's `map()` against its own cart data (`city_back()`, the title
  screen's background, the HUD's icon strip) is ported as an explicit
  `data::mget`/`fget` + `spr()` loop instead, the same bypass PicoZelda's
  own `draw_map` already uses for the identical reason.

  Two non-obvious things worth flagging for whoever touches this next:
  1. **`npal()`'s palette values need range-translated, `set_pal()`'s
     don't.** `npal()`'s `pal(ii,peek(12160+ii),1)` is PICO-8's 3-arg
     *screen*-palette form — real PICO-8 encodes "use the hidden/dark
     bank color `v-128`" as `v>=128`. This renderer has no 3rd `pal()`
     argument; it encodes the identical effect through the *target*
     color's own range (16-31 = dark bank, `PALETTE_RGB565_DARK`) — so
     `npal`'s raw peeked bytes need `screen_pal_value()`'s translation
     (`v>=128` → `(v-128)+16`) before calling `screen.pal()`. `set_pal
     (n)`'s own `pal(i,peek(41984+n*4+i))` is the plain 2-arg *draw*-
     palette form (no 3rd arg in the source at all) — those values pass
     through to `screen.pal()` completely unchanged. Conflating the two
     (translating both, or neither) would have been a very easy mistake
     since both ultimately call the same `data::*_target`-shaped
     accessor and the same `screen.pal()` sink.
  2. **`cutscene()`'s word-by-word text reveal doesn't reveal one word
     per frame** — it only *commits* a line to the screen once the next
     word would overflow the fixed 32-char width, so several words can
     accumulate silently (no visible change) before a whole line pops in
     at once. This is genuinely observable state (how long the cutscene
     takes, what's on screen at a given moment), so it's tracked as real
     `GameState::Cutscene::word_idx`, not folded into a "draw-time only"
     simplification the way most of this phase's cosmetic details were.
     The word-wrap itself has two more exact-match quirks ported
     literally rather than "cleaned up": every accepted word joins with
     a **literal leading space** (`p_st.." "..word`) including the very
     first word of the very first line (giving line 1 alone a stray
     leading space), while each subsequent line's *first* word is seeded
     by a bare, space-less assignment when the previous line overflows
     — so lines 2+ never get that leading space. Pinned exactly in
     `draw::tests::cutscene_layout_matches_the_source_word_wrap_exactly_
     for_the_intro`.

  A few deliberate, documented simplifications (not silent gaps — each
  has a doc comment at its call site explaining the reasoning): the
  entry camera-pan cutscene's `boss_cut()` draw is just `draw_playing_
  view` (the source's own `boss_cut()` literally calls `_draw()` every
  pan step, so this is actually exact, not simplified); `transition_out`'s
  wipe draws over a plain black background rather than "whatever was
  showing when the wipe started" (this port's draw model has no
  persisted previous frame to overlay onto — reconstructing the source's
  frame-accumulation trick for the wipe *lines themselves* was worth
  doing and is exact, see `draw_transition_out`'s own doc comment; the
  *backdrop* underneath them is the one piece simplified, and only for
  a handful of already-mostly-obscured frames); `draw_boss1`/`draw_
  boss3` compute their sprite-frame selection as a local instead of
  writing it back to `this.sp` the way the source's own `draw` does,
  since nothing else ever reads it back — a pure removal of a
  pointless mutation, not a behavior change.

  **Running total after this increment: 1135 tests** (up from 1126 at
  the end of the state-machine/boss increment). Clippy clean (host and
  both embedded defmt variants), fmt clean, embedded target builds,
  license check clean.

- ✅ **Phase 5 (blocking-loop adaptations) — done**, plus most of Phase 9's
  non-draw wiring, in the same session as bosses (see the Phase 6 note
  below). New file `state.rs`: [`game::GameState`] (`Title`/`Cutscene`/
  `TransitionOut`/`TransitionIn`/`Playing`/`Scrolling`/`Pause`/`GameOver`/
  `BossCut`) generalizes PicoZelda's own `GameState`/`Wipe` pattern to
  cover every blocking loop in the source: `_init()`'s title/slot-select
  loop, `transition_out`/`_in()` (16-step wipes), `scroll()` (the
  room-to-room camera pan, ±4px/frame), `pause()`, `game_over()`,
  `cutscene()` (played by `intro()`/`outro()`), `boss_cut()` (13-step
  camera pan), and `flag_tab[2]`'s door teleport. `state::game_update`
  is now wired into `BloodMoonLive::tick`'s catch-up loop exactly like
  PicoZelda's `game_update()` call (including the same `btn_prev` reset
  after each catch-up iteration, and slot-dirty detection by comparing
  `BloodMoonSaveSlots` before/after each frame for `take_pending_save`).
  A full boot-sequence integration test
  (`mod.rs::tests::tick_drives_the_boot_sequence_from_title_all_the_way_to_playing`)
  drives real `tick()`/`handle_input()` calls from a cold `BloodMoonLive`
  through title → transition-out → transition-in → `Playing`, the first
  test in this port that exercises the *whole* stack end-to-end rather
  than one function in isolation.

  **Two real, non-obvious control-flow findings, caught by re-reading the
  literal source line order instead of assuming a simpler shape:**
  1. `load_secret()`'s boss-trigger handlers call `boss_cut()` — a
     *blocking* call — from *inside* whichever function called
     `load_secret()` in the first place (`_init()`'s boot sequence,
     `_update60`'s room-arrival tail, `flag_tab[2]`'s door-arrival tail).
     Once `boss_cut()` "returns" in the source, that caller's own
     *remaining* statements still run — boot still calls
     `spawn();load_objs();transition_in()` afterward; room-arrival still
     calls `load_objs()`+re-derives `safe_x,safe_y` afterward; door-arrival
     still calls `load_objs()` afterward. Modeled as
     [`game::BossCutResume`]'s 3 variants (`BootRemainder`/
     `ScrollArrivalRemainder`/`DoorArrivalRemainder`), each running the
     correct "everything after `load_secret()` returns" tail once
     `BossCut`'s pan finishes — an earlier draft of this had `BossCut`
     just jump straight to `Playing`/`TransitionIn`, silently skipping
     those trailing calls for the (rare, boss-trigger-in-boot-room) edge
     case.
  2. `flag_tab[2]`'s door teleport calls `load_map`/`dump`/`spawn`
     *before* `transition_in()`, but `load_secret`/`load_objs` *after*
     it — a different ordering from both the boot sequence (which runs
     `load_secret`/`spawn`/`load_objs` all *before* `transition_in()`)
     and the room-scroll tail (`load_secret`/`load_objs` right after the
     scroll finishes, no wipe involved at all). Three genuinely different
     orderings for what looks like "the same kind of room arrival" —
     modeled as `TransitionOutNext`/`TransitionInNext` variants per call
     site rather than one shared "enter a new room" function, since
     collapsing them would have been exactly the kind of
     plausible-but-wrong simplification this port's methodology exists
     to catch.

  Also fixed a real gap found while wiring the per-entity dispatch loop
  (`state::update_all_entities`): `entities::player(x,y)` leaves `hp` at
  `Entity::base`'s `0` default (the source's own `object()` reads `hp`
  off an *outer global* at construction time, which this port's
  constructor has no equivalent for) — silently triggering the hp≤0
  game-over transition on the very first frame for any test (or real
  boot path) that forgot to set it. Fixed at the one real call site
  (`state::boot_active_slot`, which now sets `hp = game.mhp` right after
  construction — provably always correct since `save()` always writes
  `hp = mhp` before persisting, so a loaded save's `hp` and `mhp` are
  always equal) and documented on `player()` itself so future tests
  don't rediscover this by watching an assert silently fail on an
  unrelated line.

  (The pixel `draw()` path this note originally flagged as missing is
  now done too — see the new top status entry above; Phase 9 is
  complete.)

- ✅ **Phase 6 (bosses) — done, completing Phase 6 in full.** New file
  `bosses.rs`: `lock_boss`/`dec_st`/`b_dm`/`b_ch_dm`/`calc_jump`/`poof`,
  and all 4 bosses' own `s_table`/`c_table` state machines (`boss_1`'s
  door-opening tile animation turned out to be a normal per-frame
  effect, not a blocking loop). `boss_cut()` itself is the one piece
  deferred to (now-also-done) Phase 5. The shared `boss(x,y)` defeat
  handler (`df`) is split faithfully: `hp<=0` always removes the entity,
  but the real defeat sequence (fanfare wait, `pickup(64,56,n2)`, music
  swap) only fires once fewer than 2 shield/enemy entities remain —
  reported back as `BossUpdate.defeated: Option<i32>`. `n2` (the pickup
  type a boss drops) is threaded explicitly end-to-end now: `load_secret`
  → `SecretEffect::SpawnBoss{boss,pickup_n}` → `GameState::BossCut`'s own
  `pickup_n` field → `game.boss_pickup_n` (set once `BossCut` finishes) →
  read by `state::update_all_entities`'s boss dispatch arm.

  Also found and ported a real, previously-missing piece of Phase 6:
  damage-objects (sword/projectile/bomb/explosion/`a_obj`) never had
  their own per-frame update logic (`du_tab`/`a_table`/`des_tile`,
  `blood_moon.p8:793-913`) — only their *constructors* existed. Added to
  `entities.rs`: `update_damage` (du_tab, retracts a sword early once its
  owner's swing ends, breaks destructible-wall tiles it touches),
  `update_bomb` (custom fuse timer; on expiry spawns explosions in a 3×3
  grid *skipping the diagonal* — `i!=j`, i.e. top-left/center/bottom-right
  excluded, not "every cell but the center", a detail easy to
  mis-derive from the shape alone rather than the literal source
  condition — pinned explicitly in `update_bomb_expires_and_spawns_six_
  explosions_skipping_the_diagonal`), `update_explosion`/`update_anim`
  (simple timers). Three more real bugs caught by the pinned tests before
  any of them shipped: a stack-overflow-shaped mis-dispatch in `boss_3`
  (recursing by re-reading `state` instead of calling the named state-1
  function directly — `es_update`'s existing safe pattern, not followed
  the first time), a self-collision bug in `boss_3`'s segment-bounce
  logic (pointer identity can't detect "self" for an extracted copy —
  fixed by excluding on pool index instead), and a hardcoded
  `dungeon_lv=0` in `boss_4`'s minion spawn that should have used the
  same verified per-room lookup `spawn()` already uses.

- ✅ **Phase 8 (world/room loading) — now fully done.** `scroll()` (the
  last deferred piece, the room-to-room camera pan) is ported as
  `state::scrolling_update` — see the Phase 5 entry above.

**Running total at this point in the session**: 1126 tests (up from 998
before this port started; 1085 at the end of the secrets+bosses
increment; see the top of this status section for the current total,
1135, after the draw-path work). Clippy
clean (host *and* both embedded defmt variants), fmt clean, embedded
target builds, license check clean.

- ✅ **Phase 0 (data archaeology)** — done, verified memory-map table below.
- ✅ **Phase 1 (skeleton)** — `GameId::BloodMoon` wired end-to-end: `lib.rs`,
  `host.rs` (every `ActiveGame`/`PendingGameData` match arm), `storage.rs`
  (`BLOOD_MOON_SAVE_KEY`), `games.rs`/`alt_games.rs` (menu entries, row
  spacing recomputed to fit `DISPLAY_HEIGHT=320` with one more row).
  `BloodMoonLive` is a placeholder (solid-color draw, no gameplay). Full
  suite green, clippy clean, embedded target (both defmt variants) builds.
- ✅ **Phase 2 (data extraction)** — done. All 4 blobs (`gfx.bin`/`map.bin`/
  `tile_flags.bin`/`ext_mem.bin`, ~26.5KB total) extracted and embedded via
  `include_bytes!`. Every accessor in `data.rs` has a pinned regression
  test asserting it matches `decode_mem.py`'s independently-computed
  dump byte-for-byte — all passed on the first try, confirming both the
  extraction and the Rust-side reads are correct.
- ✅ **Phase 3 (platform wiring)** — 60Hz tick done in Phase 1
  (`BloodMoonLive::tick`, `FRAME_MS=17`). Palette question resolved: the
  real base palette *does* reach the dark/secondary bank (4 of 15
  entries), confirmed against the already-existing
  `celeste::data::PALETTE_RGB565_DARK` extension (added for PicoZelda's
  `darken()`) — no further renderer changes needed, just wire
  `data::base_palette_target` through `pal()` when Phase 6/8 build the
  real draw path.
- ✅ **Phase 4 (core structs)** — done. `Entity`/`EntityTyp`/`EntityKind`/
  `EntityPool` (`game.rs`), generation-counter included from the start
  (see `EntityPool`'s doc comment — this is PicoZelda's round-11 fix,
  applied here pre-emptively instead of reactively). `BloodMoonGame` owns
  the entity pool, a live 32×14 `mset`-able room buffer (`LIVE_MAP_W`/
  `LIVE_MAP_H` — a meaningfully different shape from PicoZelda's
  one-big-static-map design, since this cart has no persistent world map
  at all, just a buffer `load_map` completely rebuilds per room), and
  room-position state (`mx`/`my`/`mx2`/`my2`/`p1`/`p2`).
- 🚧 **Phase 6/7/8 (partial)** — shared physics (`player.rs`:
  `apply_col`/`apply_move`/`move_from_input`/`set_d`/`box_col`/`damage`/
  `dist`/`calc_off_e`/`st_tile`) ported and tested against real cart
  tile-flag data (one test finds an actual solid-flagged tile in the real
  cart and confirms collision against it, not a synthetic assumption).
  `ch_act`'s two halves ported: `flag_effect` (tile-flag reactions —
  door/hazard, verified against real door- and hazard-flagged tiles) and
  `ch_act_item_select` (sword/item-use button checks). **Room loading is
  done**: `load_map` (`world.rs`) — column-pattern decompression,
  animated-tile substitution (a sub-table discovered and verified
  *while implementing this function*, not caught in the original Phase 0
  sweep — see the memory-map note above), "flavor tiles", and "close
  buildings" cosmetic passes — produces the exact verified palette id and
  room layout on the first try. A second new address was also found and
  verified this way: the door-destination table (`0xA000`), used by
  `flag_tab[2]`'s teleport.
- ✅ **Phase 7 (player 9-state machine)** — done. `ps_tab`'s all 9 states
  (normal/sword/hitstun/bomb/arrow/candle/fireball/jump/dash) and
  `ch_tab`'s 9 state-entry actions ported and tested end-to-end via
  `update_player`, including the dash's 33-substep fast-forward (which
  turned out *not* to need async/blocking-loop treatment — no `flip()`
  inside it, just 33 immediate physics steps in one frame) and the
  hitstun state's two-phase behavior (forced knockback, then control
  handed back while still counting down).
- 🚧 **Phase 6 (enemies, secrets)** — all 13 `es_table` behaviors ported
  (`entities.rs`), dispatched through `update_enemy` (same extract/
  mutate/write-back shape as `update_player`). Caught and fixed a real
  transcription bug here *before* it shipped: initially copied
  `r_to_id`'s decrement-then-check order into the enemy hitstun handler
  by hand instead of reusing the already-correct shared function —
  wrong order (`es_table[2]`'s own decrement-then-check is *correctly*
  different from `r_to_id`'s check-then-decrement; conflating the two
  during a rushed rewrite is exactly the kind of subtle bug this port's
  whole methodology exists to catch before it's trusted).
  ✅ **Secrets are now done too** (`world.rs`): `sec`/`sec_behavior`
  (all 5 gate types)/`update_secret`/`run_secret`/`clr_door`, the 15
  `sec_table` handlers (`sec_table_dispatch`), the 8 NPC hint strings,
  the 4 dungeon-name banners, and the `txt`/`advance_text_reveal`
  typewriter popup. `load_secret`'s two-different-gating-rule dispatch
  (see the note below, still accurate) is ported and tested against
  three real, cross-validated secrets.
  ✅ **Bosses are done too, and Phase 6 is now fully complete**
  (new file, `bosses.rs`): `lock_boss`/`dec_st`/`b_dm`/`b_ch_dm`/`poof`/
  `calc_jump`, and all 4 bosses' own `s_table`/`c_table` state machines
  (`boss_1`'s door-opening tile animation turned out to be a normal
  per-frame effect, *not* a blocking loop — no `flip()` inside it, just
  incremental `mset`s as `s_time` counts down, so it ported directly
  rather than waiting on Phase 5). `boss_cut()` itself (the entry
  camera-pan cutscene) is the one piece left out, correctly deferred to
  Phase 5 alongside `item_cut`/`cutscene`/`scroll`. The shared `boss(x,y)`
  defeat handler (`df`) is split faithfully: `hp<=0` always removes the
  entity (`delete()`'s unconditional `del(earr,this)`), but the real
  defeat sequence (fanfare wait, `pickup(64,56,n2)`, music swap) only
  fires once fewer than 2 shield/enemy entities remain — reported back as
  `BossUpdate.defeated: Option<i32>` (Phase 5/9's job to actually perform
  it) rather than performed here, same "report, don't perform" shape used
  throughout this port. `n2` — the pickup type a boss drops, set by
  whichever secret spawned it — was an implicit Lua global read at defeat
  time; threaded explicitly instead (`SecretEffect::SpawnBoss{boss,
  pickup_n}` → `update_boss(game, idx, pickup_n)`), matching this port's
  "no incidental globals" stance.

  **Three more real bugs caught here before any test ran green on
  garbage, all from the same discipline** (re-derive from the literal
  source, don't trust a first-draft transcription):
  1. `boss_3`'s `s_table[2]` calls `this.s_table[1](this)` unconditionally
     every frame (`blood_moon.p8:1743`) — literally state-1's body, not
     "whatever `this.state` currently is". A first draft dispatched by
     re-reading `e.state` instead, which — since `dec_st` inside state 2
     only flips to state 1 on the rare frame `s_time` actually expires —
     would have recursed into its own state-2 arm on every other frame
     and blown the stack. Fixed by factoring state-1's body into its own
     named function (`boss3_state1_move`) and calling *that* directly,
     matching the safe pattern `es_update` already used elsewhere in this
     port (dispatch by explicit target index, never by re-reading a
     possibly-just-changed state field).
  2. `boss_3`'s state-1 segment-collision check (`e != this` in the
     source, excluding the boss's own bounding box from its own
     "did I bump into another live segment" scan) can't be ported as a
     Lua-style object-identity comparison, since the entity being updated
     is a local extract/mutate/write-back copy, not a live pool
     reference — comparing pointers would silently never match, making
     every boss_3 segment bounce off itself every frame. Fixed by
     excluding by pool index instead (caught by writing a test with two
     segments and confirming the lone-segment case moves freely rather
     than immediately reversing).
  3. `boss_4`'s c_table[2] (spawning 4 escort enemies on state-2 entry)
     initially hardcoded `dungeon_lv=0` instead of deriving it from the
     current room via `data::dungeon_lv(game.mx, game.my)`, the same
     verified lookup `spawn()` (Phase 8) already uses — an easy
     copy-paste-shaped miss since the source's own `enemy(x1,y1,1)` reads
     the global `mx`/`my` implicitly. Caught by re-checking against
     `spawn()`'s existing call shape before assuming a bare `0` was fine.

  All three were caught by the pinned regression tests
  (`bosses.rs::tests`, 12 tests) before any of them shipped untested —
  the stack-overflow and self-collision bugs in particular would have
  been very hard to diagnose later from in-game symptoms alone (silent
  hang / bosses phasing through their own segments) rather than a clean
  test failure at the point of introduction.

  **A second real bug, more serious than the enemy one, was caught and
  fixed here**: `load_secret` reads `n1`/`n2` from
  `tostr(peek(ind+1), true)`. An earlier pass at this (before this port's
  context was compacted once already) implemented that as a **decimal
  string** — i.e. treating `tostr(181, true)` as `"181"` and pulling
  digits out of it as if they were hex. That's wrong. PICO-8's `tostr(val,
  flags)` with the second argument truthy produces a **hex fixed-point
  string**, `"0xIIII.FFFF"` (confirmed against the real PICO-8 manual via
  websearch, e.g. `tostr(-32768, true)` → `"0x8000.0000"`) — for a plain
  byte value with no fractional part, the two digits `sub(st,5,5)`/
  `sub(st,6,6)` the source pulls out are simply the byte's own high and
  low nibbles. Fixed by replacing the decimal-parsing implementation with
  `n1 = (b1 >> 4) & 0xF`, `n2 = b1 & 0xF` — no string formatting at all.
  This was caught *before* any test asserted on it, by recomputing the
  secrets dump under the corrected interpretation and noticing the
  results **cross-validate**: room 14 (`mx=14,my=0`) decodes as an "npc"
  hint reading "iF YOU CAN'T GET IN TRY FIRE", and room 18 decodes as a
  door-gate secret keyed to `door_trig[2]` ("fire") — two independently
  decoded secrets whose content corroborates each other, which the wrong
  decimal version did not produce (it gave inconsistent, non-corroborating
  values for the same bytes). Both rooms are now pinned as regression
  tests (`world.rs::tests::load_secret_room_14_is_the_try_fire_npc_hint`,
  `load_secret_room_18_is_a_fire_gated_door`), along with room 12 (a
  heart-container pickup secret) and room 0 (the empty/no-op handler,
  explicitly pinned *against* the old wrong decimal interpretation, which
  would have wrongly classified it as an npc hint). **Lesson for future
  ports**: never assume a PICO-8 string-formatting builtin's semantics
  from what "looks plausible" — `tostr`'s flag argument in particular has
  no obvious-from-the-name behavior (hex fixed-point, not decimal), and a
  wrong guess here would have silently scrambled every secret's type in
  the shipped game.
- ✅ **Phase 8 (world/room loading)** — `spawn`/`f_clr_spot`/`load_objs`/
  `int` (the save-trigger interactable) ported and tested, on top of
  the already-done `load_map`. Found and verified a third new address
  while implementing `spawn`: `enemy(...)`'s per-region difficulty
  lookup (`mget(flr(mx/2),flr(my/2)+18)`) — confirmed a real designed
  gradient (tier 0/1/2 rectangular zones across the world map), not
  noise. `scroll()` (the room-to-room camera pan) is now also done, as
  part of Phase 5's state machine (`state::scrolling_update`) — see the
  top of this status section.
- ✅ **Pickups** — `pickup`/`spawn_pickup`/`update_pickup` ported
  (`entities.rs`), including the exact weighted drop table
  (`{11,11,11,13,14}`, ported as literal weighted entries, not "roughly
  the same odds"), the item-slot-index math (`item[n-2]` 0-based =
  source's `item[n-1]` 1-based), and the `PickupResult` "report, don't
  perform" pattern for the effects this function can't do itself
  (`item_cut`'s fanfare wait, `outro()`'s win cutscene, the blood
  pickup's immediate door-teleport-as-a-side-effect).
- ✅ **`sv_dat` bit-packing** (`game.rs`) — the 256-flag save-data bitset's
  exact MSB-first-within-byte packing (`sv_dat_get`/`sv_dat_set`/
  `sv_loc`), round-trip tested through `to_save_data`/`load_save_fields`.
- ⬜ Not yet done (see the top of this status section for the current,
  accurate picture — Phases 5/6/8/9/10 are now all complete): a broad
  simulated-playthrough test (Phase 11), the kind that caught
  PicoZelda's own deepest entity-pool-corruption bug.

  Note on secrets, for whoever picks this up next: `load_secret`'s
  dispatch is a single `if/elseif` with two genuinely different gating
  rules, not one — re-derive this from the actual source
  (`blood_moon.p8:1359-1375`) rather than from a paraphrase, it reads
  confusingly on a skim. Branch A (`n1 != 0 and n1 < 12`, i.e. secret
  types 1-11) runs `sec_table[n1]` unless `n1==1` (pickup) *and* the
  room's `sv_dat` flag is already set (so pickups don't respawn).
  Branch B (`elseif n1 != 0`, i.e. only reachable for `n1 >= 12` — the 4
  boss triggers) is gated the *other* way: spawn the boss if not yet
  defeated, else `clr_door()` (open the boss-room door back up). Getting
  this backwards (e.g. gating *all* 15 types the same way) would be
  exactly the kind of plausible-but-wrong logic this whole methodology
  exists to catch — don't port it from memory of a summary, re-read the
  actual `if/elseif` structure.

**Running total at this point in the session**: 1097 tests (see the top
of this status section for the current total, 1126, after the
state-machine/boss/damage-object work). Clippy clean (host *and* both
embedded defmt variants), embedded target builds, license check clean.
Every new accessor/function that reads verified cart data has a test
pinning it against the independently-computed Python dump — nothing is
running on
assumed/guessed table contents. Three additional previously-unverified
addresses were found and verified *during* implementation (the
animated-tile substitution table, the door-destination table, the
dungeon-difficulty gradient) — each is now documented here rather than
silently relied upon, so a future continuation doesn't have to
rediscover them.

## Context

`FOSS-games-source/blood-moon-master/blood_moon.p8` (+ `bloodmoon.p8.png` cart
+ an instruction-manual PDF, all just added) is **"Bram: Blood Moon"** by
8192 Games — a top-down PICO-8 Zelda-like action-adventure: demon hunter Bram
explores the crumbling city of Z'Oular and its dungeons (church, catacombs,
manor, graveyard) with a sword, bombs, arrows, fire, and a gravity-dash
talisman, fighting enemies and 4 bosses to defeat Lord Raltus. Same genre and
rough scope as `picozelda` (already ported, `PICOZELDA_PORT_PLAN.md`), and
this again reuses `celeste::pico8::Pico8` + `celeste::renderer` rather than a
new platform layer, **with one likely exception** — see "Palette" below.

**This is a planning-only pass.** No Rust code has been written yet. The goal
of this document is to front-load everything that picozelda's 18 rounds of
"find bugs, fix, repeat" only discovered incrementally, so the *first* pass
at this port is close to correct instead of needing that many corrective
rounds. Concretely: picozelda's worst bugs came from (a) inventing plausible-
looking logic instead of reading the literal source line-by-line, (b) not
verifying what a raw data table (tile flags, `mget` lookups) actually
contained before writing code that assumed a meaning for it, (c) discovering
architecture mismatches (blocking loops, screen-palette effects) one at a
time, late, instead of planning for the whole class up front, and (d) not
having a broad simulated-playthrough test until round 11-12, when it's what
actually caught the deepest bug (entity-pool corruption from mid-iteration
mutation). This plan tries to structurally prevent all four, and this game
is a **harder** candidate than picozelda for (a)/(b): it leans much more
heavily on raw `peek`/`poke`/`mget`-as-data-table tricks.

## Why this is harder than picozelda: the memory-map problem

picozelda's data lived almost entirely in the cart's standard sections (gfx
sheet, one map, tile flags) plus a handful of higher-level API calls. Blood
Moon does that *too*, but layers a second, much bigger data system on top:
at `_init()`, `load_mem()` decodes a **single giant hex string literal**
embedded directly in the Lua source (`mem`, `blood_moon.p8:303` — visually
one enormous line) and `poke()`s it into PICO-8's general-purpose extended
memory (0x8000-0xFFFF), plus it reuses large stretches of the **map**
region (0x2000-0x3000) as raw byte tables instead of tile grids. Nearly
every gameplay system — enemy stats, room layouts, per-room palettes,
animation frames, save data, secrets, spawn tables — is read back out via
`peek()`/`mget()` calls scattered across the file, not through named,
self-documenting fields. Guessing at what a given address "probably" means
(the exact failure mode that produced picozelda's fabricated `mloc` table
and fabricated tile-flag semantics) would be far more damaging here, because
there's far more surface area for it and far less of the code is
self-explanatory without cross-referencing the actual decoded bytes.

**VERIFIED memory map** (Phase 0 complete — every row below was read
directly out of either `bloodmoon.p8.png`'s decoded cart bytes or a
faithful re-implementation of `load_mem()`'s decode of the `mem` string
literal, via `extract_cart.py`/`decode_mem.py` in this directory; nothing
here is inferred from naming alone):

| Address (hex / dec)  | What reads it                                    | **Verified meaning** |
|-----------------------|---------------------------------------------------|----------------|
| `0x2040` / 8256       | `es_table[1]`: `peek(8256+this.dir)`               | x-offset LUT, raw `[2,1,0,1]` → as `-1+v`: **`[1,0,-1,0]`** — a 4-directional unit vector (dir 0=right,1=down,2=left,3=up), confirmed against the *independent* projectile-velocity LUT below, which agrees exactly |
| `0x2044` / 8260       | `es_table[1]`: `peek(8260+this.dir)`               | y-offset LUT, raw `[1,2,1,0]` → **`[0,1,0,-1]`** |
| `0x2800` / 10240      | `enemy(x,y,n)`: `ind = 10240+(n-1)*16`             | **16-byte-per-enemy-type stat block**, 10 real types (n=1..10; n=11,12 all-zero/unused). Confirmed fields: `+0` sprite (128-208, valid gfx range), `+1`/`+2` two `es_table` indices (1-13, matching its 13 real entries), `+3` anim-frame-class `af` (0-3, matches the animation table's 4 classes), `+4..7` two timer ranges (21-255), `+8` hp multiplier (1-8), `+9` projectile sprite (0, 114, 116, or 120), `+11` speed×2 (0,1,2), `+12` solid flag — **always 0 across all 10 real types** (all enemies solid; a real finding, not a gap), `+10` unused/padding in every row |
| `0x2F80` / 12160      | `npal()`: `pal(ii,peek(12160+ii),1)`, `ii=1..15`   | **Custom base screen palette**: `[5,6,7,131,3,132,4,1,140,12,8,130,2,9,10]`. **4 of 15 values are ≥128** (131,132,140,130 → dark-bank offsets 3,4,12,2) — this is a real custom palette, not a same-standard-palette reorder. Directly reuses the `PALETTE_RGB565_DARK` extension just added to `celeste::renderer`/`celeste::data` for picozelda's `darken()` (indices 16-31 route through the dark bank) — no new renderer mechanism needed, just wire this table through `pal()` the same way |
| `0x5E00` / 24064      | `load_bin`/`save`: `sl = slot*64`, 3 slots         | Persistent save data (`cartdata("bram_blood_moon")`, then raw peek/poke — see byte layout in Phase 4) — starts zeroed, nothing to decode from the cart itself |
| `0x8000` / 32768      | `load_map`: `n = peek(32768 + n*14 + j)`           | **Room column-pattern table**, confirmed: pattern 0 = all-`1` (open floor), pattern 1 = all-`20` (solid border), patterns 2-5 show a clean diagonal wall→floor→wall gradient (`20,20,20,36,52,1,1,1,1,1,1,4,20,20`) — exactly the shape a deduplicated room-column compression table should produce |
| `0x8E00` / 36352      | `load_map`: `peek(36352 + i + offset)`, `offset = memx*288 + memy*18` | Per-room 16-column pattern-ID row — confirmed non-trivial, varied real layouts (e.g. room (7,5), the new-game spawn room: `[2,3,3,7,16,17,18,19,20,21,6,6,8,4,3,2]`) |
| `0x8E10` / 36368      | `load_map`'s return value: `peek(36368+offset)`    | Per-room byte stored as `p1`/`p2`, fed into `set_pal` as the draw-palette id — sampled rooms all returned `7` (palette `[0,13,14,3]`); expect variation across dungeons, not fully swept |
| `0xA200` / 41472      | `load_secret`: `ind = 41472 + loc*2`               | 2 bytes/room, confirmed sparse (~4 of 20 sampled rooms have a secret) with valid `n1` values (secret-type index) in range 0-7 seen, e.g. room 0 → `n1=7` (npc secret, hint text index `my+1`), matching `sec_table`'s bounds |
| `0xA400` / 41984      | `set_pal`: `pal(i,peek(41984+n*4+i))`, `i=0..3`    | Per-room draw-palette table, 16 ids × 4 bytes, **byte 0 is always `0`** (color 0 never remapped, matching `darken()`'s own convention of skipping color 0), bytes 1-3 vary per id and stay within 0-15 (nibble-decoded region, can't reach the dark bank — only the *base* screen palette above does) |
| `0xA440` / 42048      | `spawn`: `peek(42048 + n*2)` / `+1`                | 2 bytes/room, confirmed: mostly enemy-type 8 (a common enemy), 0 (none) in several rooms, distinct values (5,4) in specific rooms — plausible variety |
| `0xA640` / 42560      | `object.draw`: `ind = 42560+this.af*24+this.dir*6` | Animation lookup table, confirmed: `af` classes with real per-direction variation (e.g. af=0: sprite-offset/flip-h/flip-v differ per direction) alongside classes with **no** directional variation at all (af=1: identical `[0,0,0,1,0,0]` for all 4 directions) — a legitimate finding (non-directional sprites like blobs), not a decode error |

Also verified (found while starting Phase 6/8's `enemy(x,y,n)` port —
`blood_moon.p8:1090-1122`'s `lv = 1 + mget(flr(mx/2),flr(my/2)+18)`):
a genuine 8-wide (`mx/2`, mx=0..15) × 16-tall (`my/2+18`, my=0..15)
per-region difficulty table on the *static* map (rows 18-25, columns
0-7), values 0/1/2 (-> enemy level 1/2/3) forming coherent rectangular
zones — e.g. the top-left rooms are tier 1, a distinct 2×4 block
(my=4-7) is tier 2, confirming this is a real designed difficulty
gradient across the world map, not noise.

Also verified (found while starting Phase 7's `flag_tab[2]` port —
door-tile teleports, `blood_moon.p8:336-357`): `0xA000`/40960,
`peek(40960+room*2)`/`peek(40961+room*2)` — a sparse per-room
door-destination table (most rooms `0,0`; a handful of real entries,
e.g. room 15 -> `ml=87,mxy=150`, which decodes to the exact same room
(7,5) and tile (6,9) `new_game` itself spawns at — a "return to the
overworld entrance" door, consistent).

Also verified (found while starting Phase 8's `load_map` port, not caught
in the original Phase 0 sweep — the source's own animated-tile
substitution is more deeply nested than it first looked): `load_map`
checks `mget((i+mx)%16+32, j)` (columns 32-47, confirmed sparse/scattered
nonzero markers — room-column-specific "does this column have an
animated tile" flags) and, when set, re-maps the tile through a lookup
at `mget(x1+48,y1)` (key) / `mget(x1+49,y1)` and `mget(x1+49,y1+2)` (the
two animation-frame values, selected by `(i+j)%2` parity) — confirmed an
11-entry real table (indices 0-10; 11-15 all zero/unused), e.g. tile 38
alternates with 41/39, tile 22 with 23/69. Not yet fully implemented
(`load_map`'s port is still in progress) — flagging here so the *next*
session doesn't have to rediscover this sub-table from scratch.

Also: `in_map_table(y,input)` (`mget(64+i,2+y)`, columns 64-74, rows 2-4) and
the projectile-velocity LUT (`mget(64+dir,1)`/`mget(68+dir,1)`) read the
**map section itself** as data, not `peek`. Confirmed both: `in_map_table`
returns plausible small tile-id values (22-74 range); the projectile LUT
agrees exactly with the `0x2040`/`0x2044` direction-vector tables above
(`hsp=[1,0,-1,0]`, `vsp=[0,1,0,-1]`) — strong cross-validation that the
decode and the direction convention (0=right,1=down,2=left,3=up) are both
correct.

**Verification scripts** (committed alongside this plan, in this
directory): `extract_cart.py` (cart PNG → `gfx.bin`/`map.bin`/
`tile_flags.bin`, reuses picozelda's exact verified channel-order/nibble-
swap algorithm — **note the real algorithm is `byte = (b&3) | (g&3)<<2 |
(r&3)<<4 | (a&3)<<6`, channel order B,G,R,A, not the "obvious" R,G,B,A
guess** — this was a real, non-obvious bug picozelda's own extraction hit
and fixed; don't reintroduce it here by "simplifying") and `decode_mem.py`
(replicates `load_mem()`'s hex-string decode and prints every table above
directly from real bytes — rerun this any time a new address needs
checking, rather than guessing).

**Phase 4+ can now proceed** — every address load-bearing for the phases
below has a verified real value, not an assumed one.

## Blocking-loop inventory (decide the adaptation up front, not per-round)

picozelda's blocking-loop → async-tick/draw adaptation was worked out
piecemeal across many rounds (title screen, `movepboss`, and — very late —
`fancycls()`'s wipe, which needed a whole new `Wipe`/`WipeAction` mechanism
added mid-port). Blood Moon has **more** of these (11 found while reading),
so decide the shape for each before writing the corresponding feature:

| Source loop | Location | Proposed Rust shape |
|---|---|---|
| Save-slot select screen | `_init()`'s `repeat...until` | `GameState::TitleSelect`, per-frame `game_update` |
| `transition_out`/`transition_in` | diagonal line-sweep wipe, called on room-teleport-scale transitions (secret doors, item pickups triggering `flag_tab[2]`, dungeon entry) | Same `Wipe`/`WipeAction` deferred-transition shape just built for picozelda's `fancycls()` (`Wipe { step, action }`, resolved once `step` hits a total derived from the loop's real iteration count) — reuse the *pattern*, not the code (different visual: `line()` diagonal sweep, not horizontal `rectfill` stripes) |
| `scroll(ox,oy)` | room-to-room camera pan | Per-frame incremental state, same shape as picozelda's `do_scroll` (already proven) |
| `gameover()` | death screen | `GameState::GameOver` |
| `pause()` | inventory/pause menu | `GameState::Paused`, reads `item[]`/`i_ch`/`blood` |
| `cutscene()` | intro/outro narrative text | `GameState::Cutscene`, word-wrap-reveal state machine (note: the source's own word-wrap logic, `blood_moon.p8:1918-1947`, is intricate — port it literally, don't reimplement wrapping from scratch) |
| Dungeon-name banner | `sec_table[10]` | Transient blocking text-popup, same family as picozelda's `Text` entity |
| Boss-defeat silence-wait | `boss.df`: `while not silent() do ... end` | **No audio hardware** (established precedent every port in this codebase follows) — `silent()`/`stat(46+i)` checks real SFX channel state, meaningless here. Replace with a fixed frame count; document the chosen number and that it's an intentional approximation, not leave it implicit |
| `boss_cut()` | pre-boss camera pan (player moves up 12px over 12 frames, calling `_draw()` each step) | Per-frame incremental state (like `scroll`), *not* an instant net-effect apply — unlike picozelda's `movepboss` (which had no per-frame visual to preserve), this one is watched by the player as it happens |
| `item_cut()` | item-pickup fanfare wait | Same silence-wait problem as boss-defeat — fixed frame count |

## Full phase list

0. **Data archaeology** — see above. Blocking prerequisite for everything else.
1. **Skeleton** — `GameId::BloodMoon` as the next variant. Mirror picozelda's
   exact wiring (`host.rs`/`lib.rs`/`storage.rs`/`games.rs`/`alt_games.rs`),
   since this again shares `celeste::renderer`.
2. **Data extraction** — from Phase 0's verified findings: `gfx.bin`/
   `map.bin`/`tile_flags.bin` (cart PNG sections) plus the two extended-
   memory blobs from `load_mem()`'s decode, `include_bytes!`'d with
   bounds-checked accessor functions mirroring every verified `peek`/`mget`
   call site 1:1 (name each accessor after what Phase 0 confirmed it is,
   e.g. `enemy_stat(kind, field)`, not a generic `peek(addr)` passthrough —
   matches picozelda's `data.rs` accessor-function precedent).
3. **Platform wiring** — confirm `Pico8` trait reuse; resolve the palette
   question (Phase 0, item 4) and extend the renderer if a real custom-RGB
   table is needed; get the **60Hz update rate right from the start**
   (`_update60`, not `_update` — this game's own name for it removes the
   ambiguity picozelda had to rediscover the hard way: `FRAME_MS = 1000/60`,
   not `1000/30`).
4. **Core structs** — `Entity`/`EntityKind` enum replacing the Lua
   `object()`/`s_table`/`c_table` per-state-dispatch pattern (same
   translation precedent as Balmung's `Mob`/`MobKind` and picozelda's
   `Entity`/`EntityKind` — literal port of *behavior*, not literal port of
   *closures*), `Player`, and a `SaveData` struct mirroring the exact
   64-byte-per-slot layout: `sv_dat` (31 bytes × 8 bits = 248 flags, keep
   as a bitset matching the source's `to_bin`/`sub` packing, not expanded
   into 248 named booleans), `mhp`/`hp`/`money`/`arrows`/`bombs`/`blood`,
   8 `item[]` slots, room+tile location.
5. **Blocking-loop adaptations** — implement the shapes decided above.
6. **Entity behaviors** — enemies (13 AI functions in `es_table`, driven by
   Phase 0's verified enemy-stat table), 4 bosses (each with its own
   bespoke `s_table`/`c_table`, read literally — `boss_1`'s wall-building
   attack, `boss_2`'s jump-and-shield pattern, `boss_3`'s bounce-off-allies
   physics, `boss_4`'s multi-phase summon/fire pattern), pickups
   (`pup = {11,11,11,13,14}` weighted table — port the exact weights, not a
   "roughly similar" distribution), secrets (11 handler types in
   `sec_table`), items (sword/bomb/arrow/candle-fire/fireball/jump/dash via
   `ch_tab`, 7 entries).
7. **Player** — 9-state machine (`ps_tab`'s 9 entries: normal, sword,
   shield/hitstun, bomb, arrow, candle, fireball, jump, dash).
8. **World/room loading** — `load_map()`'s column-pattern decompression +
   "flavor tile"/"close buildings" post-processing passes, ported literally
   from the verified 0x8000/0x8E00 tables (these two post-processing loops
   are subtle rule-based tile touch-ups — read `in_map_table`'s exact
   membership semantics from real data, don't infer from variable names).
9. **Game state machine** — title-select/new-game/playing/paused/gameover/
   cutscene(intro+outro)/win, wired into `BloodMoonLive` + `host.rs`.
10. **Save/flash integration** — `PendingGameData::BloodMoonSave`,
    `storage.rs` key + array bump, matching the verified byte layout so a
    save round-trips identically to the source's own peek/poke.
11. **Polish/testing** — see below; this isn't a final catch-all phase, the
    practices in it apply *starting in Phase 4*, not just at the end.

## Testing strategy (bake in from Phase 4, not bolted on at the end)

picozelda's biggest bug (entity-pool corruption from mutating the pool
mid-iteration during a room transition) was invisible to targeted unit tests
across 10 rounds and only surfaced once a long simulated playthrough test
existed. This game's room-transition code (`dump()`/`spawn()`/`load_objs()`
all called from inside `_update60()`'s `mx != mx2` branch, `scroll()` also
directly mutating `earr` entity positions mid-loop) looks likely to hit the
exact same class of hazard. So:

- Add a long (tens of thousands of frames), semi-randomized simulated
  playthrough smoke test **as soon as a player + at least one room
  transition exist** (end of Phase 6-7ish), not deferred to a "polish"
  phase — check only for panics, entity-pool overflow, and "slot 0 is
  always the player," same contract as picozelda's version.
- Every ported function keeps a doc comment citing the literal
  `blood_moon.p8:LINE` range it came from (established convention across
  every port in this codebase) — makes later review able to check "does
  this Rust code actually match these lines" instead of trusting a summary.
- Pixel-exact / ground-truth comparison tests for any rendering primitive
  with a non-obvious source algorithm (the animation-lookup-table draw
  path, the column-pattern map decompression) — same technique that caught
  the `rectfill` off-screen-clamping bug in picozelda's `outline_sprite`
  rewrite.
- Never use a `peek`/`mget` table's assumed meaning in gameplay logic
  before Phase 0 has verified it against real decoded bytes — if Phase 0
  missed an address, verify it *then*, don't guess and move on.
- Run `cargo test -p supren-core -p supren-games`, `cargo xtask fmt`/
  `clippy`, and the embedded-target check after **every** phase, not just
  at the end — catches drift early instead of compounding it.

## Verification

- `cargo check -p supren-games` / `cargo test -p supren-games` after each
  phase.
- `cargo xtask clippy` / `cargo xtask fmt` clean.
- `cargo check -p supren --target thumbv8m.main-none-eabihf
  --no-default-features --features board-feather-rp2350,defmt-rtt-transport`
  after wiring changes.
- `cargo xtask check-licenses`.
- Real on-device play remains the single highest-value check this
  environment can't do itself — request it explicitly once a phase has a
  playable slice, don't wait until the whole port is "done."
