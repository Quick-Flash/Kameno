/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! NPCs (phase 5c) — verbatim port of `balmung.lua`'s `NPC(sp,dialogs,
//! loop,name)` constructor (balmung.lua:2398-2434) plus every
//! `spawntiles[...]` NPC spawn site's own dialog data
//! (balmung.lua:2436-2551).
//!
//! **`Andrea` (tile 161) is the one dynamic-dialog case**: the source
//! picks one of four dialog tables based on which keystones are
//! already in `keys` *at spawn time* (balmung.lua:2436-2463), not
//! re-evaluated afterward. `andrea_161_new` takes the three
//! `has_key_*` booleans as plain parameters (the phase-7 caller reads
//! them from `BalmungSaveData::has_key`) and resolves the table once,
//! storing the result on `Mob::npc_dialog` — every other NPC's dialog
//! table is a plain `const`.
//!
//! **Deferred to phase 7**: `StartDialog`'s actual display (this
//! module only returns `(lines, speaker)` from `npc_on_interact`, the
//! same shape `BossTransition::start_dialog`/`PlayerTransition` use)
//! and the `Interact()` proximity/dispatch scan itself (balmung.lua:364-373,
//! which mob is close enough and has `OnInteract` — that's a whole-
//! mob-list query, phase 7's job, matching `player_update`'s existing
//! `interact` callback parameter).

use super::camera::Camera;
use super::mob::{Mob, MobKind};
use super::tic80::Tic80;
use supren_no_panic::no_panic;

/// balmung.lua:2398-2408's own-field setup shared by every NPC.
/// `sprite<160` NPCs (portraits/gravestones/journals) start
/// `over=true` (no "!" indicator, since they only ever show one static
/// inspection, not evolving dialog) — matches `s.over=sp<160`.
#[no_panic]
fn npc_new(
    tile_id: u8,
    sprite: i32,
    pages: &'static [&'static [&'static str]],
    loop_dialog: bool,
    name: &'static str,
    x: f32,
    y: f32,
) -> Mob {
    let mut m = Mob::new(MobKind::Npc(tile_id), x, y);
    m.enemy = false;
    m.sp = sprite;
    m.name = name;
    m.range = 10000;
    m.over = sprite < 160;
    m.loop_dialog = loop_dialog;
    m.npc_dialog = Some(pages);
    m
}

/// balmung.lua:2409-2419 `NPC.OnInteract`. Returns the dialog page to
/// show and this NPC's name, matching `StartDialog(dialogs[s.dpos],15,
/// s.name)`'s two content arguments (the color argument, always `15`,
/// isn't part of the return value — every dialog call site in this
/// project uses the same fixed color).
#[no_panic]
pub fn npc_on_interact(m: &mut Mob) -> (&'static [&'static str], &'static str) {
    let pages = m.npc_dialog.unwrap_or(&[]);
    let len = pages.len() as i32;
    if len <= 0 {
        return (&[], m.name);
    }
    if m.loop_dialog {
        m.dpos = (m.dpos % len) + 1;
    } else {
        m.dpos = (m.dpos + 1).min(len);
    }
    if m.dpos == len {
        m.over = true;
    }
    (
        pages.get((m.dpos - 1) as usize).copied().unwrap_or(&[]),
        m.name,
    )
}

/// balmung.lua:2420-2430 `NPC.Draw`.
#[no_panic]
pub fn npc_draw(m: &mut Mob, tic: &mut impl Tic80, cam: &Camera, frame: u64, player_x: f32) {
    if frame % 30 == 1 && m.sp >= 160 {
        m.npc_flip = if player_x < m.x { 1 } else { 0 };
    }
    cam.sprc(tic, 321, m.x - 4.0, m.y - 3.0, 0, 1, 0, 0, 1, 1);
    cam.sprc(tic, m.sp, m.x - 4.0, m.y - 6.0, 0, 1, m.npc_flip, 0, 1, 1);
    if !m.over {
        cam.sprc(
            tic,
            282 + ((frame / 20) % 4) as i32,
            m.x + 2.0,
            m.y - 15.0,
            0,
            1,
            0,
            0,
            1,
            1,
        );
    }
}

