/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Probes for the `no-panic` detector. The name carries the expectation:
//!
//! - `fail_*` can panic and MUST be reported.
//! - `ok_*` cannot panic and MUST be proven.
//! - `boundary_*` stands for a `#[panic_boundary]` function (this crate cannot
//!   use the macro, which only adds `#[inline(never)]`, so the attribute is
//!   written by hand). It really panics, must not be proven or reported as
//!   failing, and must be listed as a boundary.
//!
//! The tests read this file, so add a probe by adding a function with the
//! right prefix (and a call from `_start` so it reaches the firmware). Every
//! probe takes a runtime value so nothing is folded away.
//!
//! Rebuild `../panic_fixture.elf` after editing: `cargo xtask regen-panic-fixture`.

#![no_std]
#![no_main]

use core::cell::RefCell;
use core::hint::black_box;
use core::num::NonZeroU8;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

static BUF: [u8; 8] = [1, 2, 3, 4, 5, 6, 7, 8];
static SELECTOR: u8 = 0;

// ---- Must be reported ------------------------------------------------------

#[inline(never)]
fn fail_unwrap(x: u8) -> u8 {
    BUF.get(x as usize).copied().unwrap()
}

#[inline(never)]
fn fail_expect(x: u8) -> u8 {
    Some(x).filter(|v| *v > 3).expect("bad")
}

#[inline(never)]
fn fail_explicit_panic(x: u8) -> u8 {
    if x == 77 {
        panic!("boom")
    }
    x
}

#[inline(never)]
fn fail_div_zero(x: u8) -> u8 {
    100 / x
}

#[inline(never)]
fn fail_rem_zero(x: u8) -> u8 {
    100 % x
}

#[inline(never)]
fn fail_index(x: u8) -> u8 {
    BUF[x as usize]
}

#[inline(never)]
fn fail_slice_range(x: u8) -> u8 {
    BUF[x as usize..x as usize + 2][0]
}

#[inline(never)]
fn fail_assert(x: u8) -> u8 {
    assert!(x != 5);
    x
}

#[inline(never)]
fn fail_result_unwrap(x: u8) -> u8 {
    u8::try_from(u32::from(x).wrapping_mul(3)).unwrap()
}

#[inline(never)]
fn fail_refcell_double_borrow(x: u8) -> u8 {
    let cell = RefCell::new(x);
    let first = cell.borrow_mut();
    if x > 3 {
        let _second = cell.borrow_mut();
    }
    *first
}

#[inline(never)]
fn fail_unreachable_macro(x: u8) -> u8 {
    match x & 3 {
        0 => 1,
        1 => 2,
        2 => 3,
        _ => unreachable!(),
    }
}

#[inline(never)]
fn fail_copy_from_slice_length(x: u8) -> u8 {
    let mut dst = [0u8; 8];
    dst.copy_from_slice(&BUF[..(x % 9) as usize]);
    dst[0]
}

/// A computed (`tbb`/`tbh`) jump to a panicking arm.
#[inline(never)]
fn fail_jump_table_panic_arm(x: u8) -> u8 {
    match x {
        0 => x.wrapping_mul(3),
        1 => x ^ 0x55,
        2 => x.rotate_left(3),
        3 => panic!("arm"),
        4 => x.wrapping_sub(9),
        5 => !x,
        6 => x << 2,
        7 => x | 0x81,
        _ => x,
    }
}

#[inline(never)]
fn helper_that_panics(x: u8) -> u8 {
    BUF[x as usize]
}

#[inline(never)]
fn fail_calls_panicking_function(x: u8) -> u8 {
    helper_that_panics(x).wrapping_add(1)
}

#[inline(never)]
fn middle_calls_panicking_function(x: u8) -> u8 {
    helper_that_panics(x).wrapping_add(2)
}

/// The panic is two calls away: only call-graph propagation finds it.
#[inline(never)]
fn fail_transitive_call(x: u8) -> u8 {
    middle_calls_panicking_function(x) ^ 1
}

#[inline(never)]
fn fail_indirect_call(f: fn(u8) -> u8, x: u8) -> u8 {
    f(x)
}

#[inline(always)]
fn inlined_index(x: u8) -> u8 {
    BUF[x as usize]
}

/// The panic site lives in inlined code, not in this function's own body.
#[inline(never)]
fn fail_through_inlining(x: u8) -> u8 {
    inlined_index(x).wrapping_add(1)
}

#[inline(never)]
fn fail_generic<T: Into<u32>>(x: T) -> u8 {
    BUF[x.into() as usize]
}

/// Loop exits belong to safe inlined work, not the later conditional panic.
#[inline(always)]
fn ok_inlined_search(x: u8) -> u8 {
    for (index, value) in BUF.iter().enumerate() {
        if *value == x {
            return index as u8;
        }
    }
    8
}

#[inline(never)]
fn fail_after_inlined_search(x: u8) -> u8 {
    let found = ok_inlined_search(x);
    black_box(found);
    assert!(x != 77);
    found
}

// ---- Must be proven --------------------------------------------------------

#[inline(never)]
fn ok_wrapping(x: u8) -> u8 {
    x.wrapping_add(1)
}

/// Documents a deliberate gap: release builds have overflow checks off, so
/// this is not a panic site in shipped firmware and is not reported.
#[inline(never)]
fn ok_overflow_is_not_checked(x: u8) -> u8 {
    x + 200
}

#[inline(never)]
fn ok_checked_div(x: u8) -> u8 {
    100u8.checked_div(x).unwrap_or(0)
}

