/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Promise system — async sequencing for animations and game events.
//!
//! Translates PICO-8's `make_promise` / `and_then` / `and_then_sequence`
//! into a flat, fixed-capacity pool. Each promise optionally holds an
//! [`Action`] to execute on start, a frame countdown, and links to
//! child/parent promises for chaining.

use crate::just_one_boss::entity::{Easing, EntityIdx};
use supren_no_panic::no_panic;

// ── Promise index ───────────────────────────────────────────────────────

/// Index into the promise pool. `None` = no promise.
pub type PromiseIdx = Option<u8>;

// ── Action ──────────────────────────────────────────────────────────────

/// An action a promise executes when started. The action's return value
/// determines what happens next:
/// - `ActionResult::Wait(n)` → count down n frames then finish
/// - `ActionResult::Chain(p)` → finish when promise p finishes
/// - `ActionResult::Done` → finish immediately
#[derive(Clone, Copy, Debug)]
pub enum Action {
    /// No-op, finish immediately.
    Noop,
    /// Wait a fixed number of frames.
    Wait(i32),
    /// Call `entity.start_move(x, y, dur, easing, anchors)`.
    MoveTo {
        entity: u8,
        x: f32,
        y: f32,
        dur: i32,
        easing: Easing,
        anchors: Option<[f32; 4]>,
        relative: bool,
    },
    /// Set entity's expression field (boss).
    SetExpression { entity: u8, expr: i32 },
    /// Set hand pose.
    SetPose { entity: u8, pose: i32 },
    /// Kill an entity.
    Die { entity: u8 },
    /// Add one point when magic-tile particle reaches boss health bar.
    AddBossHealth,
    /// Complete phase setup after phase-change animation.
    AdvanceBossPhase,
    /// Spawn gameplay entities after curtains begin opening.
    SpawnGameEntities { phase: i32 },
    /// Set curtain animation.
    SetCurtainAnim { entity: u8, anim: u8 },
    /// Entity poof effect (spawn poof + return 12 frames).
    Poof { entity: u8, dx: f32, dy: f32 },
    /// Set idle state on boss + hands.
    SetAllIdle { boss: u8 },
    /// Generic entity method call — dispatched by entity kind.
    /// The `method` discriminant selects the behavior; args packed inline.
    EntityMethod { entity: u8, method: EntityMethod },

