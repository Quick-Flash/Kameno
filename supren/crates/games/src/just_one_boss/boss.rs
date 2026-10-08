/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Boss (Magic Mirror) core logic — spawning, appearance, expression/pose
//! management, cancel_everything, return_to_ready_position, apply_colors.
//!
//! Attack patterns (throw_cards, shoot_lasers, etc.) belong in Phase 7.

use super::JustOneBossGame;
use super::entity::{BossData, Entity, EntityIdx, EntityKind};
use supren_no_panic::no_panic;

// ── Boss data helpers ───────────────────────────────────────────────────

/// Get an immutable reference to BossData from a boss entity.
#[no_panic]
pub fn bd_ref(entity: &Entity) -> Option<&BossData> {
    match &entity.kind {
        EntityKind::MagicMirror(bd) | EntityKind::MagicMirrorReflection(bd) => Some(bd),
        _ => None,
    }
}

/// Get a mutable reference to BossData from a boss entity.
#[no_panic]
pub fn bd_mut(entity: &mut Entity) -> Option<&mut BossData> {
    match &mut entity.kind {
        EntityKind::MagicMirror(bd) | EntityKind::MagicMirrorReflection(bd) => Some(bd),
        _ => None,
    }
}

// ── Expression / pose / idle ────────────────────────────────────────────

/// Set the boss expression.
/// Matches PICO-8 `self:set_expression(expression)`.
/// Default expression is 5 (neutral).
#[no_panic]
pub fn boss_set_expression(entity: &mut Entity, expression: Option<i32>) {
    if let Some(bd) = bd_mut(entity) {
        bd.expression = expression.unwrap_or(5);
    }
}

/// Set a hand's pose.
/// Matches PICO-8 `self:set_pose(pose)`.
/// Default pose is 3 (open hand).
#[no_panic]
pub fn hand_set_pose(entity: &mut Entity, pose: Option<i32>) {
    if let EntityKind::MagicMirrorHand { pose: p, .. } = &mut entity.kind {
        *p = pose.unwrap_or(3);
    }
}

/// Set idle state for the boss + both hands.
/// Matches PICO-8 `self:set_all_idle(idle)`.
#[no_panic]
pub fn boss_set_all_idle(game: &mut JustOneBossGame, boss_idx: u8, idle: bool) {
    // Set idle on boss
    if let Some(e) = game.entities.get_mut(boss_idx)
        && let Some(bd) = bd_mut(e)
    {
        bd.is_idle = idle;
    }

    // Get hand indices
    let (lh, rh) = boss_hand_indices(game, boss_idx);

    // Set idle on hands (idle_mult is on the Entity, is_idle drives it)
    // Hands don't have is_idle directly — their idle bobbing is driven
    // by calc_idle_mult in their update function. We store is_idle
    // in the hand's is_idle-equivalent. For now we just note that
    // the boss is_idle flag is what matters (hands read boss.is_idle).
    let _ = (lh, rh);
}

/// Apply boss palette colors.
/// Matches PICO-8 `self:apply_colors()`.
/// This is a rendering function — returns (is_cracked, is_reflection, dark_color, light_color)
/// for the caller to apply palette swaps.
#[no_panic]
pub fn boss_apply_colors(entity: &Entity) -> BossColorInfo {
    if let Some(bd) = bd_ref(entity) {
        BossColorInfo {
            is_cracked: bd.is_cracked,
            is_reflection: bd.is_reflection,
            dark_color: bd.dark_color,
            light_color: bd.light_color,
        }
    } else {
        BossColorInfo::default()
    }
}

/// Color info extracted from boss for rendering.
#[derive(Clone, Copy, Debug, Default)]
pub struct BossColorInfo {
    pub is_cracked: bool,
    pub is_reflection: bool,
    pub dark_color: u8,
    pub light_color: u8,
}

// ── Appear / disappear ──────────────────────────────────────────────────

