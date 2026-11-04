/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Exclusive executor clocks: nested interrupt time belongs only to the child.

#[derive(Clone, Copy)]
struct Frame {
    executor: u32,
    start: u32,
    nested_ticks: u32,
    task_ticks: u32,
    /// Task polls begun in this cycle (diagnostics: empty-wakeup counting).
    polls: u32,
}

pub(super) struct CoreTrace {
    // Thread worker plus up to three nested interrupt executor priorities.
    frames: [Frame; 4],
    depth: usize,
}

impl CoreTrace {
    /// Shared accounting for ordinary and manifest-context trace callbacks.
    #[inline(always)]
    #[supren_no_panic::no_panic]
    pub(super) fn task_begin(
        &mut self,
        executor: u32,
        now: u32,
        core: usize,
        handle: Option<&crate::task_handle::TaskHandle>,
        migrated: bool,
    ) {
        if let Some(frame) = self.current(executor) {
            frame.polls = frame.polls.wrapping_add(1);
        }
        let Some(handle) = handle else {
            return;
        };
        let Some(clock) = self.clock(executor, now) else {
            return;
        };
        if migrated {
            handle.cpu_accum.record_migration();
        }
        handle.cpu_accum.exec_begin(clock);
        handle
            .core
            .store(core as u8, core::sync::atomic::Ordering::Relaxed);
    }

    #[supren_no_panic::no_panic]
    #[inline(always)]
    pub(super) fn task_end(
        &mut self,
        executor: u32,
        now: u32,
        core: usize,
        handle: Option<&crate::task_handle::TaskHandle>,
    ) {
        let Some(handle) = handle else {
            return;
        };
        let Some(clock) = self.clock(executor, now) else {
            return;
        };
        let delta = handle.cpu_accum.exec_end(clock, core);
        self.record_task(executor, delta);
    }
    #[supren_no_panic::no_panic]
    pub(super) const fn new() -> Self {
        Self {
            frames: [Frame {
                executor: 0,
                start: 0,
                nested_ticks: 0,
                task_ticks: 0,
                polls: 0,
            }; 4],
            depth: 0,
        }
    }

    #[supren_no_panic::no_panic]
    pub(super) fn start(&mut self, executor: u32, now: u32) {
        // Unsupported nesting leaves tracked parents intact. Matching end
        // hooks for ignored executors are ignored by current().
        let Some(frame) = self.frames.get_mut(self.depth) else {
            return;
        };
        *frame = Frame {
            executor,
            start: now,
            nested_ticks: 0,
            task_ticks: 0,
            polls: 0,
        };
        self.depth += 1;
    }

    #[supren_no_panic::no_panic]
    fn current(&mut self, executor: u32) -> Option<&mut Frame> {
        let frame = self.frames.get_mut(self.depth.checked_sub(1)?)?;
        (frame.executor == executor).then_some(frame)
    }

    #[supren_no_panic::no_panic]
    pub(super) fn clock(&mut self, executor: u32, now: u32) -> Option<u32> {
        Some(now.wrapping_sub(self.current(executor)?.nested_ticks))
    }

    #[supren_no_panic::no_panic]
    pub(super) fn record_task(&mut self, executor: u32, ticks: u32) {
        let Some(frame) = self.current(executor) else {
            return;
        };
        frame.task_ticks = frame.task_ticks.wrapping_add(ticks);
    }

    /// Polls begun in `executor`'s current cycle, if it is the outermost
    /// (thread worker) frame. Nested IRQ executor cycles return `None`.
    #[supren_no_panic::no_panic]
    pub(super) fn outer_polls(&mut self, executor: u32) -> Option<u32> {
        if self.depth != 1 {
            return None;
        }
        Some(self.current(executor)?.polls)
    }