/// balmung.lua:2436-2463 `spawntiles[161]` — the one dynamic-dialog
/// NPC. The Lua nesting only checks 158/157 *inside* the 159 branch
/// (checking 157 alone, without 159 and 158 already true, has no
/// effect) — preserved here as genuine nested `if`s, not flattened,
/// since flattening would change which combination wins.
#[no_panic]
pub fn andrea_161_new(
    has_key_157: bool,
    has_key_158: bool,
    has_key_159: bool,
    x: f32,
    y: f32,
) -> Mob {
    let pages: &'static [&'static [&'static str]] = if has_key_159 {
        if has_key_158 {
            if has_key_157 {
                &[&[
                    "It appears you've acquired the keystones.",
                    "In the eyes of the gods, you are blessed.",
                    "Your final quarry lies to the east, beyond the gates.",
                    "I wish you luck.",
                ]]
            } else {
                &[&[
                    "You've done well to find two keystones.",
                    "There is a red mountain to the west of here.",
                    "I will meet you at its base.",
                ]]
            }
        } else {
            &[&[
                "...I see you've learned a bit more.",
                "Northeast of here, there is a lush forest.",
                "I believe you might find her there.",
            ]]
        }
    } else {
        &[
            &[
                "Hail, traveler.",
                "What brings you to this accursed isle?",
                ".........",
                "To the east of here, there lies a great city.",
                "...or what remains of one, at least.",
                "You will find your answers there.",
            ],
            &[
                "...They... he wronged us all.  ",
                "It's too late to mend what remains.  I know that.",
                "But perhaps you'll find closure in the east...",
            ],
        ]
    };
    npc_new(161, 161, pages, false, "Andrea", x, y)
}

const ANDREA_163_DIALOG: &[&[&str]] = &[
    &[
        "Hail, traveler.",
        "There are rumors of a scholar who lives on the mountain.",
        "But there's a guardian at the peak.",
        "The climb will not be easy.",
    ],
    &[
        "I've seen it destroy anything that gets too close.",
        "If you intend to climb, best be prepared.",
    ],
    &[
        "What of the scholar?",
        "I've heard they specialize in mechanics.",
        "I wonder if those golems are their legacy...",
    ],
];

/// balmung.lua:2465-2475 `spawntiles[163]`.
#[no_panic]
pub fn andrea_163_new(x: f32, y: f32) -> Mob {
    npc_new(163, 161, ANDREA_163_DIALOG, true, "Andrea", x, y)
}

const JOSIAH_165_DIALOG: &[&[&str]] = &[
    &[
        "...h-Hello, t-traveler...",
        "...I've been researching the crystals of the isle...",
        "...the results are these potions...",
        "...would you like to buy some?...",
    ],
    &[
        "...the red one will let you heal on your own... ",
        "...whereas the green one will make you less tired...",
    ],
];

/// balmung.lua:2477-2484 `spawntiles[165]`.
#[no_panic]
pub fn josiah_165_new(x: f32, y: f32) -> Mob {
    npc_new(165, 162, JOSIAH_165_DIALOG, false, "Josiah", x, y)
}

const ERIL_166_DIALOG: &[&[&str]] = &[
    &["Greetings, wanderer.", "Want to buy anything?"],
    &["I haven't got all day, you know..."],
];

/// balmung.lua:2486-2490 `spawntiles[166]`.
#[no_panic]
pub fn eril_166_new(x: f32, y: f32) -> Mob {
    npc_new(166, 166, ERIL_166_DIALOG, true, "Eril", x, y)
}

const ERIL_167_DIALOG: &[&[&str]] = &[
    &[
        "Greetings, wanderer.",
        "Been a long time since anyone's visited these ruins.",
        "After all these years, it only seems like yesterday...",
    ],
    &[
        "You're in search of the traitor, right?",
        "The castle lies north of here.  Good luck getting there.",
        "You'll find him waiting for you.",
    ],
];

/// balmung.lua:2492-2499 `spawntiles[167]`.
#[no_panic]
pub fn eril_167_new(x: f32, y: f32) -> Mob {
    npc_new(167, 166, ERIL_167_DIALOG, true, "Eril", x, y)
}

const RODERICK_168_DIALOG: &[&[&str]] = &[
    &[
        "Hail, comrade!",
        "There's a strong foe just north of here.",
        "My shield kept me alive, thankfully.",
    ],
    &[
        "'Twas some sort of...mechanism?",
        "Sometimes, 'twould cause the ground to erupt!",
        "It's often a good idea to keep your shield up.",
    ],
];

