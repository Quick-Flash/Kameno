/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Swipeable photo viewer: the current photo follows the finger
//! horizontally with its neighbour sliding in behind it; a release past a
//! third of the screen (or a flick) animates on to that photo, anything
//! else springs back. See [`compose`] for how a frame is built.
//!
//! Photos are pre-scaled to 1024x600 by the photo service (`photo`), which
//! keeps the previous, current and next ones decoded so a swipe never waits
//! for the card. Composing a shifted frame is two row copies per line; the
//! rows are split between two copier tasks so the scheduler can run them on
//! both cores. A still photo is one DMA copy, then nothing until it changes.

use embassy_executor::Spawner;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;


pub const W: usize = 1024;
/// Horizontal offsets move in steps of this many pixels (see `compose`).
pub fn shift_step() -> usize {
    match option_env!("KAMENO_APP_DRAG_STEP").and_then(|step| step.parse::<usize>().ok()) {
        Some(step @ (1 | 2 | 4 | 8 | 16 | 32)) => step,
        _ => 1,
    }
}
pub fn quantize_dx(dx: i32) -> i32 {
    let offset = dx.unsigned_abs().min(W as u32) as usize;
    let snapped = offset & !(shift_step() - 1);
    snapped as i32 * dx.signum()
}

pub const H: usize = 600;

/// Release distance that commits a swipe.
const COMMIT_PX: i32 = W as i32 / 3;
/// Release speed, measured in pixels per 16 ms.
const FLICK_PX_PER_FRAME: i32 = 25;
const FLICK_MAX_AGE_MS: u32 = 50;
/// A touch that moves less than this is a tap, not a drag.
const TAP_SLOP_PX: i32 = 12;
/// Holding still this long is a long press (opens settings).
pub const LONG_PRESS_MS: u32 = 700;

/// One half of a strip: rows `first..first + rows` of the column range
/// (dst_x, src picture or 0 for black, src_x, width).
#[derive(Clone, Copy)]
struct Job {
    dst: usize,
    first: usize,
    rows: usize,
    strip: (usize, usize, usize, usize),
}

/// One job channel per copier: embassy channels keep a single waker per
/// side, so two tasks waiting on one channel keep waking each other.
static JOBS: [Channel<CriticalSectionRawMutex, Job, 1>; 2] = [Channel::new(), Channel::new()];
static DONE: Channel<CriticalSectionRawMutex, (), 2> = Channel::new();
/// Core each copier last ran on, and its last job's duration (diagnostics).
pub static COPIER_CORE: [core::sync::atomic::AtomicU8; 2] = [core::sync::atomic::AtomicU8::new(9), core::sync::atomic::AtomicU8::new(9)];
pub static COPIER_US: [core::sync::atomic::AtomicU32; 2] = [core::sync::atomic::AtomicU32::new(0), core::sync::atomic::AtomicU32::new(0)];

#[embassy_executor::task(pool_size = 2)]
async fn copier(id: usize) {
    // SAFETY: the future holds only plain data.
    unsafe { embassy_executor::raw::release_boot_pin().await };
    let Some(jobs) = JOBS.get(id) else { return };
    loop {
        let job = jobs.receive().await;
        let t = platform::now_us();
        let (dst_x, src, src_x, width) = job.strip;
        for r in job.first..job.first + job.rows {
            // SAFETY: `dst` and `src` are W x H RGB565 pictures that the
            // renderer keeps alive and unmodified until both jobs report
            // done; the strip stays inside a row.
            unsafe {
                let d = (job.dst as *mut u16).add(r * W + dst_x);
                if src == 0 {
                    core::ptr::write_bytes(d, 0, width);
                } else {
                    core::ptr::copy_nonoverlapping((src as *const u16).add(r * W + src_x), d, width);
                }
            }
        }
        if let (Some(c), Some(us)) = (COPIER_CORE.get(id), COPIER_US.get(id)) {
            c.store(platform::core_id(), core::sync::atomic::Ordering::Relaxed);
            us.store(platform::now_us().wrapping_sub(t) as u32, core::sync::atomic::Ordering::Relaxed);
        }
        DONE.send(()).await;
    }
}

pub fn spawn_copiers(spawner: Spawner) {
    crate::diagnostics::task_stats::spawn(spawner, "photo_copier_0", copier(0).unwrap());
    crate::diagnostics::task_stats::spawn(spawner, "photo_copier_1", copier(1).unwrap());
}

/// Raw pixel addresses of the gallery's pictures, captured under its lock.
/// Only the renderer frees pictures (see `photo::Gallery`), so they stay
/// valid while it composes.
#[derive(Clone, Copy, Default)]
pub struct View {
    pub prev: Option<usize>,
    pub current: Option<usize>,
    pub next: Option<usize>,
}

