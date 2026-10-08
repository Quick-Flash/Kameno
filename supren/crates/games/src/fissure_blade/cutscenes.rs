/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Shared typewriter-text cutscene system — port of `cutscenes.lua`'s
//! `run_cutscene`. Drives NPC one-liners (`npcs.rs`) and, later, the
//! finale's transition/ending cutscenes (Phase 9) — both just build a
//! [`CutsceneState`] and call [`CutsceneState::tick`] once per frame.
//!
//! The source's `run_cutscene` is itself a `start_coroutine`-registered
//! Lua coroutine (independent of any one gameobject's `update()`, same
//! family of translation problem as the player's death sequence and
//! boss attack choreography) — ported the same way: a `step`-shaped
//! state (here, "which line" + "how many characters revealed" + a frame
//! countdown) advanced one call per frame, not a generic coroutine.
//!
//! **`plr.dying = colors ~= "3"`**: the source freezes the player for
//! any cutscene *except* the single-color-`"3"` NPC one-liners, by
//! reusing the same flag a real death sets. This module only exposes
//! that as [`CutsceneState`]'s `freezes_player` field / the
//! `freezes_player` constructor argument — applying it to the player's
//! own `dying` flag (without also marking a death sequence active) is
//! the caller's job; see `player.rs`'s own `dying` field doc comment for
//! why those two are deliberately kept separate in this port.

use crate::pico8::Pico8;
use supren_no_panic::no_panic;

pub const MAX_SPEAKERS: usize = 2;
/// The largest real call site (`bosses.lua`'s `final_boss_transition_cutscene`,
/// its first-time-through branch) has 11 lines.
pub const MAX_LINES: usize = 11;

/// One `cutscene.lines[k]` entry: `{text}` or `{text, speaker}`.
#[derive(Clone, Copy, Debug)]
pub struct CutsceneLine {
    pub text: &'static str,
    /// Extra trailing (always-blank) length included in the source's own
    /// `#line` for reveal/pause timing only (`txt .. "   ...   "`) — never
    /// actually rendered, since it's always spaces. `0` for lines with no
    /// padding suffix in the source.
    pub padding_len: usize,
    /// `None` = keep whatever speaker was active for the previous line
    /// (the source's `if cutscene.lines[k][2] then speaker = ... end`).
    pub speaker: Option<u8>,
}

impl CutsceneLine {
    #[no_panic]
    pub const fn new(text: &'static str) -> Self {
        Self {
            text,
            padding_len: 0,
            speaker: None,
        }
    }

    #[no_panic]
    pub const fn with_padding(mut self, padding_len: usize) -> Self {
        self.padding_len = padding_len;
        self
    }

    #[no_panic]
    pub const fn with_speaker(mut self, speaker: u8) -> Self {
        self.speaker = Some(speaker);
        self
    }

    #[no_panic]
    fn full_len(&self) -> usize {
        self.text.len() + self.padding_len
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Revealing,
    Pausing,
    Done,
}

/// One frame's worth of side effects a caller needs to react to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CutsceneEvents {
    /// The whole cutscene just finished (`finish_fcn()` in the source —
    /// which callback that means is the caller's own business; NPC
    /// dialogue's `finish_fcn` is `nil`, i.e. nothing).
    pub finished: bool,
}

pub struct CutsceneState {
    locations: [(f32, f32); MAX_SPEAKERS],
    colors: [u8; MAX_SPEAKERS],
    lines: heapless::Vec<CutsceneLine, MAX_LINES>,
    /// `plr.dying = colors ~= "3"` — see this module's own doc comment.
    pub freezes_player: bool,
    line_idx: usize,
    speaker: u8,
    /// Mirrors the source's own `k2` for-loop variable exactly (1-indexed,
    /// stepping by 3) rather than a derived "characters revealed" count,
    /// so the loop-bound edge case (very short lines never reveal their
    /// last 0-2 characters — see this module's own reasoning, harmless
    /// here since every real line ends in padding/whitespace) falls out
    /// naturally instead of needing special-casing.
    k2: usize,
    /// The source's `for k2=1,#line,3` loop calls `yield(1)` after
    /// *every* body execution, including the last — the loop-exit check
    /// only happens on the following resume. This flags that the reveal
    /// body has already run for the last time and the next [`tick`] is
    /// that follow-up resume (no further `txt` change, just the
    /// loop-exit branch into `yield(#line*1.5)`). Without this, the port
    /// would fold the final reveal step and the pause-transition into
    /// one tick, dropping that mandatory trailing `yield(1)` frame.
    loop_exited: bool,
    wait: i32,
    phase: Phase,
    pub x: f32,
    pub y: f32,
    pub color: u8,
    txt_end: usize,
}