/// Make the boss and both hands visible (with poof).
/// Matches PICO-8 `self:appear()`.
#[no_panic]
pub fn boss_appear(game: &mut JustOneBossGame, boss_idx: u8) {
    if let Some(e) = game.entities.get_mut(boss_idx)
        && let Some(bd) = bd_mut(e)
    {
        bd.really_visible = true;
    }

    let (lh, rh) = boss_hand_indices(game, boss_idx);
    if let Some(lh_idx) = lh {
        hand_appear(game, lh_idx);
    }
    if let Some(rh_idx) = rh {
        hand_appear(game, rh_idx);
    }
}

/// Make the boss and both hands invisible (with poof).
/// Matches PICO-8 `self:disappear()`.
#[no_panic]
pub fn boss_disappear(game: &mut JustOneBossGame, boss_idx: u8) {
    if let Some(e) = game.entities.get_mut(boss_idx)
        && let Some(bd) = bd_mut(e)
    {
        bd.really_visible = false;
    }

    let (lh, rh) = boss_hand_indices(game, boss_idx);
    if let Some(lh_idx) = lh {
        hand_disappear(game, lh_idx);
    }
    if let Some(rh_idx) = rh {
        hand_disappear(game, rh_idx);
    }
}

/// Make a hand visible (with poof if not already visible).
/// Matches PICO-8 `hand:appear()`.
// `boss_return_to_ready_position` calls this once per hand (two call
// sites); without a real call boundary both inlined copies' locals can end
// up provisioned for simultaneously in the caller. See docs/stack-budget.md.
#[inline(never)]
#[no_panic]
pub fn hand_appear(game: &mut JustOneBossGame, hand_idx: u8) -> i32 {
    if let Some(e) = game.entities.get_mut(hand_idx)
        && let EntityKind::MagicMirrorHand { visible, .. } = &mut e.kind
        && !*visible
    {
        *visible = true;
        let x = e.x;
        let y = e.y;
        return game.spawn_poof(x, y, 0.0, 0.0);
    }
    0
}

/// Make a hand invisible (with poof).
/// Matches PICO-8 `hand:disappear()`.
#[no_panic]
pub fn hand_disappear(game: &mut JustOneBossGame, hand_idx: u8) {
    if let Some(e) = game.entities.get_mut(hand_idx)
        && let EntityKind::MagicMirrorHand { visible, .. } = &mut e.kind
        && *visible
    {
        *visible = false;
        let x = e.x;
        let y = e.y;
        game.spawn_poof(x, y, 0.0, 0.0);
    }
}

// ── Cancel everything ───────────────────────────────────────────────────

/// Cancel all boss promises, cancel moves, despawn boss-generated entities.
/// Matches PICO-8 `self:cancel_everything()`.
#[no_panic]
pub fn boss_cancel_everything(game: &mut JustOneBossGame, boss_idx: u8) {
    // Cancel promises and moves on boss + both hands
    let (lh, rh) = boss_hand_indices(game, boss_idx);

    for &idx_opt in &[Some(boss_idx), lh, rh] {
        if let Some(idx) = idx_opt {
            game.cancel_entity_promises(idx);
            if let Some(e) = game.entities.get_mut(idx) {
                e.cancel_move();
                // Reset wand holding for hands
                if let EntityKind::MagicMirrorHand {
                    is_holding_wand, ..
                } = &mut e.kind
                {
                    *is_holding_wand = false;
                }
            }
        }
    }

    // Reset boss laser counter
    if let Some(e) = game.entities.get_mut(boss_idx) {
        e.default_counter = 0;
    }

    // Despawn all boss-generated entities
    let mut to_finish = [false; super::MAX_ENTITIES];
    for (idx, e) in game.entities.iter_render_order() {
        if e.is_boss_generated {
            to_finish[idx as usize] = true;
        }
    }
    for (i, should_finish) in to_finish.iter().enumerate() {
        if *should_finish {
            let idx = i as u8;
            game.cancel_entity_promises(idx);
            if let Some(e) = game.entities.get_mut(idx) {
                e.finished = true;
            }
        }
    }
}

// ── Return to ready position ────────────────────────────────────────────