/// balmung.lua:2501-2508 `spawntiles[168]`.
#[no_panic]
pub fn roderick_168_new(x: f32, y: f32) -> Mob {
    npc_new(168, 168, RODERICK_168_DIALOG, true, "Roderick", x, y)
}

const RODERICK_169_DIALOG: &[&[&str]] = &[
    &[
        "Hail, comrade!",
        "I've done a bit of scouting ahead.",
        "The forest path to the north looks quite promising!",
    ],
    &[
        "Just between us, I've heard rumors.",
        "Something about a huntress from the old kingdom?",
        "...well, no matter! Keep your guard up.",
    ],
];

/// balmung.lua:2510-2517 `spawntiles[169]`.
#[no_panic]
pub fn roderick_169_new(x: f32, y: f32) -> Mob {
    npc_new(169, 168, RODERICK_169_DIALOG, true, "Roderick", x, y)
}

/// balmung.lua:2520-2529 the five single-page portrait/gravestone
/// NPCs (tiles 146,147,148,149,151) — each needs its own `'static`
/// dialog slice, so each gets its own thin constructor below rather
/// than a shared helper.
///
/// balmung.lua:2520-2521 `spawntiles[146]`.
#[no_panic]
pub fn portrait_146_new(x: f32, y: f32) -> Mob {
    const DIALOG: &[&[&str]] = &[&["\"Eris, Master Huntress.\""]];
    npc_new(146, 146, DIALOG, true, "", x, y)
}

/// balmung.lua:2522-2523 `spawntiles[147]`.
#[no_panic]
pub fn portrait_147_new(x: f32, y: f32) -> Mob {
    const DIALOG: &[&[&str]] = &[&["\"Melchior, Scholar and Vizier.\""]];
    npc_new(147, 147, DIALOG, true, "", x, y)
}

/// balmung.lua:2524-2525 `spawntiles[148]`.
#[no_panic]
pub fn portrait_148_new(x: f32, y: f32) -> Mob {
    const DIALOG: &[&[&str]] = &[&["\"Siegfried, Protector of the King.\""]];
    npc_new(148, 148, DIALOG, true, "", x, y)
}

/// balmung.lua:2526-2527 `spawntiles[149]`.
#[no_panic]
pub fn portrait_149_new(x: f32, y: f32) -> Mob {
    const DIALOG: &[&[&str]] = &[&["The inscription was smashed."]];
    npc_new(149, 149, DIALOG, true, "", x, y)
}

/// balmung.lua:2528-2529 `spawntiles[151]`.
#[no_panic]
pub fn portrait_151_new(x: f32, y: f32) -> Mob {
    const DIALOG: &[&[&str]] = &[&["\"Ben, the Just.\"."]];
    npc_new(151, 151, DIALOG, true, "", x, y)
}

const JOURNAL_150_DIALOG: &[&[&str]] = &[
    &[
        "You find a torn journal on the body.",
        "\"...stole the sapphire key...\"",
        "\"...the others are protected somewhere to the west...\"",
    ],
    &[
        "Page 2",
        "\"...Eris...forest glade...riverbank...\"",
        "\"...They say she's gone mad...\"",
    ],
    &[
        "Page 3",
        "\"...on a mountaintop...\"",
        "\"...guarded by his creations...\"",
    ],
];

/// balmung.lua:2531-2540 `spawntiles[150]`.
#[no_panic]
pub fn journal_150_new(x: f32, y: f32) -> Mob {
    npc_new(150, 150, JOURNAL_150_DIALOG, true, "", x, y)
}

const JOURNAL_152_DIALOG: &[&[&str]] = &[
    &[
        "You find a torn journal on the body.",
        "\"...designs progressing well...\"",
        "\"...arcane arms integrated successfully...\"",
    ],
    &[
        "Page 2",
        "\"...the madman...my work corrupted...\"",
        "\"...Siegfried has no idea what he's set in motion...\"",
    ],
    &[
        "Page 3",
        "\"...she's no help either...\"",
        "\"...no longer listens to reason...\"",
    ],
];