impl CutsceneState {
    /// `run_cutscene(locations, colors, lines, finish_fcn, true_loc)`.
    /// `locations`/`colors` are already the *parsed* per-speaker arrays
    /// (the source's `split(locations)`/`split(colors)` on a comma
    /// string) — `true_loc`'s override is just the caller passing its
    /// own `locations` directly instead of parsing a string (NPC
    /// dialogue never has real multi-speaker locations to parse).
    /// Starts already one tick advanced, matching `start_coroutine`'s
    /// own synchronous first `coresume` (the first 2 characters of line
    /// 1 are revealed the same frame the cutscene starts, not the next).
    #[no_panic]
    pub fn new(
        locations: [(f32, f32); MAX_SPEAKERS],
        colors: [u8; MAX_SPEAKERS],
        lines: &[CutsceneLine],
        freezes_player: bool,
    ) -> Self {
        let mut owned = heapless::Vec::new();
        for l in lines {
            let _ = owned.push(*l);
        }
        let mut s = Self {
            locations,
            colors,
            lines: owned,
            freezes_player,
            line_idx: 0,
            speaker: 1,
            k2: 1,
            loop_exited: false,
            wait: 0,
            phase: Phase::Revealing,
            x: 0.0,
            y: 0.0,
            color: 7,
            txt_end: 0,
        };
        s.begin_line(0);
        s.tick();
        s
    }

    #[no_panic]
    fn begin_line(&mut self, idx: usize) {
        let Some(line) = self.lines.get(idx).copied() else {
            self.phase = Phase::Done;
            return;
        };
        if let Some(sp) = line.speaker {
            self.speaker = sp;
        }
        // Every real call site passes 1 or 2 (there are only MAX_SPEAKERS
        // == 2 speaker slots), but `speaker` comes in as a bare `u8` with
        // no validation at `with_speaker()`. An authoring slip (0, or
        // MAX_SPEAKERS+1) would otherwise underflow/overflow this into an
        // out-of-bounds `locations`/`colors` index — a device-crashing
        // panic under panic = "immediate-abort" over a typo in cutscene
        // content. Clamp instead of trusting it.
        let si = (self.speaker.clamp(1, MAX_SPEAKERS as u8) - 1) as usize;
        (self.x, self.y) = self.locations[si];
        self.color = self.colors[si];
        self.k2 = 1;
        self.loop_exited = false;
        self.txt_end = 0;
        self.wait = 0;
        self.phase = Phase::Revealing;
    }

    /// The text to draw this frame (already truncated to the revealed
    /// prefix — padding is never part of this, it's always blank).
    #[no_panic]
    pub fn current_text(&self) -> &str {
        self.lines
            .get(self.line_idx)
            .map(|l| l.text.get(..self.txt_end).unwrap_or(l.text))
            .unwrap_or("")
    }

    #[no_panic]
    pub fn is_done(&self) -> bool {
        self.phase == Phase::Done
    }

    /// One frame of `cutscene.run`'s coroutine body.
    #[no_panic]
    pub fn tick(&mut self) -> CutsceneEvents {
        let mut ev = CutsceneEvents::default();
        if self.phase == Phase::Done {
            return ev;
        }
        if self.wait > 0 {
            self.wait -= 1;
            return ev;
        }
        let Some(line) = self.lines.get(self.line_idx).copied() else {
            self.phase = Phase::Done;
            ev.finished = true;
            return ev;
        };
        match self.phase {
            Phase::Revealing if !self.loop_exited => {
                // `cutscene.txt = sub(line,1,k2+1); yield(1)` — runs for
                // every iteration, including the last; whether the loop
                // continues or not is only decided on the *next* resume.
                self.txt_end = (self.k2 + 1).min(line.text.len());
                self.wait = 1;
                if self.k2 + 3 <= line.full_len() {
                    self.k2 += 3;
                } else {
                    self.loop_exited = true;
                }
            }
            Phase::Revealing => {
                // The resume after the final `yield(1)`: the `for` loop's
                // condition just failed, so it falls straight through to
                // `yield(#line*1.5)` with no further `txt` change.
                self.phase = Phase::Pausing;
                self.wait = supren_math::ceil(line.full_len() as f32 * 1.5) as i32;
            }
            Phase::Pausing => {
                let next = self.line_idx + 1;
                if next >= self.lines.len() {
                    self.phase = Phase::Done;
                    ev.finished = true;
                } else {
                    self.line_idx = next;
                    self.begin_line(next);
                }
            }
            Phase::Done => unreachable!(),
        }
        ev
    }
}