/// Move boss + hands to their home positions.
/// Matches PICO-8 `self:return_to_ready_position(expression)`.
///
/// This sets up the movement promises. The actual animation plays out
/// over subsequent frames via the promise system.
/// Returns the duration for callers to chain on.
#[no_panic]
pub fn boss_return_to_ready_position(
    game: &mut JustOneBossGame,
    boss_idx: u8,
    expression: Option<i32>,
) -> i32 {
    let (home_x, home_y) = {
        let e = match game.entities.get(boss_idx) {
            Some(e) => e,
            None => return 0,
        };
        match bd_ref(e) {
            Some(bd) => (bd.home_x, bd.home_y),
            None => return 0,
        }
    };

    let (lh, rh) = boss_hand_indices(game, boss_idx);

    // Reset wand holding
    for &hand_idx_opt in &[lh, rh] {
        if let Some(hi) = hand_idx_opt
            && let Some(he) = game.entities.get_mut(hi)
            && let EntityKind::MagicMirrorHand {
                is_holding_wand, ..
            } = &mut he.kind
        {
            *is_holding_wand = false;
        }
    }

    // Set pose on both hands (default=3)
    for &hand_idx_opt in &[lh, rh] {
        if let Some(hi) = hand_idx_opt
            && let Some(he) = game.entities.get_mut(hi)
        {
            hand_set_pose(he, None);
        }
    }

    // Set all idle (disable idle bobbing)
    boss_set_all_idle(game, boss_idx, true);

    // Set expression
    if let Some(e) = game.entities.get_mut(boss_idx) {
        boss_set_expression(e, Some(expression.unwrap_or(1)));
    }

    // Move boss to home
    if let Some(e) = game.entities.get_mut(boss_idx) {
        use super::entity::Easing;
        e.start_move(home_x, home_y, 15, Easing::EaseIn, None);
    }

    // Move left hand to (home_x - 18, home_y + 5)
    if let Some(lh_idx) = lh {
        if let Some(he) = game.entities.get_mut(lh_idx) {
            use super::entity::Easing;
            he.start_move(
                home_x - 18.0,
                home_y + 5.0,
                15,
                Easing::EaseIn,
                Some([-10.0, -10.0, -20.0, 0.0]),
            );
        }
        hand_appear(game, lh_idx);
    }

    // Move right hand to (home_x + 18, home_y + 5)
    if let Some(rh_idx) = rh {
        if let Some(he) = game.entities.get_mut(rh_idx) {
            use super::entity::Easing;
            he.start_move(
                home_x + 18.0,
                home_y + 5.0,
                15,
                Easing::EaseIn,
                Some([10.0, -10.0, 20.0, 0.0]),
            );
        }
        hand_appear(game, rh_idx);
    }

    // Duration: 15 for move + delay (25 normal, 15 hard)
    let delay = if game.hard_mode { 15 } else { 25 };
    15 + delay
}

// ── Despawn coins ───────────────────────────────────────────────────────

/// Kill all spawned coins and clear the coin buffer.
/// Matches PICO-8 `self:despawn_coins()`.
/// Returns 10 (wait frames).
#[no_panic]
pub fn boss_despawn_coins(game: &mut JustOneBossGame, boss_idx: u8) -> i32 {
    // Read coin indices
    let coins = {
        let e = match game.entities.get(boss_idx) {
            Some(e) => e,
            None => return 10,
        };
        match bd_ref(e) {
            Some(bd) => {
                let mut buf = [None; 8];
                buf[..8].copy_from_slice(&bd.coins);
                (buf, bd.coin_count as usize)
            }
            None => return 10,
        }
    };

    // Die each coin
    for &coin_idx in coins.0.iter().take(coins.1) {
        if let Some(coin_idx) = coin_idx
            && let Some(ce) = game.entities.get_mut(coin_idx)
        {
            ce.finished = true;
        }
    }

    // Clear buffer
    if let Some(e) = game.entities.get_mut(boss_idx)
        && let Some(bd) = bd_mut(e)
    {
        bd.coins = [None; 8];
        bd.coin_count = 0;
    }

    10
}

// ── for_each helper ─────────────────────────────────────────────────────

/// Get the hand entity indices for a boss.
#[no_panic]
pub fn boss_hand_indices(game: &JustOneBossGame, boss_idx: u8) -> (EntityIdx, EntityIdx) {
    match game.entities.get(boss_idx) {
        Some(e) => match bd_ref(e) {
            Some(bd) => (bd.left_hand, bd.right_hand),
            None => (None, None),
        },
        None => (None, None),
    }
}

