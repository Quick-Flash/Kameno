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
}

pub(super) struct CoreTrace {
    // Thread worker plus up to three nested interrupt executor priorities.
    frames: [Frame; 4],
    depth: usize,
}

impl CoreTrace {
    #[supren_no_panic::no_panic]
    pub(super) const fn new() -> Self {
        Self {
            frames: [Frame {
                executor: 0,
                start: 0,
                nested_ticks: 0,
                task_ticks: 0,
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
        assert_eq!(worker_stats.runtime_ticks_by_core, [0, 50, 0, 0]);
        assert_eq!(adc_stats.runtime_ticks_by_core, [0, 20, 0, 0]);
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
            [15, 20, 0, 0]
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