impl View {
    pub fn of(g: &crate::media::photo::Gallery) -> Self {
        let ptr = |i: &Option<platform::gfx::Image>| i.as_ref().map(|i| i.pixels_ptr_raw() as usize);
        Self { prev: ptr(&g.prev), current: ptr(&g.current), next: ptr(&g.next) }
    }
}

/// The first rows as stored: the bottom of the screen, turned.
pub const BAND: usize = H - frame_ui::clock::TOP as usize;

/// Fill `dst` with the gallery shifted by the output of `quantize_dx`
/// (positive: dragged right,
/// so the previous photo shows on the left). Returns false if there is no
/// current picture (nothing drawn).
///
/// CPU copies into PSRAM are bandwidth-bound (each cached write first reads
/// the line: ~27 ms per frame on one core, no faster on two). DMA does a
/// contiguous frame in ~9 ms but cannot shift rows independently. So: one
/// contiguous DMA copy of whichever photo covers more of the screen (its
/// rows land correctly except for a strip filled with the next row's
/// start), then the copier tasks overwrite that strip, at most half the
/// screen wide, from the other photo (or black if it is not loaded).
///
/// `over` then draws on the first [`BAND`] rows, and only there. In a slide
/// it runs while the DMA copies the other rows: after them, it would not
/// fit in the frame.
pub async fn compose(
    dst: *mut u16, view: View, dx: i32, dma: &mut platform::dma::DmaCopier, rect: &mut Option<platform::dma::RectCopier>, over: impl Future<Output = ()>,
) -> bool {
    let Some(cur) = view.current else { return false };
    // The caller snaps dx within ±W. Cache-line offsets make the DMA
    // fastest, while smaller steps reduce visible jumps during dragging.
    let s = dx.unsigned_abs() as usize;
    let k = W - s;
    let n = W * H;
    let mut over = Some(over);
    let dst_u = dst as usize;
    if s != 0 && k != 0 {
        let regions = if dx < 0 {
            view.next.map(|next| [(cur, s, 0, k), (next, 0, k, s)])
        } else {
            view.prev.map(|prev| [(prev, k, 0, s), (cur, 0, s, k)])
        };
        if let (Some(copier), Some(mut regions)) = (rect.as_mut(), regions) {
            // The wide one first: `over` then holds up the copy least.
            regions.sort_unstable_by_key(|r| core::cmp::Reverse(r.3));
            let mut copy = async |from: usize, rows: usize| {
                for (src, src_x, dst_x, width) in regions {
                    // SAFETY: these regions fit in distinct pictures. Each
                    // copy completes before the next touches the destination,
                    // and `over` stays out of the rows copied beside it.
                    unsafe {
                        let (dst, src) = (dst.add(from * W), (src as *const u16).add(from * W));
                        copier.copy_columns(dst, src, (W as u32, rows as u32), dst_x as u32, src_x as u32, width as u32).await?;
                    }
                }
                Ok::<_, platform::board::EspError>(())
            };
            let result = match copy(0, BAND).await {
                Ok(()) => {
                    let over = async {
                        if let Some(over) = over.take() {
                            over.await;
                        }
                    };
                    embassy_futures::join::join(copy(BAND, H - BAND), over).await.0
                }
                Err(e) => Err(e),
            };
            match result {
                Ok(()) => return true,
                Err(e) => {
                    log::warn!("viewer: 2D DMA failed, switching to AXI: {:?}", e);
                    *rect = None;
                }
            }
        }
    }
    // (DMA: dst offset px, src picture, src offset px, len px) and the strip
    // (dst_x, src picture or 0 for black, src_x, width).
    let (bulk, strip) = if s == 0 {
        ((0, cur, 0, n), None)
    } else if dx < 0 {
        // Current slides left by s, next enters at the right.
        let next = view.next.unwrap_or(0);
        if k >= s {
            ((0, cur, s, n - s), Some((k, next, 0, s)))
        } else if next != 0 {
            ((k, next, 0, n - k), Some((0, cur, s, k)))
        } else {
            ((0, cur, s, n - s), Some((k, 0, 0, s)))
        }
    } else {
        // Current slides right by s, previous enters at the left.
        let prev = view.prev.unwrap_or(0);
        if k >= s {
            ((s, cur, 0, n - s), Some((0, prev, k, s)))
        } else if prev != 0 {
            ((0, prev, k, n - k), Some((s, cur, 0, k)))
        } else {
            ((s, cur, 0, n - s), Some((0, 0, k, s)))
        }
    };
    let (d_off, src, s_off, len) = bulk;
    // SAFETY: offsets and lengths stay inside the W x H pictures; the
    // pictures stay alive (renderer-owned) until the copy returns.
    let copied = unsafe { dma.copy((dst_u as *mut u16).add(d_off).cast(), (src as *const u16).add(s_off).cast(), len * 2) }.await;
    if copied.is_err() {
        // DMA unavailable: same copy on the CPU.
        // SAFETY: as above.
        unsafe { core::ptr::copy_nonoverlapping((src as *const u16).add(s_off), (dst_u as *mut u16).add(d_off), len) };
    }
    if let Some(strip) = strip {
        let half = H / 2;
        JOBS[0].send(Job { dst: dst_u, first: 0, rows: half, strip }).await;
        JOBS[1].send(Job { dst: dst_u, first: half, rows: H - half, strip }).await;
        DONE.receive().await;
        DONE.receive().await;
    }
    if let Some(over) = over {
        over.await;
    }
    true
}