    // ── Attack-pattern side-effect actions ────────────────────────────
    /// Set is_idle on a single entity.
    SetIdle { entity: u8, idle: bool },
    /// Hand spawns a playing card in the direction it faces.
    SpawnPlayingCard { hand: u8 },
    /// Set bouquet holding state on a hand.
    SetBouquet { hand: u8, holding: bool },
    /// Set wand holding state on a hand.
    SetWand { hand: u8, holding: bool },
    /// Set top hat wearing state on boss.
    SetTopHat { boss: u8, wearing: bool },
    /// Set cracked state on boss.
    SetCracked { boss: u8, cracked: bool },
    /// Spawn spinning top hat from boss.
    SpawnSpinningTopHat { boss: u8 },
    /// Spawn magic tile with given frames_to_death.
    SpawnMagicTile { frames: i32 },
    /// Increment boss_phase, reset scene_frame, show player health.
    StartBattle,
    /// Spawn particle burst at entity + freeze/shake (flourish effect).
    FlourishEffect { entity: u8 },
    /// Spawn a heart at random grid position.
    SpawnHeart,
    /// Boss: set default_counter (laser charge timer).
    SetLaserCharge { boss: u8, frames: i32 },
    /// Coin: set tile-occupying + hitbox after landing.
    CoinLand { coin: u8 },
    /// Coin: activate hurtbox after settling.
    CoinActivate { coin: u8 },
    /// Music change.
    Music { track: i32 },
    /// Spawn player_reflection (entity 16).
    SpawnPlayerReflection,
    /// Spawn boss_reflection (entity 23).
    SpawnBossReflection,
    /// Freeze and shake screen.
    FreezeShake { freeze: i32, shake: i32 },
    /// Spawn mirror_laser from boss/reflection.
    SpawnMirrorLaser { boss: u8, long_duration: bool },
    /// Start one runtime-selected pass of boss `shoot_lasers`.
    BeginLaserPass {
        boss: u8,
        sweep: bool,
        reflection_count: i32,
    },
    /// Apply optional non-blocking sweep after boss reaches firing column.
    ApplyLaserSweep { boss: u8, sweep: bool },
    /// Spawn hard-mode reflection volley after one main laser.
    SpawnLaserReflectionVolley { shots: i32 },
    /// Spawn flower patches for conjure_flowers pattern. `post_wait` is the
    /// `(extra_delay or 0)+ternary_hard_mode(50,65)` wait source runs *after*
    /// all flowers finish spawning — folded in here since source staggers
    /// one flower spawn per frame (`and_then_sequence(1, spawn)` per flower)
    /// before that wait even starts, so the total delay before bloom depends
    /// on how many flowers there are.
    SpawnFlowerPatches { boss: u8, post_wait: i32 },
    /// Spawn a coin towards the target entity's current position.
    SpawnCoin { boss: u8, target: EntityIdx },
    /// Bloom all flower patches owned by a boss.
    BloomFlowers { boss: u8 },
    /// Start next boss decision without returning its promise.
    RestartBossDecision { boss: u8 },
    /// Spawn hard-mode reflection that casts flowers, then dies.
    SpawnFlowerAttackReflection,
    /// Spawn hard-mode reflection that throws cards, then dies.
    SpawnCardAttackReflection,
    /// Spawn hard-mode reflection that throws its hat, then dies.
    SpawnHatAttackReflection { dx: f32 },
    /// Spawn one reflection in hard phase 4's staggered hat barrage.
    SpawnHardHatReflection {
        dx: f32,
        initial_wait: i32,
        post_wait: i32,
    },
    /// Spawn one three-reflection laser wave in hard phase 4.
    SpawnHardLaserWave { boss: u8, long_duration: bool },
    /// Spawn hard phase 4's final card reflection.
    SpawnHardCardReflection,
    /// Launch phase-0 left-hand tap pose and movement promises.
    QueuePhaseZeroTap { boss: u8 },
    /// Launch phase-1 bouquet hide sequence on left hand.
    QueueBouquetHide { boss: u8 },
    /// Spawn hard phase-1's five orbiting reflections.
    SpawnPhaseOneReflections,
    /// Return persistent boss reflection to ready position.
    ReadyBossReflection,
    /// Launch upgraded cast's right-hand wand flourish in parallel.
    QueueRightWandFlourish { boss: u8 },
    /// Start coordinated phase-4 sequence on persistent boss reflection.
    QueueBossReflectionAttack { attack: ReflectionAttack },
}

#[derive(Clone, Copy, Debug)]
pub enum ReflectionAttack {
    Flowers,
    Cards,
    Lasers,
    Coins,
}

/// Named entity methods callable from promises.
#[derive(Clone, Copy, Debug)]
pub enum EntityMethod {
    Appear,
    Disappear,
    CancelEverything,
    ReturnToReadyPosition {
        expression: i32,
    },
    ThrowCards,
    ThrowCoins {
        target_entity: EntityIdx,
        num_coins: i32,
    },
    ShootLasers {
        sweep: bool,
    },
    ShootLaser {
        long_duration: bool,
    },
    ConjureFlowers {
        extra_delay: i32,
    },
    DespawnCoins,
    Intro,
    DecideNextAction,
    PhaseChange,
    FlourishWand,
    MoveToTemple,
    Pound,
    ThrowHat,
    CastReflection {
        upgraded: bool,
    },
    Reel {
        times: i32,
    },
    CheckForActivation,
    Reform,
}

/// Result of executing an action.
pub enum ActionResult {
    /// Finish immediately.
    Done,
    /// Wait this many frames then finish.
    Wait(i32),
    /// Wait for another promise to finish first.
    Chain(u8),
}

// ── Promise ─────────────────────────────────────────────────────────────

/// Maximum children per promise (and_thens).
const MAX_AND_THENS: usize = 8;

/// A single promise in the pool.
#[derive(Clone, Copy, Debug)]
pub struct Promise {
    /// Entity context for this promise.
    pub ctx: EntityIdx,
    /// Action to execute on start (consumed once).
    pub action: Action,
    /// Frames remaining before auto-finish. Only ticked when in the active pool.
    pub frames_to_finish: i32,
    /// Child promises started when this one finishes.
    pub and_thens: [PromiseIdx; MAX_AND_THENS],
    pub and_then_count: u8,
    /// Parent promise (for cancel propagation).
    pub parent: PromiseIdx,
    /// Promise to finish after this promise completes.
    ///
    /// PICO-8 callbacks may return a promise. Caller remains pending until
    /// returned promise finishes.
    pub completion_target: PromiseIdx,
    /// Returned child promise currently blocking this promise.
    pub waiting_child: PromiseIdx,

