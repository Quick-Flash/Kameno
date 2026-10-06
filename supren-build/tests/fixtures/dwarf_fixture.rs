/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// Source for `dwarf_fixture.elf`, the input to the DWARF tests in
// `supren-build/src/no_panic/dwarf.rs`. The tests find each function by
// searching this file for `FIXTURE:<name>` markers, so lines may move freely.
// Regenerate (from this directory) after editing:
//
//   rustc --edition 2021 --target thumbv8m.main-none-eabihf --crate-type bin \
//     -C panic=abort -C opt-level=1 -C debuginfo=2 -C relocation-model=static \
//     -C linker=rust-lld -C linker-flavor=ld.lld -C link-arg=-Ttext=0x10000000 \
//     -C link-arg=--entry=_start -C link-arg=--gc-sections \
//     --remap-path-prefix="$PWD=/fixture" dwarf_fixture.rs -o dwarf_fixture.elf

#![no_std]
#![no_main]

use core::future::Future;
use core::hint::black_box;
use core::pin::pin;
use core::task::{Context, Poll, Waker};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

// FIXTURE:plain
#[inline(never)]
fn plain(x: u32) -> u32 {
    x.wrapping_mul(3)
}

// FIXTURE:inlined (inlined into both callers, never emitted out of line)
#[inline(always)]
fn inlined(x: u32) -> u32 {
    x ^ 0x5a5a
}

#[inline(never)]
fn caller_a(x: u32) -> u32 {
    inlined(x).wrapping_add(1)
}

#[inline(never)]
fn caller_b(x: u32) -> u32 {
    inlined(x).wrapping_add(2)
}

// FIXTURE:generic (two instantiations, each its own out-of-line body)
#[inline(never)]
fn generic<T: Into<u32>>(x: T) -> u32 {
    x.into().wrapping_add(7)
}

// FIXTURE:async_body (the real code lives in the future's poll function)
async fn async_body(x: u32) -> u32 {
    x.wrapping_add(1)
}

// FIXTURE:dead (never called: the linker discards it)
#[inline(never)]
#[allow(dead_code)]
fn dead(x: u32) -> u32 {
    x.wrapping_sub(11)
}

fn block_on<F: Future>(future: F) -> F::Output {
    let mut future = pin!(future);
    let mut context = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(value) = future.as_mut().poll(&mut context) {
            return value;
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    let x = black_box(1u32);
    let total = plain(x)
        .wrapping_add(caller_a(x))
        .wrapping_add(caller_b(x))
        .wrapping_add(generic(black_box(1u8)))
        .wrapping_add(generic(black_box(2u16)))
        .wrapping_add(block_on(async_body(x)));
    black_box(total);
    loop {}
}
