/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Second-core help. A frame's odd chunks, and each strip's bottom half,
//! are offered to the other core: the board rings a hardware doorbell
//! there, whose interrupt runs [`help`]. The offering core takes the work
//! back itself if the other core has not claimed it by the time its own
//! share is done, so a busy core never stalls a frame.
use super::renderer::{Frame, Part, RasterCounts, Vertex, WIDTH, draw_band};
use super::world::World;
use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use supren_no_panic::no_panic;
use supren_render::raw_pixels::PixelRow;

const OPEN: u8 = 0;
const TAKEN: u8 = 1;
const DONE: u8 = 2;

/// The offered work. Written only while `STATE` is not `OPEN` and the last
/// offer is settled; read by the helper only after it moves `STATE` from
/// `OPEN` to `TAKEN`, so never both at once.
#[derive(Clone, Copy)]
enum Job {
    /// Rows of a strip.
    Band {
        frame: *const Frame<'static>,
        rows: *mut PixelRow,
        depth: *mut [u16; WIDTH],
        count: usize,
        y0: i32,
    },
    /// The odd chunks and clouds of a frame.
    Prepare {
        part: *mut Part,
        world: *const World,
        clock: f32,
        camera: Vertex,
        basis: [[f32; 3]; 3],
    },
}
struct Slot(UnsafeCell<Job>);
// SAFETY: access is ordered by `STATE`, as `Job` describes.
unsafe impl Sync for Slot {}
static JOB: Slot = Slot(UnsafeCell::new(Job::Band {
    frame: core::ptr::null(),
    rows: core::ptr::null_mut(),
    depth: core::ptr::null_mut(),
    count: 0,
    y0: 0,
}));
static STATE: AtomicU8 = AtomicU8::new(DONE);
/// Both cores run [`help`] on the doorbell; set once the board enabled it.
static READY: AtomicBool = AtomicBool::new(false);

/// Host tests can run concurrently, but the hardware job slot belongs to one
/// active game session. Serialize tests that exercise that shared slot.
#[cfg(test)]
pub(super) mod test_support {
    extern crate std;
    pub static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());
}

/// Board: the doorbell interrupt is enabled on both cores and runs [`help`];
/// from now on strips split.
#[no_panic]
pub fn set_helper_ready() {
    READY.store(true, Ordering::Release);
}

#[no_panic]
pub(super) fn helper_ready() -> bool {
    READY.load(Ordering::Acquire)
}

/// Raises the doorbell interrupt on the other core.
#[no_panic]
fn ring() {
    #[cfg(target_os = "none")]
    {
        unsafe extern "Rust" {
            // Board writes the SIO doorbell for the opposite core.
            fn __supren_raster_doorbell();
        }
        // SAFETY: the board defines it as a single register write.
        unsafe { __supren_raster_doorbell() }
    }
}

/// Proof that a half was offered; pass to [`finish`].
pub(super) struct Offer(());

/// Publishes a half for the other core and rings it.
///
/// # Safety
/// `frame`, `rows` and `depth` (`count` rows each) must stay valid and
/// untouched by the caller until [`finish`] returns false or returns.
#[no_panic]
pub(super) unsafe fn offer(
    frame: &Frame<'_>,
    rows: *mut PixelRow,
    depth: *mut [u16; WIDTH],
    count: usize,
    y0: i32,
) -> Offer {
    // SAFETY: as `publish` requires.
    unsafe {
        publish(Job::Band {
            frame: core::ptr::from_ref(frame).cast(),
            rows,
            depth,
            count,
            y0,
        })
    }
}

/// Publishes a frame's odd chunks for the other core and rings it.
///
/// # Safety
/// `part` must stay valid and untouched by the caller until [`finish`]
/// returns false or returns.
#[no_panic]
pub(super) unsafe fn offer_prepare(
    part: &mut Part,
    world: &World,
    clock: f32,
    camera: Vertex,
    basis: [[f32; 3]; 3],
) -> Offer {
    // SAFETY: as `publish` requires; `world` is static map data.
    unsafe {
        publish(Job::Prepare {
            part: core::ptr::from_mut(part),
            world: core::ptr::from_ref(world),
            clock,
            camera,
            basis,
        })
    }
}

/// # Safety
/// Everything `job` points to stays valid and untouched by the caller until
/// [`finish`] returns false or returns.
#[no_panic]
unsafe fn publish(job: Job) -> Offer {
    // SAFETY: the last offer is settled (`finish` returned), so STATE is
    // TAKEN by this core or DONE, and no helper reads the slot.
    unsafe {
        *JOB.0.get() = job;
    }
    STATE.store(OPEN, Ordering::Release);
    ring();
    Offer(())
}

/// Takes the half back if the helper never claimed it (returns false: the
/// caller draws it), else waits for the helper to finish it (returns true).
#[no_panic]
pub(super) fn finish(_: Offer) -> bool {
    if STATE
        .compare_exchange(OPEN, TAKEN, Ordering::AcqRel, Ordering::Acquire)
        .is_ok()
    {
        return false;
    }
    // The helper claimed it, so it is drawing on the other core.
    while STATE.load(Ordering::Acquire) != DONE {
        core::hint::spin_loop();
    }
    true
}

/// Doorbell interrupt body: does the offered work if still open. Returns
/// whether it did.
#[no_panic]
pub fn help() -> bool {
    if STATE
        .compare_exchange(OPEN, TAKEN, Ordering::AcqRel, Ordering::Acquire)
        .is_ok()
    {
        // SAFETY: claiming OPEN -> TAKEN makes the slot ours to read, and
        // the offering core keeps everything it points to alive and
        // untouched until STATE reads DONE.
        unsafe {
            match *JOB.0.get() {
                Job::Band {
                    frame,
                    rows,
                    depth,
                    count,
                    y0,
                } => {
                    let _: RasterCounts = draw_band(
                        &*frame,
                        core::slice::from_raw_parts_mut(rows, count),
                        core::slice::from_raw_parts_mut(depth, count),
                        y0,
                    );
                }
                Job::Prepare {
                    part,
                    world,
                    clock,
                    camera,
                    basis,
                } => (*part).prepare_odd(&*world, clock, camera, &basis),
            }
        }
        STATE.store(DONE, Ordering::Release);
        return true;
    }
    false
}