    pub started: bool,
    pub finished: bool,
    pub canceled: bool,
    /// Whether this promise is in the "waiting" list (frames_to_finish > 0).
    pub waiting: bool,
}

impl Promise {
    #[no_panic]
    pub const fn new(ctx: EntityIdx, action: Action) -> Self {
        Self {
            ctx,
            action,
            frames_to_finish: 0,
            and_thens: [None; MAX_AND_THENS],
            and_then_count: 0,
            parent: None,
            completion_target: None,
            waiting_child: None,
            started: false,
            finished: false,
            canceled: false,
            waiting: false,
        }
    }
}

// ── Promise pool ────────────────────────────────────────────────────────

const POOL_SIZE: usize = super::MAX_PROMISES;

pub struct PromisePool {
    slots: [Option<Promise>; POOL_SIZE],
    /// Indices of promises that are actively counting down frames.
    waiting: [PromiseIdx; POOL_SIZE],
    waiting_count: usize,
}

impl Default for PromisePool {
    #[no_panic]
    fn default() -> Self {
        Self::new()
    }
}

impl PromisePool {
    /// # Safety
    /// `destination` must be valid for writes and aligned, and hold no live
    /// value. Every field is written before this returns.
    #[no_panic]
    pub unsafe fn init(destination: *mut Self) {
        unsafe {
            for i in 0..POOL_SIZE {
                core::ptr::addr_of_mut!((*destination).slots[i]).write(None);
                core::ptr::addr_of_mut!((*destination).waiting[i]).write(None);
            }
            core::ptr::addr_of_mut!((*destination).waiting_count).write(0);
        }
    }

    #[no_panic]
    pub const fn new() -> Self {
        Self {
            slots: [None; POOL_SIZE],
            waiting: [None; POOL_SIZE],
            waiting_count: 0,
        }
    }

    /// Reset slots in place; replacing pool by value copies roughly 9 KiB.
    #[no_panic]
    pub fn clear(&mut self) {
        self.slots.fill(None);
        self.waiting.fill(None);
        self.waiting_count = 0;
    }

    /// Allocate a new promise. Returns its pool index, or `None` if full.
    #[no_panic]
    pub fn alloc(&mut self, promise: Promise) -> PromiseIdx {
        for (i, slot) in self.slots.iter_mut().enumerate() {
            if slot.is_none() {
                *slot = Some(promise);
                return Some(i as u8);
            }
        }
        None
    }

    #[no_panic]
    pub fn get(&self, idx: u8) -> Option<&Promise> {
        self.slots.get(idx as usize).and_then(|s| s.as_ref())
    }

    #[no_panic]
    pub fn get_mut(&mut self, idx: u8) -> Option<&mut Promise> {
        self.slots.get_mut(idx as usize).and_then(|s| s.as_mut())
    }

    /// Start a promise: mark started, execute action, handle result.
    /// Returns the promise index for chaining.
    ///
    /// **Note**: Actions that need game state (entity methods, spawns) are
    /// not executed here — they return `ActionResult` for the caller to
    /// dispatch. This method only handles `Wait` and `Noop` actions.
    /// Complex actions should be started via `start_with_result`.
    #[no_panic]
    pub fn start(&mut self, idx: u8) -> PromiseIdx {
        let p = match self.get_mut(idx) {
            Some(p) if !p.started && !p.canceled => p,
            _ => return Some(idx),
        };
        p.started = true;

        match p.action {
            Action::Noop => {
                self.finish(idx);
            }
            Action::Wait(frames) => {
                if frames > 0 {
                    let p = self.get_mut(idx).unwrap();
                    p.frames_to_finish = frames;
                    p.waiting = true;
                    self.add_to_waiting(idx);
                } else {
                    self.finish(idx);
                }
            }
            _ => {
                // Complex actions — caller must handle via start_with_result
            }
        }
        Some(idx)
    }