/// Apply a function to left_hand, right_hand, and optionally the boss itself.
/// Matches PICO-8 `self:for_each(fn, skip_self)`.
/// Returns indices in order: [left_hand, right_hand, boss(optional)].
#[no_panic]
pub fn boss_for_each_indices(
    game: &JustOneBossGame,
    boss_idx: u8,
    skip_self: bool,
) -> [EntityIdx; 3] {
    let (lh, rh) = boss_hand_indices(game, boss_idx);
    [lh, rh, if skip_self { None } else { Some(boss_idx) }]
}

// ── Spawning ────────────────────────────────────────────────────────────

impl JustOneBossGame {
    /// Spawn the magic mirror boss.
    /// Matches PICO-8 `spawn_entity(22)` with init().
    #[no_panic]
    pub fn spawn_boss(&mut self) -> EntityIdx {
        let bd = BossData::default();
        let mut e = Entity::new(22, 40.0, -28.0, EntityKind::MagicMirror(bd));
        e.idle_mult = 0.0;
        let boss_idx = self.entities.spawn(e)?;
        self.boss = Some(boss_idx);

        // Spawn hands via init
        boss_init(self, boss_idx);
        Some(boss_idx)
    }

    /// Spawn a boss reflection.
    /// Matches PICO-8 `spawn_entity(23)` with init().
    #[no_panic]
    pub fn spawn_boss_reflection(&mut self) -> EntityIdx {
        let color_index = if self.hard_mode {
            let ci = self.next_reflection_color;
            self.next_reflection_color = self.next_reflection_color % 5 + 1;
            ci
        } else {
            3
        };

        let dark_colors: [u8; 5] = [2, 1, 3, 9, 8];
        let light_colors: [u8; 5] = [13, 12, 11, 10, 14];
        let ci = (color_index - 1) as usize;

        let mut bd = BossData {
            visible: true,
            expression: 1,
            is_wearing_top_hat: true,
            home_x: 20.0,
            is_reflection: true,
            dark_color: dark_colors[ci.min(4)],
            light_color: light_colors[ci.min(4)],
            ..Default::default()
        };

        // Copy position from main boss
        let (bx, by, bexpr) = if let Some(bi) = self.boss {
            if let Some(be) = self.entities.get(bi) {
                let expr = bd_ref(be).map_or(1, |d| d.expression);
                (be.x, be.y, expr)
            } else {
                (40.0, -28.0, 1)
            }
        } else {
            (40.0, -28.0, 1)
        };

        bd.expression = bexpr;
        let mut e = Entity::new(23, bx, by, EntityKind::MagicMirrorReflection(bd));
        e.idle_mult = 0.0;
        let refl_idx = self.entities.spawn(e)?;
        self.boss_reflection = Some(refl_idx);

        // Init hands (copies from boss entity 22's init)
        boss_init(self, refl_idx);

        // Copy hand positions/poses from main boss
        if let Some(boss_idx) = self.boss {
            let (boss_lh, boss_rh) = boss_hand_indices(self, boss_idx);
            let (refl_lh, refl_rh) = boss_hand_indices(self, refl_idx);

            for (src, dst) in [(boss_lh, refl_lh), (boss_rh, refl_rh)] {
                if let (Some(si), Some(di)) = (src, dst) {
                    let (pose, sx, sy, vis) = {
                        let se = match self.entities.get(si) {
                            Some(e) => e,
                            None => continue,
                        };
                        match &se.kind {
                            EntityKind::MagicMirrorHand { pose, visible, .. } => {
                                (*pose, se.x, se.y, *visible)
                            }
                            _ => continue,
                        }
                    };
                    if let Some(de) = self.entities.get_mut(di) {
                        de.x = sx;
                        de.y = sy;
                        if let EntityKind::MagicMirrorHand {
                            pose: dp,
                            visible: dv,
                            ..
                        } = &mut de.kind
                        {
                            *dp = pose;
                            *dv = vis;
                        }
                    }
                }
            }
        }

        Some(refl_idx)
    }

