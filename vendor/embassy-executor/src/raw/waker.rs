use core::task::{RawWaker, RawWakerVTable, Waker};

use super::{TaskHeader, TaskRef, wake_task};

// SUPREN PATCH: every Waker wake/clone/drop dispatches through this table,
// so keep the table and all entries in SRAM, not XIP flash.
#[cfg_attr(target_os = "none", unsafe(link_section = ".data.static_tasks"))]
static VTABLE: RawWakerVTable = RawWakerVTable::new(clone, wake, wake, drop);

#[inline(never)]
#[cfg_attr(target_os = "none", unsafe(link_section = ".data.ramfunc"))]
unsafe fn clone(p: *const ()) -> RawWaker {
    RawWaker::new(p, &VTABLE)
}

// Reached only through the RawWakerVTable's indirect dispatch, so it can
// never be inlined into its caller regardless — kept in RAM anyway so this
// vtable entry itself isn't a flash-fetch stall before reaching the
// RAM-resident `wake_task`. See `record_migration`'s doc comment in mod.rs.
#[inline(never)]
#[unsafe(link_section = ".data.ramfunc")]
unsafe fn wake(p: *const ()) {
    wake_task(TaskRef::from_ptr(p as *const TaskHeader))
}

#[inline(never)]
#[cfg_attr(target_os = "none", unsafe(link_section = ".data.ramfunc"))]
unsafe fn drop(_: *const ()) {
    // nop
}

pub(crate) unsafe fn from_task(p: TaskRef) -> Waker {
    Waker::from_raw(RawWaker::new(p.as_ptr() as _, &VTABLE))
}

/// Get a task pointer from a waker.
///
/// This can be used as an optimization in wait queues to store task pointers
/// (1 word) instead of full Wakers (2 words). This saves a bit of RAM and helps
/// avoid dynamic dispatch.
///
/// You can use the returned task pointer to wake the task with [`wake_task`].
///
/// # Panics
///
/// Panics if the waker is not created by the Embassy executor.
pub fn task_from_waker(waker: &Waker) -> TaskRef {
    unwrap!(
        try_task_from_waker(waker),
        "Found waker not created by the Embassy executor. Unless the generic timer queue is enabled, `embassy_time::Timer` only works with the Embassy executor."
    )
}

pub(crate) fn try_task_from_waker(waker: &Waker) -> Option<TaskRef> {
    // make sure to compare vtable addresses. Doing `==` on the references
    // will compare the contents, which is slower.
    if waker.vtable() as *const _ != &VTABLE as *const _ {
        return None;
    }
    // safety: our wakers are always created with `TaskRef::as_ptr`
    Some(unsafe { TaskRef::from_ptr(waker.data() as *const TaskHeader) })
}