/// Finger tracking and swipe animation.
pub struct Gesture {
    /// Current horizontal offset of the photo.
    pub dx: i32,
    touch_x0: Option<i32>,
    moved: bool,
    last_x: i32,
    last_motion_ms: u32,
    velocity: i32,
    /// Animation target while not touching (0, +W or -W).
    target: Option<i32>,
    /// When the current touch started (ms) and whether it already fired a
    /// long press.
    pressed_at: u32,
    long_fired: bool,
}

/// What a finished gesture asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    None,
    /// Short touch without movement.
    Tap,
    /// Touch held still for [`LONG_PRESS_MS`].
    LongPress,
    /// Swipe finished on the next (+1) or previous (-1) photo.
    Step(i8),
}

impl Gesture {
    pub const fn new() -> Self {
        Self { dx: 0, touch_x0: None, moved: false, last_x: 0, last_motion_ms: 0, velocity: 0, target: None, pressed_at: 0, long_fired: false }
    }

    /// Whether the picture is moving (needs composing every frame).
    pub fn active(&self) -> bool {
        self.touch_x0.is_some() && self.moved || self.target.is_some() || self.dx != 0
    }

    /// Feed one frame: `touch` is the first contact's x, if touching;
    /// `now_ms` is the current time.
    pub fn update(&mut self, touch: Option<i32>, gallery_has: (bool, bool), now_ms: u32) -> Outcome {
        let (has_prev, has_next) = gallery_has;
        match (touch, self.touch_x0) {
            (Some(x), None) => {
                self.touch_x0 = Some(x - self.dx);
                self.last_x = x;
                self.last_motion_ms = now_ms;
                self.moved = false;
                self.velocity = 0;
                self.target = None;
                self.pressed_at = now_ms;
                self.long_fired = false;
            }
            (Some(x), Some(x0)) => {
                let mut dx = x - x0;
                // Resist dragging toward a missing neighbour.
                if (dx > 0 && !has_prev) || (dx < 0 && !has_next) {
                    dx /= 4;
                }
                self.moved |= (x - (x0 + self.dx)).abs() > TAP_SLOP_PX || self.dx != 0;
                if x != self.last_x {
                    let ms = now_ms.wrapping_sub(self.last_motion_ms).clamp(1, FLICK_MAX_AGE_MS);
                    self.velocity = (x - self.last_x) * 16 / ms as i32;
                    self.last_x = x;
                    self.last_motion_ms = now_ms;
                }
                self.dx = dx.clamp(-(W as i32), W as i32);
                if !self.moved && !self.long_fired && now_ms.wrapping_sub(self.pressed_at) >= LONG_PRESS_MS {
                    self.long_fired = true;
                    return Outcome::LongPress;
                }
            }
            (None, Some(_)) => {
                self.touch_x0 = None;
                if self.long_fired {
                    return Outcome::None;
                }
                if !self.moved && self.dx == 0 {
                    return Outcome::Tap;
                }
                let velocity = if now_ms.wrapping_sub(self.last_motion_ms) <= FLICK_MAX_AGE_MS {
                    self.velocity
                } else {
                    0
                };
                let commit_next = has_next && (self.dx < -COMMIT_PX || velocity < -FLICK_PX_PER_FRAME);
                let commit_prev = has_prev && (self.dx > COMMIT_PX || velocity > FLICK_PX_PER_FRAME);
                self.target = Some(if commit_next {
                    -(W as i32)
                } else if commit_prev {
                    W as i32
                } else {
                    0
                });
            }
            (None, None) => {}
        }
        if let (None, Some(target)) = (self.touch_x0, self.target) {
            // Ease out: cover a fixed share of the remaining distance per
            // frame, at least a few pixels so it always lands.
            let remaining = target - self.dx;
            let step = remaining / 4 + remaining.signum() * 6;
            if remaining.abs() <= step.abs() {
                self.dx = target;
                self.target = None;
                if target != 0 {
                    self.dx = 0;
                    return Outcome::Step(if target < 0 { 1 } else { -1 });
                }
            } else {
                self.dx += step;
            }
        }
        Outcome::None
    }

    /// Start an automatic slide to the next photo (slideshow).
    pub fn auto_next(&mut self) {
        self.auto(true);
    }

    /// Start an automatic slide to the next photo, or the previous one.
    pub fn auto(&mut self, forward: bool) {
        if self.touch_x0.is_none() && self.target.is_none() && self.dx == 0 {
            self.target = Some(if forward { -(W as i32) } else { W as i32 });
        }
    }
}