    /// Spawn the boss health bar.
    /// Matches PICO-8 `spawn_entity(13)`.
    #[no_panic]
    pub fn spawn_boss_health(&mut self) -> EntityIdx {
        let e = Entity::new(
            13,
            63.0,
            5.0,
            EntityKind::BossHealth {
                health: 0,
                visible: false,
                rainbow_frames: 0,
            },
        );
        let idx = self.entities.spawn(e);
        self.boss_health = idx;
        idx
    }
}

/// Boss init — spawn left and right hands.
/// Matches PICO-8 `boss.init(self)`.
#[no_panic]
fn boss_init(game: &mut JustOneBossGame, boss_idx: u8) {
    let (bx, by, is_refl, is_boss_gen, dark_c, light_c) = {
        let e = match game.entities.get(boss_idx) {
            Some(e) => e,
            None => return,
        };
        let bd = match bd_ref(e) {
            Some(bd) => bd,
            None => return,
        };
        (
            e.x,
            e.y,
            bd.is_reflection,
            e.is_boss_generated,
            bd.dark_color,
            bd.light_color,
        )
    };

    let hand_y = by + 5.0;

    // Spawn left hand (dir = -1)
    let lh_entity = Entity::new(
        24,
        bx - 18.0,
        hand_y,
        EntityKind::MagicMirrorHand {
            mirror: Some(boss_idx),
            is_right_hand: false,
            dir: -1,
            pose: 3,
            visible: false,
            is_holding_wand: false,
            is_holding_bouquet: false,
            is_reflection: is_refl,
            dark_color: dark_c,
            light_color: light_c,
        },
    );
    let mut lh = lh_entity;
    lh.is_boss_generated = is_boss_gen;
    let lh_idx = game.entities.spawn(lh);

    // Spawn right hand (dir = 1)
    let rh_entity = Entity::new(
        24,
        bx + 18.0,
        hand_y,
        EntityKind::MagicMirrorHand {
            mirror: Some(boss_idx),
            is_right_hand: true,
            dir: 1,
            pose: 3,
            visible: false,
            is_holding_wand: false,
            is_holding_bouquet: false,
            is_reflection: is_refl,
            dark_color: dark_c,
            light_color: light_c,
        },
    );
    let mut rh = rh_entity;
    rh.is_boss_generated = is_boss_gen;
    let rh_idx = game.entities.spawn(rh);

    // Store hand refs in boss data
    if let Some(e) = game.entities.get_mut(boss_idx)
        && let Some(bd) = bd_mut(e)
    {
        bd.left_hand = lh_idx;
        bd.right_hand = rh_idx;
    }
}

// ── Boss add/remove coin ────────────────────────────────────────────────

/// Add a coin to the boss's coin buffer.
#[no_panic]
pub fn boss_add_coin(entity: &mut Entity, coin_idx: u8) {
    if let Some(bd) = bd_mut(entity) {
        let c = bd.coin_count as usize;
        if c < 8 {
            bd.coins[c] = Some(coin_idx);
            bd.coin_count += 1;
        }
    }
}

