/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! One-shot NPC dialogue trigger tiles — port of `npcs.lua`.

use super::cutscenes::{CutsceneLine, CutsceneState};
use super::data;
use super::entity::{Collider, Entity, EntityIdx, EntityKind, EntityPool, layer};
use supren_no_panic::no_panic;

/// `npcs.lua`'s own trailing padding — always appended to the dialogue
/// line for `#line`-based reveal/pause timing (never rendered, it's
/// always blank space). Counted directly from the source
/// (`txt .. "                                        "`): exactly 40
/// trailing spaces.
const NPC_TEXT_PADDING_LEN: usize = 40;

/// `create_npc(x, y)`. `x, y` are room-local pixel coordinates
/// (`maps.lua`'s `read_map` passes the tile's own `gx, gy`).
#[no_panic]
pub fn create_npc(pool: &mut EntityPool, x: f32, y: f32) -> Option<EntityIdx> {
    let mut e = Entity::new(x, y, -1);
    e.collider = Some(Collider::new(16.0, layer::SLASH).colliding_with(&[layer::PLAYER]));
    e.kind = EntityKind::Npc { saw_text: false };
    pool.spawn(e)
}

/// `(x == 84 or x == 124) and not ending` — the `ending` half (a
/// whole-game end-montage state) isn't modeled yet (Phase 9), so this
/// only covers ordinary gameplay; AND this with `!ending` once that
/// state exists.
#[no_panic]
pub fn npc_creation_stops_music(x: f32) -> bool {
    x == 84.0 || x == 124.0
}

/// PICO-8's monospaced system font: 4px advance per character (matches
/// `pico8::renderer`'s own `print` — `cx += 4` unconditionally). The
/// source measures dialogue width via a side-effecting
/// `print(txt, 0, 0)` call (PICO-8's `print` returns the cursor's final
/// x position) purely to read that return value back — computed
/// directly here instead, since the width is pure string math (last
/// line's length, PICO-8 `print`'s cursor resets to the start x on
/// `\n` and the measurement only cares about the final line).
#[no_panic]
fn measure_text_width(text: &str) -> f32 {
    let start = text.bytes().rposition(|b| b == b'\n').map_or(0, |i| i + 1);
    let last_line = text.get(start..).unwrap_or(text);
    last_line.len() as f32 * 4.0
}

/// `mid(a, b, c)`: PICO-8's median-of-three (not a plain clamp when
/// `a > c`, though every real call site here has `a <= c`).
#[no_panic]
fn p8_mid(a: f32, b: f32, c: f32) -> f32 {
    if (a <= b && b <= c) || (c <= b && b <= a) {
        b
    } else if (b <= a && a <= c) || (c <= a && a <= b) {
        a
    } else {
        c
    }
}

/// `gm.col_on_collision_enter`, for an NPC that hasn't shown its text
/// yet: builds the one-shot dialogue cutscene, or `None` if there's no
/// dialogue line for this NPC's room-local x (matches the source
/// silently doing nothing useful in that case — see `data::npc_dialogue`'s
/// own doc comment). Caller is responsible for setting `saw_text = true`
/// on the NPC entity once this returns `Some`.
#[no_panic]
pub fn touch_npc(x: f32, y: f32) -> Option<CutsceneState> {
    let txt = data::npc_dialogue(x as i32)?;
    let x_len = measure_text_width(txt);
    let box_x = p8_mid(2.0, x - x_len, 128.0 - x_len);
    let box_y = y + 8.0;
    let lines = [
        CutsceneLine::new(txt).with_padding(NPC_TEXT_PADDING_LEN),
        CutsceneLine::new(" "),
    ];
    // `run_cutscene("", "3", {...}, nil, {box_x, box_y})`: colors == "3"
    // -> `freezes_player = false`; `true_loc` overrides `locations`
    // entirely with this single (speaker-1-only) position.
    Some(CutsceneState::new(
        [(box_x, box_y), (0.0, 0.0)],
        [3, 0],
        &lines,
        false,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_npc_starts_unshown() {
        let mut pool = EntityPool::new();
        let idx = create_npc(&mut pool, 20.0, 40.0).unwrap();
        let e = pool.get(idx).unwrap();
        assert!(matches!(e.kind, EntityKind::Npc { saw_text: false }));
    }

    #[test]
    fn npc_creation_stops_music_only_at_known_positions() {
        assert!(npc_creation_stops_music(84.0));
        assert!(npc_creation_stops_music(124.0));
        assert!(!npc_creation_stops_music(20.0));
    }

    #[test]
    fn touch_npc_at_known_dialogue_position_builds_cutscene() {
        let cutscene = touch_npc(20.0, 40.0).expect("x=20 has a known dialogue line");
        assert!(
            !cutscene.freezes_player,
            "NPC chat must not freeze the player"
        );
        assert_eq!(
            cutscene.current_text(),
            &data::npc_dialogue(20).unwrap()[..2]
        );
    }

    #[test]
    fn touch_npc_at_unknown_position_returns_none() {
        assert!(touch_npc(21.0, 40.0).is_none());
    }

    #[test]
    fn measure_text_width_uses_last_line_after_newline() {
        assert_eq!(measure_text_width("ab"), 8.0);
        assert_eq!(
            measure_text_width("abcd\nab"),
            8.0,
            "must measure only the last line"
        );
    }

    #[test]
    fn p8_mid_clamps_within_normal_ordered_bounds() {
        assert_eq!(p8_mid(2.0, 50.0, 100.0), 50.0);
        assert_eq!(p8_mid(2.0, -10.0, 100.0), 2.0);
        assert_eq!(p8_mid(2.0, 200.0, 100.0), 100.0);
    }
}
