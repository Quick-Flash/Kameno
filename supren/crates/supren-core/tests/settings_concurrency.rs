/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#[path = "../../../src/tasks/settings_state.rs"]
mod settings_state;
use settings_state::SettingsState;
use std::future::Future;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

fn block_on<T>(future: impl Future<Output = T>) -> T {
    let mut future = pin!(future);
    loop {
        match future
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()))
        {
            Poll::Ready(value) => return value,
            Poll::Pending => std::thread::yield_now(),
        }
    }
}

#[test]
fn concurrent_writers_preserve_updates_and_readers_keep_owned_snapshots() {
    let state = SettingsState::new([0u32; 2]);
    let initial = state.read(|value| *value);
    std::thread::scope(|scope| {
        for index in 0..2 {
            let state = &state;
            scope.spawn(move || {
                for _ in 0..1000 {
                    let guard = block_on(state.lock());
                    let mut value = state.read(|value| *value);
                    std::thread::yield_now(); // Contender must not read/modify before lock.
                    value[index] += 1;
                    guard.replace(value);
                }
            });
        }
    });
    assert_eq!(initial, [0, 0]);
    assert_eq!(state.read(|value| *value), [1000, 1000]);
}

#[test]
fn writer_guard_survives_pending_and_readers_remain_available() {
    let state = SettingsState::new((1, 10));
    let first = block_on(state.lock());
    let mut second = pin!(state.lock());
    assert!(
        second
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()))
            .is_pending()
    );
    assert_eq!(state.read(|v| *v), (1, 10));
    first.replace((2, 20));
    drop(first);
    let second = block_on(second);
    assert_eq!(state.read(|v| *v), (2, 20));
    second.replace((3, 30));
    assert_eq!(state.read(|v| *v), (3, 30));
}

#[test]
fn queue_drain_waits_for_in_flight_write_and_retains_failure() {
    let queue = settings_state::WriteQueue::<u8, 2>::new();
    queue.try_send(1).unwrap();
    assert_eq!(block_on(queue.receive()), 1);
    assert_eq!(queue.len(), 0);
    assert_eq!(queue.pending(), 1); // Empty channel is not durable completion.
    queue.complete(false);
    assert_eq!(queue.pending(), 0);
    assert!(queue.failed());
    queue.try_send(2).unwrap();
    assert_eq!(block_on(queue.receive()), 2);
    queue.complete(true);
    assert!(queue.failed()); // Later success cannot conceal lost accepted write.
}

#[test]
fn rejected_batch_keeps_queue_and_pending_count_unchanged() {
    let queue = settings_state::WriteQueue::<u8, 2>::new();
    queue.try_send(1).unwrap();
    let mut batch = heapless::Vec::new();
    batch.push(2).unwrap();
    batch.push(3).unwrap();
    assert!(queue.try_send_batch(batch).is_err());
    assert_eq!(queue.pending(), 1);
    assert_eq!(queue.len(), 1);
    assert_eq!(block_on(queue.receive()), 1);
    queue.complete(true);
    assert_eq!(queue.pending(), 0);
    let mut batch = heapless::Vec::new();
    batch.push(4).unwrap();
    batch.push(5).unwrap();
    queue.try_send_batch(batch).unwrap();
    assert!(queue.try_send(6).is_err());
    assert_eq!(queue.pending(), 2);
    assert_eq!(block_on(queue.receive()), 4);
    queue.complete(true);
    assert_eq!(block_on(queue.receive()), 5);
    queue.complete(true);
    assert_eq!(queue.pending(), 0);
}