#[inline(never)]
fn ok_get_with_default(x: u8) -> u8 {
    BUF.get(x as usize).copied().unwrap_or(0)
}

#[inline(never)]
fn ok_saturating(x: u8) -> u8 {
    x.saturating_add(250).saturating_sub(3)
}

#[inline(never)]
fn ok_nonzero_rem(x: u8) -> u8 {
    NonZeroU8::new(x).map_or(0, |divisor| 100 % divisor)
}

#[inline(never)]
fn ok_array_destructure(x: u8) -> u32 {
    let [a, b, c, d] = [x, x ^ 1, x ^ 2, x ^ 3];
    u32::from_le_bytes([a, b, c, d])
}

#[inline(never)]
fn ok_loop_over_slice(x: u8) -> u32 {
    let mut total = 0u32;
    for byte in &BUF[..(x & 7) as usize] {
        total = total.wrapping_add(u32::from(*byte));
    }
    total
}

/// Indexing the compiler can prove in bounds needs no check.
#[inline(never)]
fn ok_masked_index(x: u8) -> u8 {
    BUF[(x & 7) as usize]
}

#[inline(never)]
fn ok_as_chunks(x: u8) -> usize {
    BUF[..(x & 7) as usize].as_chunks::<2>().0.len()
}

// Distinct out-of-line arms: trivial arms collapse into arithmetic, and the
// compiler only builds a jump table when each arm needs its own code.
#[inline(never)]
fn arm_0(x: u8) -> u8 {
    x.wrapping_mul(3)
}
#[inline(never)]
fn arm_1(x: u8) -> u8 {
    x ^ 0x55
}
#[inline(never)]
fn arm_2(x: u8) -> u8 {
    x.rotate_left(3)
}
#[inline(never)]
fn arm_3(x: u8) -> u8 {
    x.wrapping_add(7)
}
#[inline(never)]
fn arm_4(x: u8) -> u8 {
    x.wrapping_sub(9)
}
#[inline(never)]
fn arm_5(x: u8) -> u8 {
    !x
}
#[inline(never)]
fn arm_6(x: u8) -> u8 {
    x << 2
}
#[inline(never)]
fn arm_7(x: u8) -> u8 {
    x | 0x81
}

/// A jump table with no panicking arm: must not be a false alarm. Arms take a
/// second runtime value; with only `x` the compiler folds each arm to a
/// constant (inside arm N, `x` is N) and builds a lookup table instead.
#[inline(never)]
fn ok_jump_table(x: u8, y: u8) -> u8 {
    match x {
        0 => arm_0(y),
        1 => arm_1(y),
        2 => arm_2(y),
        3 => arm_3(y),
        4 => arm_4(y),
        5 => arm_5(y),
        6 => arm_6(y),
        7 => arm_7(y),
        _ => y,
    }
}

// ---- Panic boundary --------------------------------------------------------

/// Stands in for card I/O: panics, and is trusted by its callers.
#[inline(never)]
fn boundary_card_io(x: u8) -> u8 {
    BUF[x as usize]
}

/// Calls the boundary directly: must be proven even though the boundary panics.
#[inline(never)]
fn ok_calls_boundary(x: u8) -> u8 {
    boundary_card_io(x).wrapping_add(1)
}

// ---- Entry point: calls every probe with a runtime value --------------------

fn selector() -> u8 {
    // SAFETY: reading a valid static; volatile keeps the value opaque.
    unsafe { core::ptr::read_volatile(&SELECTOR) }
}

#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    let k = selector();
    let mut sink = 0u32;
    let mut add = |value: u32| sink = black_box(sink.wrapping_add(value));
    match k % 34 {
        0 => add(fail_unwrap(k).into()),
        1 => add(fail_expect(k).into()),
        2 => add(fail_explicit_panic(k).into()),
        3 => add(fail_div_zero(k).into()),
        4 => add(fail_rem_zero(k).into()),
        5 => add(fail_index(k).into()),
        6 => add(fail_slice_range(k).into()),
        7 => add(fail_assert(k).into()),
        8 => add(fail_result_unwrap(k).into()),
        9 => add(fail_refcell_double_borrow(k).into()),
        10 => add(fail_unreachable_macro(k).into()),
        11 => add(fail_copy_from_slice_length(k).into()),
        12 => add(fail_jump_table_panic_arm(k).into()),
        13 => add(fail_calls_panicking_function(k).into()),
        14 => add(fail_indirect_call(ok_wrapping, k).into()),
        15 => add(fail_indirect_call(ok_saturating, k).into()),
        16 => add(fail_through_inlining(k).into()),
        17 => add(fail_generic(k).into()),
        18 => add(fail_generic(u16::from(k)).into()),
        19 => add(ok_wrapping(k).into()),
        20 => add(ok_overflow_is_not_checked(k).into()),
        21 => add(ok_checked_div(k).into()),
        22 => add(ok_get_with_default(k).into()),
        23 => add(ok_saturating(k).into()),
        24 => add(ok_nonzero_rem(k).into()),
        25 => add(ok_array_destructure(k)),
        26 => add(ok_loop_over_slice(k)),
        27 => add(ok_masked_index(k).into()),
        28 => add(ok_as_chunks(k) as u32),
        29 => add(ok_jump_table(k, k.wrapping_add(1)).into()),
        30 => add(fail_transitive_call(k).into()),
        31 => add(fail_after_inlined_search(k).into()),
        32 => add(boundary_card_io(k).into()),
        33 => add(ok_calls_boundary(k).into()),
        _ => {}
    }
    loop {}
}