/// `\^o0ff` (PICO-8 P8SCII control code, added in 0.2.7): outline color 0
/// (black), all 8 neighbor directions — every text draw in this game's
/// source is prefixed with this exact code. The shared `Pico8::print`
/// this platform's other 5 games use doesn't parse P8SCII control codes
/// (none of them need to), so rather than teaching the shared renderer
/// game-specific escape sequences, this draws the same visual result
/// directly: the text once per neighbor offset in `outline_col`, then once
/// more centered in `col`. PICO-8 advances newline rows by 6 pixels; calling
/// `print` once per line preserves that spacing on this renderer.
#[no_panic]
pub fn print_outlined(
    screen: &mut impl Pico8,
    text: &str,
    x: i32,
    y: i32,
    col: i32,
    outline_col: i32,
) {
    for (line, line_y) in crate::text_ext::split_byte(text, b'\n').zip((0..).map(|n| y + n * 6)) {
        screen.print_outlined(line, x, line_y, col, outline_col);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn npc_style_lines() -> [CutsceneLine; 2] {
        [
            CutsceneLine::new("hi").with_padding(40),
            CutsceneLine::new(" "),
        ]
    }

    #[test]
    fn first_tick_is_already_applied_at_construction() {
        let s = CutsceneState::new(
            [(10.0, 20.0), (0.0, 0.0)],
            [3, 0],
            &npc_style_lines(),
            false,
        );
        assert_eq!(s.current_text(), "hi");
        assert_eq!((s.x, s.y), (10.0, 20.0));
        assert_eq!(s.color, 3);
    }

    #[test]
    fn short_line_reveals_fully_when_shorter_than_one_reveal_tick() {
        // "hi" is 2 chars; k2=1 -> txt_end=min(2, 2)=2, already the full text.
        let s = CutsceneState::new([(0.0, 0.0), (0.0, 0.0)], [3, 0], &npc_style_lines(), false);
        assert_eq!(s.current_text(), "hi");
    }

    #[test]
    fn advances_to_second_line_and_finishes() {
        let mut s = CutsceneState::new([(0.0, 0.0), (0.0, 0.0)], [3, 0], &npc_style_lines(), false);
        let mut saw_finished = false;
        for _ in 0..200 {
            let ev = s.tick();
            if ev.finished {
                saw_finished = true;
                break;
            }
        }
        assert!(saw_finished, "must eventually finish");
        assert!(s.is_done());
    }

    #[test]
    fn freezes_player_flag_is_carried_through() {
        let lines = [CutsceneLine::new("x")];
        let frozen = CutsceneState::new([(0.0, 0.0); 2], [4, 14], &lines, true);
        assert!(frozen.freezes_player);
        let not_frozen = CutsceneState::new([(0.0, 0.0); 2], [3, 0], &lines, false);
        assert!(!not_frozen.freezes_player);
    }

    #[test]
    fn speaker_persists_across_lines_without_override() {
        let lines = [
            CutsceneLine::new("a").with_speaker(2),
            CutsceneLine::new("b"), // no override -> stays speaker 2
        ];
        let mut s = CutsceneState::new([(1.0, 1.0), (2.0, 2.0)], [4, 14], &lines, true);
        assert_eq!((s.x, s.y), (2.0, 2.0));
        // Drain line 1 (speaker 2's location) fully.
        for _ in 0..50 {
            if s.tick().finished || s.line_idx == 1 {
                break;
            }
        }
        assert_eq!(
            (s.x, s.y),
            (2.0, 2.0),
            "line 2 must keep speaker 2's location"
        );
    }

    #[test]
    fn pause_duration_scales_with_full_line_length() {
        let short = [CutsceneLine::new("ab")];
        let mut s_short = CutsceneState::new([(0.0, 0.0); 2], [3, 0], &short, false);
        let mut short_ticks_to_finish = 0;
        loop {
            short_ticks_to_finish += 1;
            if s_short.tick().finished {
                break;
            }
        }

        let long = [CutsceneLine::new("ab").with_padding(40)];
        let mut s_long = CutsceneState::new([(0.0, 0.0); 2], [3, 0], &long, false);
        let mut long_ticks_to_finish = 0;
        loop {
            long_ticks_to_finish += 1;
            if s_long.tick().finished {
                break;
            }
        }
        assert!(
            long_ticks_to_finish > short_ticks_to_finish,
            "padding must extend the pause after the line finishes revealing"
        );
    }
}