    #[supren_no_panic::no_panic]
    pub(super) fn finish(&mut self, executor: u32, now: u32) -> Option<u32> {
        let frame = *self.current(executor)?;
        let elapsed = now.wrapping_sub(frame.start);
        self.depth -= 1;
        if self.depth > 0 {
            let parent = &mut self.frames[self.depth - 1];
            parent.nested_ticks = parent.nested_ticks.wrapping_add(elapsed);
        }
        Some(
            elapsed
                .wrapping_sub(frame.nested_ticks)
                .saturating_sub(frame.task_ticks),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::CoreTrace;
    use crate::task_handle::TaskHandle;

    #[test]
    fn direct_context_preserves_nested_time_and_counts_migration_once() {
        let mut cores = [CoreTrace::new(), CoreTrace::new()];
        let worker = TaskHandle::new("WORKER");
        let irq = TaskHandle::new("IRQ");
        cores[0].start(10, 0);
        cores[0].task_begin(10, 10, 0, Some(&worker), false);
        cores[0].start(20, 20);
        cores[0].task_begin(20, 25, 0, Some(&irq), false);
        cores[0].task_end(20, 35, 0, Some(&irq));
        assert_eq!(cores[0].finish(20, 40), Some(10));
        cores[0].task_end(10, 60, 0, Some(&worker));
        assert_eq!(cores[0].finish(10, 80), Some(30));
        cores[1].start(30, 100);
        cores[1].task_begin(30, 110, 1, Some(&worker), true);
        cores[1].task_end(30, 130, 1, Some(&worker));
        assert_eq!(cores[1].finish(30, 140), Some(20));
        worker.update_stats();
        irq.update_stats();
        let stats = worker.stats.take_and_reset();
        assert_eq!(stats.runtime_ticks_by_core, per_core(30, 20));
        assert_eq!(stats.migrations, 1);
        assert_eq!(stats.max_poll_ticks, 30);
        assert_eq!(worker.core(), 1);
        assert_eq!(irq.stats.take_and_reset().total_runtime_ticks, 10);
        // An untracked service preserves nesting and charges no task ticks.
        cores[0].start(40, 200);
        cores[0].task_begin(40, 210, 0, None, false);
        cores[0].task_end(40, 220, 0, None);
        assert_eq!(cores[0].finish(40, 230), Some(30));
    }

    fn per_core(first: u32, second: u32) -> [u32; crate::trace::MAX_CORES] {
        core::array::from_fn(|core| match core {
            0 => first,
            1 => second,
            _ => 0,
        })
    }

    fn begin(trace: &mut CoreTrace, task: &TaskHandle, executor: u32, now: u32) {
        task.cpu_accum
            .exec_begin(trace.clock(executor, now).unwrap());
    }

    fn end(trace: &mut CoreTrace, task: &TaskHandle, executor: u32, now: u32, core: usize) {
        let ticks = task
            .cpu_accum
            .exec_end(trace.clock(executor, now).unwrap(), core);
        trace.record_task(executor, ticks);
        task.update_stats();
    }

    #[test]
    fn adc_preemption_counts_each_tick_once_on_core_one() {
        let mut trace = CoreTrace::new();
        let worker = TaskHandle::new("AUDIO");
        let adc = TaskHandle::new("ADC");
        trace.start(1, 0);
        begin(&mut trace, &worker, 1, 10);
        trace.start(2, 30);
        begin(&mut trace, &adc, 2, 35);
        end(&mut trace, &adc, 2, 55, 1);
        let adc_overhead = trace.finish(2, 60).unwrap_or(0);
        end(&mut trace, &worker, 1, 90, 1);
        let worker_overhead = trace.finish(1, 100).unwrap_or(0);
        let worker_stats = worker.stats.take_and_reset();
        let adc_stats = adc.stats.take_and_reset();
        assert_eq!(worker_stats.runtime_ticks_by_core, per_core(0, 50));
        assert_eq!(adc_stats.runtime_ticks_by_core, per_core(0, 20));
        assert_eq!(worker_stats.max_poll_ticks, 50);
        assert_eq!((worker_overhead, adc_overhead), (20, 10));
        assert_eq!(
            worker_stats.total_runtime_ticks
                + adc_stats.total_runtime_ticks
                + worker_overhead
                + adc_overhead,
            100
        );
    }

    #[test]
    fn nested_interrupts_and_scheduler_preemption_do_not_double_count() {
        let mut trace = CoreTrace::new();
        trace.start(1, 0);
        trace.start(2, 10); // Interrupt while worker is scheduling, no task active.
        trace.start(3, 20);
        assert_eq!(trace.finish(3, 30).unwrap_or(0), 10);
        assert_eq!(trace.finish(2, 50).unwrap_or(0), 30);
        trace.start(2, 60); // Repeated IRQ entry in same worker cycle.
        assert_eq!(trace.finish(2, 70).unwrap_or(0), 10);
        assert_eq!(trace.finish(1, 100).unwrap_or(0), 50);
    }

    #[test]
    fn idle_core_interrupt_and_other_core_remain_independent() {
        let mut cores = [CoreTrace::new(), CoreTrace::new()];
        cores[0].start(1, 0);
        cores[1].start(2, 10); // Core 1 was asleep: no parent frame.
        assert_eq!(cores[1].finish(2, 30).unwrap_or(0), 20);
        assert_eq!(cores[0].finish(1, 100).unwrap_or(0), 100);
        cores[1].start(2, 110);
        assert_eq!(cores[1].finish(2, 120).unwrap_or(0), 10);
    }

    #[test]
    fn preemption_across_tick_wrap_and_later_task_migration() {
        let mut cores = [CoreTrace::new(), CoreTrace::new()];
        let worker = TaskHandle::new("WORKER");
        cores[0].start(1, u32::MAX - 19);
        begin(&mut cores[0], &worker, 1, u32::MAX - 9);
        cores[0].start(2, u32::MAX - 4);
        assert_eq!(cores[0].finish(2, 5).unwrap_or(0), 10);
        end(&mut cores[0], &worker, 1, 15, 0);
        assert_eq!(cores[0].finish(1, 20).unwrap_or(0), 15);
        cores[1].start(3, 30);
        begin(&mut cores[1], &worker, 3, 35);
        end(&mut cores[1], &worker, 3, 55, 1);
        assert_eq!(cores[1].finish(3, 60).unwrap_or(0), 10);
        assert_eq!(
            worker.stats.take_and_reset().runtime_ticks_by_core,
            per_core(15, 20)
        );
    }

    #[test]
    fn unmatched_hooks_leave_tracked_frames_intact() {
        let mut trace = CoreTrace::new();
        assert_eq!(trace.clock(1, 10), None);
        trace.record_task(1, 10);
        assert_eq!(trace.finish(1, 10).unwrap_or(0), 0);
        trace.start(1, 20);
        assert_eq!(trace.clock(2, 30), None);
        trace.record_task(2, 100);
        assert_eq!(trace.finish(2, 40).unwrap_or(0), 0);
        assert_eq!(trace.finish(1, 50).unwrap_or(0), 30);
    }

    #[test]
    fn excess_nesting_preserves_supported_parent_frames() {
        let mut trace = CoreTrace::new();
        for executor in 1..=4 {
            trace.start(executor, executor * 10);
        }
        trace.start(5, 50);
        assert_eq!(trace.clock(5, 55), None);
        trace.record_task(5, 100);
        assert_eq!(trace.finish(5, 60).unwrap_or(0), 0);
        for executor in (1..=4).rev() {
            assert_eq!(
                trace.finish(executor, 100).unwrap_or(0),
                if executor == 4 { 60 } else { 10 }
            );
        }
        assert_eq!(trace.depth, 0);
    }
}