    /// Start a promise and set its result (for actions executed externally).
    #[no_panic]
    pub fn set_result(&mut self, idx: u8, result: ActionResult) {
        match result {
            ActionResult::Done => self.finish(idx),
            ActionResult::Wait(frames) => {
                if frames > 0 {
                    if let Some(p) = self.get_mut(idx) {
                        p.frames_to_finish = frames;
                        p.waiting = true;
                        self.add_to_waiting(idx);
                    }
                } else {
                    self.finish(idx);
                }
            }
            ActionResult::Chain(child) => {
                let child_finished = self
                    .get(child)
                    .is_none_or(|promise| promise.finished || promise.canceled);
                if child_finished {
                    self.finish(idx);
                } else {
                    if let Some(parent) = self.get_mut(idx) {
                        parent.waiting = true;
                        parent.waiting_child = Some(child);
                    }
                    if let Some(promise) = self.get_mut(child) {
                        promise.completion_target = Some(idx);
                    }
                }
            }
        }
    }

    /// Finish a promise: mark finished, start all and_then children.
    #[no_panic]
    pub fn finish(&mut self, idx: u8) {
        let (children, completion_target) = {
            let p = match self.get_mut(idx) {
                Some(p) if !p.finished => p,
                _ => return,
            };
            p.finished = true;
            let mut children = [None; MAX_AND_THENS];
            let count = p.and_then_count as usize;
            for (child, &link) in children.iter_mut().zip(p.and_thens.iter()).take(count) {
                *child = link;
            }
            ((children, count), p.completion_target)
        };
        for &child_idx in children.0.iter().take(children.1).flatten() {
            self.start(child_idx);
        }
        if let Some(target) = completion_target {
            self.finish(target);
        }
    }

    /// Cancel reachable promises without recursion. Cancellation only changes
    /// flags; visiting links in slot order preserves final state.
    #[no_panic]
    pub fn cancel(&mut self, idx: u8) {
        let mut pending = [0u32; super::MAX_PROMISES.div_ceil(32)];
        if idx as usize >= super::MAX_PROMISES {
            return;
        }
        pending[idx as usize / 32] |= 1 << (idx % 32);
        while let Some(word_index) = pending.iter().position(|word| *word != 0) {
            let bit = pending[word_index].trailing_zeros() as usize;
            pending[word_index] &= !(1 << bit);
            let idx = (word_index * 32 + bit) as u8;
            let p = match self.get_mut(idx) {
                Some(p) if !p.canceled => p,
                _ => continue,
            };
            p.canceled = true;
            p.finished = true;
            for link in [p.parent, p.waiting_child, p.completion_target]
                .into_iter()
                .chain(p.and_thens.iter().take(p.and_then_count as usize).copied())
                .flatten()
            {
                if (link as usize) < super::MAX_PROMISES {
                    pending[link as usize / 32] |= 1 << (link % 32);
                }
            }
        }
    }

    /// Add a child promise to a parent's and_then list.
    /// If parent is already finished, start child immediately.
    /// If parent is canceled, cancel child.
    #[no_panic]
    pub fn and_then(&mut self, parent_idx: u8, ctx: EntityIdx, action: Action) -> PromiseIdx {
        let mut child = Promise::new(ctx, action);
        child.parent = Some(parent_idx);

        let child_idx = self.alloc(child)?;

        let parent = match self.get_mut(parent_idx) {
            Some(p) => p,
            None => return Some(child_idx),
        };

        if parent.canceled {
            self.cancel(child_idx);
        } else if parent.finished {
            self.start(child_idx);
        } else {
            self.add_and_then(parent_idx, child_idx);
        }
        Some(child_idx)
    }

    /// Chain a sequence: create promises for each action, linked via and_then.
    /// Returns the index of the *last* promise in the chain.
    #[no_panic]
    pub fn and_then_sequence(
        &mut self,
        parent_idx: u8,
        ctx: EntityIdx,
        actions: &[Action],
    ) -> PromiseIdx {
        let mut current = parent_idx;
        let entity_ctx = ctx;
        for &action in actions {
            current = self.and_then(current, entity_ctx, action)?;
        }
        Some(current)
    }