// ── Tests ───────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spawn_boss_creates_boss_and_hands() {
        let mut g = JustOneBossGame::new(1);
        let boss_idx = g.spawn_boss().unwrap();
        assert!(g.boss == Some(boss_idx));

        let be = g.entities.get(boss_idx).unwrap();
        assert_eq!(be.x, 40.0);
        assert_eq!(be.y, -28.0);

        let bd = bd_ref(be).unwrap();
        assert!(bd.left_hand.is_some());
        assert!(bd.right_hand.is_some());
        assert_eq!(bd.expression, 4);
        assert!(!bd.visible);
        assert!(bd.really_visible);
        assert_eq!(bd.home_x, 40.0);
        assert_eq!(bd.home_y, -28.0);
    }

    #[test]
    fn boss_hands_have_correct_dir() {
        let mut g = JustOneBossGame::new(1);
        let boss_idx = g.spawn_boss().unwrap();
        let (lh, rh) = boss_hand_indices(&g, boss_idx);

        let lh_e = g.entities.get(lh.unwrap()).unwrap();
        if let EntityKind::MagicMirrorHand {
            dir, is_right_hand, ..
        } = &lh_e.kind
        {
            assert_eq!(*dir, -1);
            assert!(!*is_right_hand);
        } else {
            panic!("wrong kind");
        }

        let rh_e = g.entities.get(rh.unwrap()).unwrap();
        if let EntityKind::MagicMirrorHand {
            dir, is_right_hand, ..
        } = &rh_e.kind
        {
            assert_eq!(*dir, 1);
            assert!(*is_right_hand);
        } else {
            panic!("wrong kind");
        }
    }

    #[test]
    fn boss_hands_positioned_relative_to_boss() {
        let mut g = JustOneBossGame::new(1);
        let boss_idx = g.spawn_boss().unwrap();
        let (lh, rh) = boss_hand_indices(&g, boss_idx);

        let lh_e = g.entities.get(lh.unwrap()).unwrap();
        assert_eq!(lh_e.x, 40.0 - 18.0);
        assert_eq!(lh_e.y, -28.0 + 5.0);

        let rh_e = g.entities.get(rh.unwrap()).unwrap();
        assert_eq!(rh_e.x, 40.0 + 18.0);
        assert_eq!(rh_e.y, -28.0 + 5.0);
    }

    #[test]
    fn set_expression_default() {
        let mut g = JustOneBossGame::new(1);
        let boss_idx = g.spawn_boss().unwrap();
        let e = g.entities.get_mut(boss_idx).unwrap();
        boss_set_expression(e, None);
        assert_eq!(bd_ref(e).unwrap().expression, 5);
    }

    #[test]
    fn set_expression_specific() {
        let mut g = JustOneBossGame::new(1);
        let boss_idx = g.spawn_boss().unwrap();
        let e = g.entities.get_mut(boss_idx).unwrap();
        boss_set_expression(e, Some(8));
        assert_eq!(bd_ref(e).unwrap().expression, 8);
    }

    #[test]
    fn set_pose_default() {
        let mut g = JustOneBossGame::new(1);
        let boss_idx = g.spawn_boss().unwrap();
        let (lh, _) = boss_hand_indices(&g, boss_idx);
        let he = g.entities.get_mut(lh.unwrap()).unwrap();
        hand_set_pose(he, Some(1));
        if let EntityKind::MagicMirrorHand { pose, .. } = &he.kind {
            assert_eq!(*pose, 1);
        }
        hand_set_pose(he, None);
        if let EntityKind::MagicMirrorHand { pose, .. } = &he.kind {
            assert_eq!(*pose, 3);
        }
    }

    #[test]
    fn boss_appear_disappear() {
        let mut g = JustOneBossGame::new(1);
        let boss_idx = g.spawn_boss().unwrap();

        // Initially really_visible=true, hands not visible
        boss_disappear(&mut g, boss_idx);
        let bd = bd_ref(g.entities.get(boss_idx).unwrap()).unwrap();
        assert!(!bd.really_visible);

        boss_appear(&mut g, boss_idx);
        let bd = bd_ref(g.entities.get(boss_idx).unwrap()).unwrap();
        assert!(bd.really_visible);
    }

    #[test]
    fn hand_appear_spawns_poof() {
        let mut g = JustOneBossGame::new(1);
        let boss_idx = g.spawn_boss().unwrap();
        let (lh, _) = boss_hand_indices(&g, boss_idx);
        let lh_idx = lh.unwrap();

        // Hand starts invisible
        let he = g.entities.get(lh_idx).unwrap();
        if let EntityKind::MagicMirrorHand { visible, .. } = &he.kind {
            assert!(!*visible);
        }

        let initial_count = g.entities.count();
        let frames = hand_appear(&mut g, lh_idx);
        assert_eq!(frames, 12); // poof returns 12
        assert_eq!(g.entities.count(), initial_count + 1); // poof entity spawned

        // Hand now visible
        let he = g.entities.get(lh_idx).unwrap();
        if let EntityKind::MagicMirrorHand { visible, .. } = &he.kind {
            assert!(*visible);
        }

        // Second appear doesn't spawn another poof
        let count_before = g.entities.count();
        let frames = hand_appear(&mut g, lh_idx);
        assert_eq!(frames, 0);
        assert_eq!(g.entities.count(), count_before);
    }

    #[test]
    fn cancel_everything_clears_boss_entities() {
        let mut g = JustOneBossGame::new(1);
        let boss_idx = g.spawn_boss().unwrap();

        // Spawn some boss-generated entities
        let mut e = Entity::new(17, 10.0, 10.0, EntityKind::PlayingCard { sprite: 0 });
        e.is_boss_generated = true;
        g.entities.spawn(e);

        boss_cancel_everything(&mut g, boss_idx);

        // Boss-generated entities should be marked finished
        let mut found_finished = false;
        for (_, e) in g.entities.iter_render_order() {
            if matches!(e.kind, EntityKind::PlayingCard { .. }) {
                assert!(e.finished);
                found_finished = true;
            }
        }
        assert!(found_finished);
    }

    #[test]
    fn despawn_coins_clears_buffer() {
        let mut g = JustOneBossGame::new(1);
        let boss_idx = g.spawn_boss().unwrap();

        // Add a fake coin
        let coin = Entity::new(
            19,
            10.0,
            10.0,
            EntityKind::Coin {
                health: 1,
                occupies_tile: false,
                target_x: 0.0,
                target_y: 0.0,
            },
        );
        let coin_idx = g.entities.spawn(coin).unwrap();
        let be = g.entities.get_mut(boss_idx).unwrap();
        boss_add_coin(be, coin_idx);

        let bd = bd_ref(g.entities.get(boss_idx).unwrap()).unwrap();
        assert_eq!(bd.coin_count, 1);

        let wait = boss_despawn_coins(&mut g, boss_idx);
        assert_eq!(wait, 10);

        let bd = bd_ref(g.entities.get(boss_idx).unwrap()).unwrap();
        assert_eq!(bd.coin_count, 0);

        // Coin should be finished
        assert!(g.entities.get(coin_idx).unwrap().finished);
    }

    #[test]
    fn spawn_boss_health_defaults() {
        let mut g = JustOneBossGame::new(1);
        let idx = g.spawn_boss_health().unwrap();
        let e = g.entities.get(idx).unwrap();
        if let EntityKind::BossHealth {
            health, visible, ..
        } = e.kind
        {
            assert_eq!(health, 0);
            assert!(!visible);
        } else {
            panic!("wrong kind");
        }
    }

    #[test]
    fn boss_for_each_indices_with_self() {
        let mut g = JustOneBossGame::new(1);
        let boss_idx = g.spawn_boss().unwrap();
        let indices = boss_for_each_indices(&g, boss_idx, false);
        assert!(indices[0].is_some()); // left hand
        assert!(indices[1].is_some()); // right hand
        assert_eq!(indices[2], Some(boss_idx)); // self
    }

    #[test]
    fn boss_for_each_indices_skip_self() {
        let mut g = JustOneBossGame::new(1);
        let boss_idx = g.spawn_boss().unwrap();
        let indices = boss_for_each_indices(&g, boss_idx, true);
        assert!(indices[0].is_some());
        assert!(indices[1].is_some());
        assert_eq!(indices[2], None); // self skipped
    }

    #[test]
    fn return_to_ready_position_sets_movements() {
        let mut g = JustOneBossGame::new(1);
        let boss_idx = g.spawn_boss().unwrap();

        // Move boss away from home first
        g.entities.get_mut(boss_idx).unwrap().x = 60.0;
        g.entities.get_mut(boss_idx).unwrap().y = -10.0;

        let dur = boss_return_to_ready_position(&mut g, boss_idx, Some(1));
        assert!(dur > 0);

        // Boss should have movement set
        assert!(g.entities.get(boss_idx).unwrap().movement.is_some());
    }

    #[test]
    fn spawn_boss_reflection_creates_separate_entity() {
        let mut g = JustOneBossGame::new(1);
        g.spawn_boss();
        let refl_idx = g.spawn_boss_reflection().unwrap();

        let re = g.entities.get(refl_idx).unwrap();
        assert!(matches!(re.kind, EntityKind::MagicMirrorReflection(_)));
        let bd = bd_ref(re).unwrap();
        assert!(bd.is_reflection);
        assert!(bd.visible);
        assert!(bd.is_wearing_top_hat);
    }
}