/// balmung.lua:2542-2551 `spawntiles[152]`.
#[no_panic]
pub fn journal_152_new(x: f32, y: f32) -> Mob {
    npc_new(152, 152, JOURNAL_152_DIALOG, true, "", x, y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::balmung::renderer::{Tic80Screen, Tic80State};

    #[test]
    fn andrea_161_picks_default_dialog_with_no_keys() {
        let m = andrea_161_new(false, false, false, 0.0, 0.0);
        assert_eq!(m.npc_dialog.unwrap().len(), 2);
        assert!(!m.loop_dialog);
    }

    #[test]
    fn andrea_161_key_157_alone_does_not_change_dialog() {
        // Lua only checks key 157/158 *inside* the key-159 branch —
        // having 157 without 159 must fall through to the default.
        let with_only_157 = andrea_161_new(true, false, false, 0.0, 0.0);
        let with_none = andrea_161_new(false, false, false, 0.0, 0.0);
        assert_eq!(
            with_only_157.npc_dialog.unwrap()[0],
            with_none.npc_dialog.unwrap()[0]
        );
    }

    #[test]
    fn andrea_161_all_keys_picks_final_dialog() {
        let m = andrea_161_new(true, true, true, 0.0, 0.0);
        let pages = m.npc_dialog.unwrap();
        assert_eq!(pages.len(), 1);
        assert!(pages[0][0].contains("acquired the keystones"));
    }

    #[test]
    fn andrea_161_only_159_picks_intermediate_dialog() {
        let m = andrea_161_new(false, false, true, 0.0, 0.0);
        let pages = m.npc_dialog.unwrap();
        assert!(pages[0][0].contains("learned a bit more"));
    }

    #[test]
    fn npc_on_interact_non_looping_stops_at_last_page() {
        let mut m = josiah_165_new(0.0, 0.0);
        let (p1, name) = npc_on_interact(&mut m);
        assert_eq!(name, "Josiah");
        assert_eq!(p1[0], "...h-Hello, t-traveler...");
        assert!(!m.over);
        let (p2, _) = npc_on_interact(&mut m);
        assert_eq!(p2[0], "...the red one will let you heal on your own... ");
        assert!(m.over, "reached last page, `over` should now be set");
        // Further interactions clamp at the last page (non-looping).
        let (p3, _) = npc_on_interact(&mut m);
        assert_eq!(p3[0], p2[0]);
    }

    #[test]
    fn npc_on_interact_looping_wraps_back_to_first_page() {
        let mut m = eril_166_new(0.0, 0.0);
        let (_p1, _) = npc_on_interact(&mut m);
        let (_p2, _) = npc_on_interact(&mut m);
        assert!(m.over);
        let (p3, _) = npc_on_interact(&mut m);
        assert_eq!(p3[0], "Greetings, wanderer.", "loop should wrap to page 1");
    }

    #[test]
    fn portrait_npcs_start_already_over() {
        let m = portrait_146_new(0.0, 0.0);
        assert!(m.over, "sprite<160 NPCs start with no `!` indicator");
    }

    #[test]
    fn npc_draw_flips_toward_player() {
        let mut state = Tic80State::new();
        let mut tic = Tic80Screen::state_only(&mut state);
        let cam = Camera::new(0.0, 0.0);
        let mut m = eril_166_new(100.0, 100.0);
        npc_draw(&mut m, &mut tic, &cam, 1, 50.0); // player to the west
        assert_eq!(m.npc_flip, 1);
        npc_draw(&mut m, &mut tic, &cam, 31, 150.0); // player to the east
        assert_eq!(m.npc_flip, 0);
    }

    /// `npc_draw` sets `m.npc_flip` (a direct `=`, not an accumulate),
    /// gated only on `frame` and `player_x`/`m.x` — all frame-constant
    /// under strip rendering (nothing mutates them between the several
    /// draw calls one frame makes). Checked the same way `player_draw`'s
    /// similar-looking mutations were in this project's draw/update
    /// purity pass (see `project-balmung-draw-side-effects` memory):
    /// repeated same-frame calls just re-set the same value, so this
    /// doesn't need to move to an `*_update` fn. Proven directly rather
    /// than trusting the reasoning alone.
    #[test]
    fn npc_draw_flip_is_stable_across_repeated_calls_within_one_frame() {
        let mut state = Tic80State::new();
        let mut tic = Tic80Screen::state_only(&mut state);
        let cam = Camera::new(0.0, 0.0);
        let mut m = eril_166_new(100.0, 100.0);
        npc_draw(&mut m, &mut tic, &cam, 1, 50.0);
        let flip_after_one_call = m.npc_flip;
        npc_draw(&mut m, &mut tic, &cam, 1, 50.0);
        assert_eq!(m.npc_flip, flip_after_one_call);
    }
}