    /// Tick all waiting promises. Decrement frames, finish when reaching 0.
    /// Mirrors PICO-8: `num_promises=#promises` snapshots count before loop
    /// so promises started mid-tick aren't processed this frame.
    // Loops below index several parallel arrays (self.waiting, to_remove,
    // to_finish) by the same counter — not a single-collection iteration.
    #[allow(clippy::needless_range_loop)]
    #[no_panic]
    pub fn tick(&mut self) {
        // Snapshot: only process promises that were waiting at start of tick
        let snapshot_count = self.waiting_count;
        // Collect indices to finish (avoid borrow issues with finish() modifying pool)
        let mut to_finish = [0u8; POOL_SIZE];
        let mut finish_count = 0;
        let mut to_remove = [false; POOL_SIZE];

        for i in 0..snapshot_count {
            let Some(Some(idx)) = self.waiting.get(i).copied() else {
                continue;
            };
            let should_remove = if let Some(p) = self.get_mut(idx) {
                if p.finished || p.canceled {
                    true
                } else if p.frames_to_finish > 0 {
                    p.frames_to_finish -= 1;
                    if p.frames_to_finish <= 0 {
                        if let Some(slot) = to_finish.get_mut(finish_count) {
                            *slot = idx;
                            finish_count += 1;
                        }
                        true
                    } else {
                        false
                    }
                } else {
                    false
                }
            } else {
                true
            };
            if should_remove && let Some(remove) = to_remove.get_mut(i) {
                *remove = true;
            }
        }

        // Remove finished/dead entries from waiting list (compact in place)
        let mut write = 0;
        let waiting_count = self.waiting_count.min(self.waiting.len());
        for read in 0..waiting_count {
            if read < snapshot_count && to_remove.get(read).is_some_and(|&remove| remove) {
                continue;
            }
            let entry = self.waiting[read];
            if let Some(slot) = self.waiting.get_mut(write) {
                *slot = entry;
            }
            write += 1;
        }
        for slot in self.waiting.iter_mut().take(waiting_count).skip(write) {
            *slot = None;
        }
        self.waiting_count = write;

        // Now finish the promises (may add new entries to waiting list)
        for &idx in to_finish.iter().take(finish_count) {
            if let Some(p) = self.get(idx)
                && !p.finished
                && !p.canceled
            {
                self.finish(idx);
            }
        }
    }

    /// Remove finished/canceled promises from the pool.
    #[no_panic]
    pub fn cleanup(&mut self) {
        for slot in self.slots.iter_mut() {
            if let Some(p) = slot
                && (p.finished || p.canceled)
            {
                *slot = None;
            }
        }
    }

    /// Cancel all promises belonging to a given entity.
    #[no_panic]
    pub fn cancel_for_entity(&mut self, entity_idx: u8) {
        // Collect indices first to avoid borrow issues
        let mut to_cancel = [0u8; POOL_SIZE];
        let mut count = 0;
        for (i, slot) in self.slots.iter().enumerate() {
            if let Some(p) = slot
                && p.ctx == Some(entity_idx)
                && !p.canceled
                && let Some(slot) = to_cancel.get_mut(count)
            {
                *slot = i as u8;
                count += 1;
            }
        }
        for &idx in to_cancel.iter().take(count) {
            self.cancel(idx);
        }
    }

    /// Cancel all promises.
    #[no_panic]
    pub fn cancel_all(&mut self) {
        for slot in self.slots.iter_mut() {
            *slot = None;
        }
        self.waiting_count = 0;
    }

    /// Create and immediately start a promise (entity.promise() equivalent).
    #[no_panic]
    pub fn start_promise(&mut self, ctx: EntityIdx, action: Action) -> PromiseIdx {
        let p = Promise::new(ctx, action);
        match self.alloc(p) {
            Some(idx) => {
                self.start(idx);
                Some(idx)
            }
            None => None,
        }
    }

    #[no_panic]
    fn add_to_waiting(&mut self, idx: u8) {
        if self.waiting_count < POOL_SIZE {
            self.waiting[self.waiting_count] = Some(idx);
            self.waiting_count += 1;
        }
    }

    #[no_panic]
    fn add_and_then(&mut self, parent_idx: u8, child_idx: u8) {
        if let Some(p) = self.get_mut(parent_idx) {
            let c = p.and_then_count as usize;
            if c < MAX_AND_THENS {
                p.and_thens[c] = Some(child_idx);
                p.and_then_count += 1;
            }
        }
    }

    /// Number of active (non-None) promises.
    #[no_panic]
    pub fn count(&self) -> usize {
        self.slots.iter().filter(|s| s.is_some()).count()
    }

    /// Collect promises whose action needs external dispatch (not Noop/Wait).
    /// Returns indices of promises that are started but need their action executed.
    #[no_panic]
    pub fn pending_actions(&self) -> PendingActions {
        let mut buf = PendingActions::new();
        for (i, slot) in self.slots.iter().enumerate() {
            if let Some(p) = slot
                && p.started
                && !p.finished
                && !p.canceled
                && !p.waiting
            {
                match p.action {
                    Action::Noop | Action::Wait(_) => {}
                    _ => buf.push(i as u8),
                }
            }
        }
        buf
    }
}

/// Small buffer of promise indices needing action dispatch.
pub struct PendingActions {
    indices: [u8; POOL_SIZE],
    pub len: usize,
}

impl PendingActions {
    #[no_panic]
    const fn new() -> Self {
        Self {
            indices: [0; POOL_SIZE],
            len: 0,
        }
    }

    #[no_panic]
    fn push(&mut self, idx: u8) {
        if self.len < POOL_SIZE {
            self.indices[self.len] = idx;
            self.len += 1;
        }
    }

    #[no_panic]
    pub fn iter(&self) -> impl Iterator<Item = &u8> {
        self.indices.iter().take(self.len)
    }
}

// ── Tests ───────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noop_finishes_immediately() {
        let mut pool = PromisePool::new();
        let idx = pool.alloc(Promise::new(None, Action::Noop)).unwrap();
        pool.start(idx);
        assert!(pool.get(idx).unwrap().finished);
    }

    #[test]
    fn wait_counts_down() {
        let mut pool = PromisePool::new();
        let idx = pool.alloc(Promise::new(None, Action::Wait(3))).unwrap();
        pool.start(idx);
        assert!(!pool.get(idx).unwrap().finished);

        pool.tick(); // 3→2
        assert!(!pool.get(idx).unwrap().finished);
        pool.tick(); // 2→1
        assert!(!pool.get(idx).unwrap().finished);
        pool.tick(); // 1→0, finish
        assert!(pool.get(idx).unwrap().finished);
    }

    #[test]
    fn and_then_chains() {
        let mut pool = PromisePool::new();
        let p1 = pool.alloc(Promise::new(None, Action::Wait(1))).unwrap();
        pool.start(p1);

        let p2 = pool.and_then(p1, None, Action::Wait(1)).unwrap();
        assert!(!pool.get(p2).unwrap().started);

        pool.tick(); // p1 finishes → p2 starts
        assert!(pool.get(p1).unwrap().finished);
        assert!(pool.get(p2).unwrap().started);
        assert!(!pool.get(p2).unwrap().finished);

        pool.tick(); // p2 finishes
        assert!(pool.get(p2).unwrap().finished);
    }

    #[test]
    fn and_then_sequence_chains_all() {
        let mut pool = PromisePool::new();
        let p1 = pool.alloc(Promise::new(None, Action::Wait(1))).unwrap();
        pool.start(p1);

        let actions = [Action::Wait(1), Action::Wait(1), Action::Noop];
        let last = pool.and_then_sequence(p1, None, &actions).unwrap();

        pool.tick(); // p1 done → second starts
        pool.tick(); // second done → third starts
        pool.tick(); // third done → noop starts and finishes immediately
        assert!(pool.get(last).unwrap().finished);
    }

    #[test]
    fn cancel_propagates_to_children() {
        let mut pool = PromisePool::new();
        let p1 = pool.alloc(Promise::new(None, Action::Wait(10))).unwrap();
        pool.start(p1);
        let p2 = pool.and_then(p1, None, Action::Wait(5)).unwrap();

        pool.cancel(p1);
        assert!(pool.get(p1).unwrap().canceled);
        assert!(pool.get(p2).unwrap().canceled);
    }

    #[test]
    fn cancel_full_pool_handles_cycles_and_leaves_other_component() {
        let mut pool = PromisePool::new();
        for _ in 0..super::super::MAX_PROMISES {
            pool.alloc(Promise::new(None, Action::Wait(10))).unwrap();
        }
        let last = (super::super::MAX_PROMISES - 2) as u8;
        for idx in 0..last {
            pool.get_mut(idx).unwrap().waiting_child = Some(idx + 1);
            pool.get_mut(idx + 1).unwrap().completion_target = Some(idx);
        }
        pool.get_mut(last).unwrap().parent = Some(0);
        pool.cancel(0);
        for idx in 0..=last {
            let promise = pool.get(idx).unwrap();
            assert!(promise.canceled && promise.finished);
            assert!(!promise.started);
        }
        assert!(!pool.get(last + 1).unwrap().canceled);
        pool.cancel(last + 1);
        assert!((0..super::super::MAX_PROMISES as u8).all(|idx| pool.get(idx).unwrap().canceled));
        pool.cancel(u8::MAX);
    }

    #[test]
    fn cancel_for_entity() {
        let mut pool = PromisePool::new();
        let p1 = pool.alloc(Promise::new(Some(5), Action::Wait(10))).unwrap();
        let p2 = pool.alloc(Promise::new(Some(7), Action::Wait(10))).unwrap();
        pool.start(p1);
        pool.start(p2);

        pool.cancel_for_entity(5);
        assert!(pool.get(p1).unwrap().canceled);
        assert!(!pool.get(p2).unwrap().canceled);
    }

    #[test]
    fn cleanup_removes_finished() {
        let mut pool = PromisePool::new();
        let p1 = pool.alloc(Promise::new(None, Action::Noop)).unwrap();
        pool.start(p1); // finishes immediately
        assert_eq!(pool.count(), 1);
        pool.cleanup();
        assert_eq!(pool.count(), 0);
    }

    #[test]
    fn start_promise_convenience() {
        let mut pool = PromisePool::new();
        let idx = pool.start_promise(None, Action::Wait(2)).unwrap();
        assert!(pool.get(idx).unwrap().started);
        assert!(!pool.get(idx).unwrap().finished);
        pool.tick();
        pool.tick();
        assert!(pool.get(idx).unwrap().finished);
    }

    #[test]
    fn set_result_wait() {
        let mut pool = PromisePool::new();
        let p = Promise::new(None, Action::SetExpression { entity: 0, expr: 1 });
        let idx = pool.alloc(p).unwrap();
        {
            let pr = pool.get_mut(idx).unwrap();
            pr.started = true;
        }
        pool.set_result(idx, ActionResult::Wait(2));
        pool.tick();
        assert!(!pool.get(idx).unwrap().finished);
        pool.tick();
        assert!(pool.get(idx).unwrap().finished);
    }

    #[test]
    fn source_returned_child_blocks_parent_sequence() {
        // PICO-8 make_promise lines 2182-2185: returned promise appends
        // caller:finish, so caller's and_then cannot start early.
        let mut pool = PromisePool::new();
        let outer = pool
            .start_promise(None, Action::SetExpression { entity: 0, expr: 1 })
            .unwrap();
        let after_outer = pool.and_then(outer, None, Action::Wait(1)).unwrap();
        let child = pool.start_promise(None, Action::Wait(2)).unwrap();

        pool.set_result(outer, ActionResult::Chain(child));
        assert!(!pool.get(outer).unwrap().finished);
        assert!(!pool.get(after_outer).unwrap().started);

        pool.tick();
        assert!(!pool.get(outer).unwrap().finished);
        assert!(!pool.get(after_outer).unwrap().started);

        pool.tick();
        assert!(pool.get(child).unwrap().finished);
        assert!(pool.get(outer).unwrap().finished);
        assert!(pool.get(after_outer).unwrap().started);
    }

    #[test]
    fn source_already_finished_child_finishes_waiting_parent() {
        let mut pool = PromisePool::new();
        let outer = pool
            .start_promise(None, Action::SetExpression { entity: 0, expr: 1 })
            .unwrap();
        let child = pool.start_promise(None, Action::Noop).unwrap();

        pool.set_result(outer, ActionResult::Chain(child));

        assert!(pool.get(outer).unwrap().finished);
    }

    #[test]
    fn canceling_returned_child_cancels_waiting_parent() {
        let mut pool = PromisePool::new();
        let outer = pool
            .start_promise(None, Action::SetExpression { entity: 0, expr: 1 })
            .unwrap();
        let child = pool.start_promise(None, Action::Wait(10)).unwrap();
        pool.set_result(outer, ActionResult::Chain(child));

        pool.cancel(child);

        assert!(pool.get(child).unwrap().canceled);
        assert!(pool.get(outer).unwrap().canceled);
    }

    #[test]
    fn canceling_waiting_parent_cancels_returned_child() {
        let mut pool = PromisePool::new();
        let outer = pool
            .start_promise(None, Action::SetExpression { entity: 0, expr: 1 })
            .unwrap();
        let child = pool.start_promise(None, Action::Wait(10)).unwrap();
        pool.set_result(outer, ActionResult::Chain(child));

        pool.cancel(outer);

        assert!(pool.get(outer).unwrap().canceled);
        assert!(pool.get(child).unwrap().canceled);
    }
}
