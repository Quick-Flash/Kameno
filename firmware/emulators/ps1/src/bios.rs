// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2019 Ryan Schultz, PCSX-df Team, PCSX team, gameblabla,
// dmitrysmagin, senquack

#![allow(non_snake_case)]
//! PlayStation HLE BIOS. Arguments and results use MIPS registers.
pub(crate) mod hle;

use crate::mem::{bios_ptr, psxMemRead8, psxMemWrite8};
use crate::regs::{PsxRegisters, psxRegs};

const V0: usize = 2;
const V1: usize = 3;
const A0: usize = 4;
const A1: usize = 5;
const A2: usize = 6;
const RA: usize = 31;

// The emulation thread owns the registers for the duration of a BIOS call.
unsafe fn registers<'a>() -> &'a mut PsxRegisters {
    unsafe { &mut *core::ptr::addr_of_mut!(psxRegs) }
}

fn finish(regs: &mut PsxRegisters, value: u32, cycles: u32) {
    if cycles != 0 {
        let elapsed = cycles.wrapping_mul(2);
        regs.gte_busy_refresh(elapsed);
        regs.cycle = regs.cycle.wrapping_add(elapsed);
    }
    regs.gpr[V0] = value;
    regs.pc = regs.gpr[RA];
}

fn digit(byte: u8) -> u32 {
    match byte {
        b'0'..=b'9' => u32::from(byte - b'0'),
        // The HLE BIOS subtracts 0x20 for lowercase letters.
        b'a'..=b'z' => u32::from(byte.to_ascii_uppercase()),
        b'A'..=b'Z' => u32::from(byte - b'A' + 10),
        0x80..=0xff => u32::MAX,
        _ => 0x0098_967f,
    }
}

unsafe extern "C" fn psxBios_todigit() {
    let regs = unsafe { registers() };
    finish(regs, digit(regs.gpr[A0] as u8), 40);
}

// Read through the guest map so an unterminated string cannot walk off RAM.
unsafe fn byte_at(regs: &PsxRegisters, addr: u32) -> Option<u8> {
    unsafe { bios_ptr(regs, addr).map(|ptr| *ptr) }
}

unsafe fn strtol(signed: bool) {
    let regs = unsafe { registers() };
    let mut addr = regs.gpr[A0];
    if addr == 0 || unsafe { bios_ptr(regs, addr) }.is_none() {
        finish(regs, 0, 12);
        return;
    }
    let mut cycles = 12u32;
    let byte = |address| unsafe { byte_at(regs, address) }.unwrap_or(0);
    while matches!(byte(addr), b'\t'..=b'\r' | b' ') {
        addr = addr.wrapping_add(1);
        cycles = cycles.wrapping_add(9);
    }
    let mut negative = false;
    while signed && byte(addr) == b'-' {
        negative = true;
        addr = addr.wrapping_add(1);
        cycles = cycles.wrapping_add(4);
    }
    let mut base = regs.gpr[A2];
    if base == 0 || base > 36 {
        base = 10;
    }
    // Original BIOS consumes a leading zero alone. Only O selects octal.
    match byte(addr) {
        b'0' => addr = addr.wrapping_add(1),
        b'o' | b'O' => {
            base = 8;
            addr = addr.wrapping_add(1);
        }
        _ => {}
    }
    let mut value = 0u32;
    loop {
        let d = digit(byte(addr));
        cycles = cycles.wrapping_add(40);
        if d >= base {
            break;
        }
        value = value.wrapping_mul(base).wrapping_add(d);
        addr = addr.wrapping_add(1);
        cycles = cycles.wrapping_add(12);
    }
    if negative {
        value = value.wrapping_neg();
    }
    let end = regs.gpr[A1];
    if end != 0 {
        for (i, b) in addr.to_le_bytes().into_iter().enumerate() {
            if let Some(ptr) = unsafe { bios_ptr(regs, end.wrapping_add(i as u32)) } {
                unsafe { *ptr = b };
            }
        }
    }
    finish(regs, value, cycles.wrapping_add(100));
}

unsafe extern "C" fn psxBios_strtoul() {
    unsafe { strtol(false) };
}

unsafe extern "C" fn psxBios_strtol() {
    unsafe { strtol(true) };
}

unsafe extern "C" fn psxBios_abs() {
    let regs = unsafe { registers() };
    finish(regs, (regs.gpr[A0] as i32).unsigned_abs(), 0);
}

unsafe extern "C" fn psxBios_labs() {
    unsafe { psxBios_abs() };
}

unsafe extern "C" fn psxBios_atoi() {
    let regs = unsafe { registers() };
    let mut addr = regs.gpr[A0];
    let byte = |address| unsafe { byte_at(regs, address) }.unwrap_or(0);
    while matches!(byte(addr), b' ' | b'\t') {
        addr = addr.wrapping_add(1);
    }
    let negative = byte(addr) == b'-';
    if negative || byte(addr) == b'+' {
        addr = addr.wrapping_add(1);
    }
    let mut value = 0u32;
    while let d @ b'0'..=b'9' = byte(addr) {
        value = value.wrapping_mul(10).wrapping_add(u32::from(d - b'0'));
        addr = addr.wrapping_add(1);
    }
    finish(
        regs,
        if negative {
            value.wrapping_neg()
        } else {
            value
        },
        0,
    );
}

unsafe extern "C" fn psxBios_atol() {
    unsafe { psxBios_atoi() };
}

// Saved order is RA, SP, FP, S0–S7, GP. Exception return uses this layout too.
const SAVED: [usize; 12] = [RA, 29, 30, 16, 17, 18, 19, 20, 21, 22, 23, 28];

unsafe extern "C" fn psxBios_setjmp() {
    let regs = unsafe { registers() };
    let start = regs.gpr[A0] & 0x1f_fffc;
    for (i, index) in SAVED.into_iter().enumerate() {
        let offset = (start as usize + i * 4) & 0x1f_ffff;
        unsafe {
            regs.ptrs
                .psx_m
                .add(offset)
                .cast::<u32>()
                .write_unaligned(regs.gpr[index].to_le())
        };
    }
    finish(regs, 0, 15);
}

unsafe fn load_jump(regs: &mut PsxRegisters, start: usize) {
    for (i, index) in SAVED.into_iter().enumerate() {
        let offset = (start + i * 4) & 0x1f_ffff;
        regs.gpr[index] =
            u32::from_le(unsafe { regs.ptrs.psx_m.add(offset).cast::<u32>().read_unaligned() });
    }
}

unsafe extern "C" fn psxBiosLongjmpLoad(buffer: *const u8) {
    let regs = unsafe { registers() };
    let start = unsafe { buffer.offset_from(regs.ptrs.psx_m) } as usize;
    unsafe { load_jump(regs, start) };
}

unsafe extern "C" fn psxBios_longjmp() {
    let regs = unsafe { registers() };
    unsafe { load_jump(regs, (regs.gpr[A0] & 0x1f_fffc) as usize) };
    finish(regs, regs.gpr[A1], 15);
}

unsafe fn append(bounded: bool) {
    let regs = unsafe { registers() };
    let (mut dst, mut src) = (regs.gpr[A0], regs.gpr[A1]);
    if dst == 0 || src == 0 {
        finish(regs, 0, 6);
        return;
    }
    let mut cycles = 22u32;
    while unsafe { psxMemRead8(regs, dst) } != 0 {
        dst = dst.wrapping_add(1);
        cycles = cycles.wrapping_add(4);
    }
    let mut remaining = regs.gpr[A2] as i32;
    loop {
        let value = unsafe { psxMemRead8(regs, src) };
        if value == 0 || (bounded && remaining <= 0) {
            break;
        }
        unsafe { psxMemWrite8(regs, dst, u32::from(value)) };
        dst = dst.wrapping_add(1);
        src = src.wrapping_add(1);
        remaining = remaining.wrapping_sub(1);
        cycles = cycles.wrapping_add(if bounded { 8 } else { 6 });
    }
    unsafe { psxMemWrite8(regs, dst, 0) };
    regs.gpr[A1] = src;
    finish(regs, regs.gpr[A0], cycles);
}

unsafe extern "C" fn psxBios_strcat() {
    unsafe { append(false) };
}

unsafe extern "C" fn psxBios_strncat() {
    unsafe { append(true) };
}

unsafe fn compare(bounded: bool) {
    let regs = unsafe { registers() };
    let (left, right) = (regs.gpr[A0], regs.gpr[A1]);
    if left == 0 || right == 0 {
        finish(
            regs,
            (i32::from(left != 0) - i32::from(right != 0)) as u32,
            0,
        );
        return;
    }
    let mut count = 0u32;
    let mut remaining = regs.gpr[A2] as i32;
    let result = loop {
        if bounded {
            remaining = remaining.wrapping_sub(1);
            if remaining < 0 {
                break 0;
            }
        }
        let a = unsafe { byte_at(regs, left.wrapping_add(count)) }.unwrap_or(0);
        let b = unsafe { byte_at(regs, right.wrapping_add(count)) }.unwrap_or(0);
        if a != b {
            break (a as core::ffi::c_char as i32 - b as core::ffi::c_char as i32) as u32;
        }
        if a == 0 {
            if !bounded {
                count = count.wrapping_add(1);
            }
            break 0;
        }
        count = count.wrapping_add(1);
    };
    if bounded {
        regs.gpr[A2] = remaining as u32;
        regs.gpr[V1] = remaining.wrapping_add(1) as u32;
    } else {
        regs.gpr[V1] = count - u32::from(result == 0);
    }
    regs.gpr[A0] = left.wrapping_add(count);
    regs.gpr[A1] = right.wrapping_add(count);
    finish(regs, result, 0);
}

unsafe extern "C" fn psxBios_strcmp() {
    unsafe { compare(false) };
}

unsafe extern "C" fn psxBios_strncmp() {
    unsafe { compare(true) };
}

unsafe extern "C" fn psxBios_strcpy() {
    let regs = unsafe { registers() };
    let (mut dst, mut src) = (regs.gpr[A0], regs.gpr[A1]);
    if dst == 0 || src == 0 {
        finish(regs, 0, 0);
        return;
    }
    loop {
        let value = unsafe { psxMemRead8(regs, src) };
        unsafe { psxMemWrite8(regs, dst, u32::from(value)) };
        if value == 0 {
            break;
        }
        dst = dst.wrapping_add(1);
        src = src.wrapping_add(1);
    }
    finish(regs, regs.gpr[A0], 0);
}

unsafe extern "C" fn psxBios_strncpy() {
    let regs = unsafe { registers() };
    let (dst, src) = (regs.gpr[A0], regs.gpr[A1]);
    if dst == 0 || src == 0 {
        finish(regs, 0, 0);
        return;
    }
    let mut value = 1;
    for i in 0..(regs.gpr[A2] as i32).max(0) as u32 {
        if value != 0 {
            value = unsafe { byte_at(regs, src.wrapping_add(i)) }.unwrap_or(0);
        }
        let Some(ptr) = (unsafe { bios_ptr(regs, dst.wrapping_add(i)) }) else {
            break;
        };
        unsafe { *ptr = value };
    }
    finish(regs, dst, 0);
}

unsafe extern "C" fn psxBios_strlen() {
    let regs = unsafe { registers() };
    let addr = regs.gpr[A0];
    let mut len = 0u32;
    if addr != 0 {
        while unsafe { psxMemRead8(regs, addr.wrapping_add(len)) } != 0 {
            len = len.wrapping_add(1);
        }
    }
    finish(regs, len, 0);
}

unsafe fn find_char(last: bool) {
    let regs = unsafe { registers() };
    let mut addr = regs.gpr[A0];
    let mut found = 0;
    if addr != 0 {
        while let Some(value) = unsafe { byte_at(regs, addr) } {
            if value as core::ffi::c_char as u32 == regs.gpr[A1] {
                found = addr;
                if !last {
                    break;
                }
            }
            if value == 0 {
                break;
            }
            addr = addr.wrapping_add(1);
        }
    }
    finish(regs, found, 0);
}

unsafe extern "C" fn psxBios_index() {
    unsafe { find_char(false) };
}

unsafe extern "C" fn psxBios_rindex() {
    unsafe { find_char(true) };
}

unsafe extern "C" fn psxBios_strchr() {
    unsafe { find_char(false) };
}

unsafe extern "C" fn psxBios_strrchr() {
    unsafe { find_char(true) };
}

unsafe fn span(regs: &PsxRegisters, start: u32, accept: bool) -> u32 {
    let mut len = 0u32;
    while let Some(value) = unsafe { byte_at(regs, start.wrapping_add(len)) } {
        if value == 0 {
            break;
        }
        let mut set = regs.gpr[A1];
        let matched = loop {
            match unsafe { byte_at(regs, set) } {
                None | Some(0) => break false,
                Some(c) if c == value => break true,
                _ => set = set.wrapping_add(1),
            }
        };
        if matched != accept {
            break;
        }
        len = len.wrapping_add(1);
    }
    len
}

unsafe extern "C" fn psxBios_strpbrk() {
    let regs = unsafe { registers() };
    let start = regs.gpr[A0];
    let addr = start.wrapping_add(unsafe { span(regs, start, false) });
    // The original BIOS returns the start address on a miss.
    let result = if unsafe { byte_at(regs, addr) }.unwrap_or(0) == 0 {
        start
    } else {
        addr
    };
    finish(regs, result, 0);
}

unsafe extern "C" fn psxBios_strspn() {
    let regs = unsafe { registers() };
    let len = unsafe { span(regs, regs.gpr[A0], true) };
    finish(regs, len, 0);
}

unsafe extern "C" fn psxBios_strcspn() {
    let regs = unsafe { registers() };
    let len = unsafe { span(regs, regs.gpr[A0], false) };
    finish(regs, len, 0);
}

unsafe extern "C" fn psxBios_strtok() {
    let regs = unsafe { registers() };
    let mut addr = regs.gpr[A0];
    addr = addr.wrapping_add(unsafe { span(regs, addr, true) });
    if unsafe { byte_at(regs, addr) }.unwrap_or(0) == 0 {
        finish(regs, 0, 0);
        return;
    }
    let end = addr.wrapping_add(unsafe { span(regs, addr, false) });
    if let Some(ptr) = unsafe { bios_ptr(regs, end) } {
        unsafe { *ptr = 0 };
    }
    finish(regs, addr, 0);
}

unsafe extern "C" fn psxBios_strstr() {
    let regs = unsafe { registers() };
    let mut start = regs.gpr[A0];
    let byte = |addr| unsafe { byte_at(regs, addr) }.unwrap_or(0);
    while byte(start) != 0 {
        let mut end = start;
        let mut needle = regs.gpr[A1];
        while byte(end) != 0 && byte(end) == byte(needle) {
            end = end.wrapping_add(1);
            needle = needle.wrapping_add(1);
        }
        if byte(needle) == 0 {
            finish(regs, start, 0);
            return;
        }
        // BIOS advances past the entire partial match.
        start = end.wrapping_add(1);
    }
    finish(regs, 0, 0);
}

unsafe extern "C" fn psxBios_toupper() {
    let regs = unsafe { registers() };
    let value = (regs.gpr[A0] as u8).to_ascii_uppercase();
    finish(regs, value as i8 as u32, 0);
}

unsafe extern "C" fn psxBios_tolower() {
    let regs = unsafe { registers() };
    let value = (regs.gpr[A0] as u8).to_ascii_lowercase();
    finish(regs, value as i8 as u32, 0);
}

// BIOS writes invalidate translated instructions, even for direct RAM stores.
unsafe fn clear_code(addr: u32, len: u32) {
    let cpu = unsafe { crate::r3000a::psxCpu };
    if let Some(clear) = unsafe { cpu.as_ref() }.and_then(|cpu| cpu.clear) {
        unsafe { clear(addr, len.div_ceil(4)) };
    }
}

unsafe fn copy_bytes(swapped: bool, move_bytes: bool) {
    let regs = unsafe { registers() };
    let first = regs.gpr[A0];
    let second = regs.gpr[A1];
    let len = regs.gpr[A2];
    if first == 0 {
        finish(regs, 0, 4);
        return;
    }
    regs.gpr[V1] = first;
    if len as i32 <= 0 {
        finish(regs, first, 5);
        return;
    }
    let (dst, src) = if swapped {
        (second, first)
    } else {
        (first, second)
    };
    if move_bytes && dst > src && dst < src.wrapping_add(len) {
        // Backward overlap includes one extra byte in the original HLE BIOS.
        for i in (0..=len).rev() {
            let value = unsafe { byte_at(regs, src.wrapping_add(i)) };
            let target = unsafe { bios_ptr(regs, dst.wrapping_add(i)) };
            if let (Some(value), Some(target)) = (value, target) {
                unsafe { *target = value };
            }
        }
        unsafe { clear_code(dst, len + 1) };
        regs.gpr[A0] = first.wrapping_sub(1);
        regs.gpr[A1] = second.wrapping_sub(1);
        regs.gpr[A2] = u32::MAX;
        finish(regs, first, (len + 1).wrapping_mul(8).wrapping_add(15));
    } else {
        for i in 0..len {
            let value = unsafe { psxMemRead8(regs, src.wrapping_add(i)) };
            unsafe { psxMemWrite8(regs, dst.wrapping_add(i), u32::from(value)) };
        }
        unsafe { clear_code(dst, len) };
        regs.gpr[A0] = first.wrapping_add(len);
        regs.gpr[A1] = second.wrapping_add(len);
        regs.gpr[A2] = 0;
        finish(regs, first, len.wrapping_mul(6).wrapping_add(5));
    }
}

unsafe extern "C" fn psxBios_bcopy() {
    unsafe { copy_bytes(true, false) };
}

unsafe extern "C" fn psxBios_memcpy() {
    unsafe { copy_bytes(false, false) };
}

unsafe extern "C" fn psxBios_memmove() {
    unsafe { copy_bytes(false, true) };
}

unsafe fn fill_bytes(zero: bool) {
    let regs = unsafe { registers() };
    let dst = regs.gpr[A0];
    let length_reg = if zero { A1 } else { A2 };
    let len = regs.gpr[length_reg];
    if dst == 0 || len as i32 <= 0 {
        finish(regs, 0, 6);
        return;
    }
    let value = if zero { 0 } else { regs.gpr[A1] as u8 };
    for i in 0..len {
        if let Some(ptr) = unsafe { bios_ptr(regs, dst.wrapping_add(i)) } {
            unsafe { *ptr = value };
        }
    }
    unsafe { clear_code(dst, len) };
    regs.gpr[A0] = dst.wrapping_add(len);
    regs.gpr[length_reg] = 0;
    finish(regs, dst, len.wrapping_mul(4).wrapping_add(5));
}

unsafe extern "C" fn psxBios_bzero() {
    unsafe { fill_bytes(true) };
}

unsafe extern "C" fn psxBios_memset() {
    unsafe { fill_bytes(false) };
}

unsafe extern "C" fn psxBios_bcmp() {
    let regs = unsafe { registers() };
    let (left, right) = (regs.gpr[A0], regs.gpr[A1]);
    let mut result = 0;
    if left != 0 && right != 0 {
        let byte = |addr| unsafe { byte_at(regs, addr) }.unwrap_or(0) as core::ffi::c_char as i32;
        let mut offset = 0u32;
        let mut remaining = regs.gpr[A2] as i32;
        loop {
            let count = remaining;
            remaining = remaining.wrapping_sub(1);
            if count <= 0 {
                break;
            }
            let different = byte(left.wrapping_add(offset)) != byte(right.wrapping_add(offset));
            offset += 1;
            if different {
                // HLE returns the difference of the bytes after the mismatch.
                result =
                    (byte(left.wrapping_add(offset)) - byte(right.wrapping_add(offset))) as u32;
                break;
            }
        }
        regs.gpr[A2] = remaining as u32;
    }
    finish(regs, result, 0);
}

unsafe extern "C" fn psxBios_memcmp() {
    unsafe { psxBios_bcmp() };
}

unsafe extern "C" fn psxBios_memchr() {
    let regs = unsafe { registers() };
    let start = regs.gpr[A0];
    let len = regs.gpr[A2];
    if start == 0 || len > i32::MAX as u32 {
        regs.pc = regs.gpr[RA];
        return;
    }
    let needle = regs.gpr[A1] as i8 as i32;
    for i in 0..len {
        let addr = start.wrapping_add(i);
        if unsafe { byte_at(regs, addr) }.is_some_and(|b| b as core::ffi::c_char as i32 == needle) {
            regs.gpr[A2] = len - i - 1;
            finish(regs, addr, 0);
            return;
        }
    }
    regs.gpr[A2] = u32::MAX;
    finish(regs, 0, 0);
}

const RANDOM_SEED: usize = 0x9010;

unsafe extern "C" fn psxBios_rand() {
    let regs = unsafe { registers() };
    let seed = unsafe { regs.ptrs.psx_m.add(RANDOM_SEED).cast::<u32>() };
    let next = u32::from_le(unsafe { seed.read() })
        .wrapping_mul(1103515245)
        .wrapping_add(12345);
    unsafe { seed.write(next.to_le()) };
    regs.gpr[V1] = next;
    finish(regs, (next >> 16) & 0x7fff, 49);
}

unsafe extern "C" fn psxBios_srand() {
    let regs = unsafe { registers() };
    let seed = unsafe { regs.ptrs.psx_m.add(RANDOM_SEED).cast::<u32>() };
    unsafe { seed.write(regs.gpr[A0].to_le()) };
    finish(regs, regs.gpr[V0], 3);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mem::{psxMemInit, psxMemShutdown};
    use crate::r3000a::psxBiosJumpTest;

    unsafe extern "C" {
        static mut psxInt: crate::regs::R3000Acpu;
        fn kameno_load_bios(rom: *mut u8);
    }

    #[test]
    fn bios_boot_dispatch_and_save_state() {
        // Exercise the HLE table through the Rust CPU dispatcher.
        unsafe {
            assert_eq!(psxMemInit(), 0);
            let regs = &raw mut psxRegs;
            let ram = (*regs).ptrs.psx_m;
            kameno_load_bios((*regs).ptrs.psx_r);
            hle::psxBiosInit();
            crate::r3000a::psxCpu = &raw mut psxInt;
            let hash = |ptr: *const u8, len| {
                core::slice::from_raw_parts(ptr, len)
                    .iter()
                    .fold(0xcbf29ce484222325u64, |h, &byte| {
                        (h ^ u64::from(byte)).wrapping_mul(0x100000001b3)
                    })
            };
            assert_eq!(hash(ram, 0x200000), 0x00ca20bb80a117d9);
            assert_eq!(hash((*regs).ptrs.psx_r, 0x80000), 0x4147103e8d50d8af);
            let dispatch = move |table, index: u32| {
                (*regs).pc = table;
                (*regs).gpr[9] = index;
                (*regs).cycle = 0;
                psxBiosJumpTest(regs);
                assert_eq!((*regs).pc, (*regs).gpr[RA]);
                ((*regs).gpr[V0], (*regs).cycle)
            };
            (*regs).gpr[RA] = 0x8001_0000;
            assert_eq!(dispatch(0xb0, 0x56), (0x674, 6));
            assert_eq!(dispatch(0xb0, 0x57), (0x874, 6));
            (*regs).gpr[A0] = 0x8003_0000;
            (*regs).gpr[A1] = 0x1000;
            assert_eq!(dispatch(0xc0, 8), (0x874, 24));
            let call = |index| dispatch(0xa0, index);
            (*regs).gpr[V0] = 0;
            (*regs).gpr[A0] = 0x8002_0000;
            (*regs).gpr[A1] = 0x1000;
            assert_eq!(call(0x39), (0, 28));
            (*regs).gpr[A0] = 17;
            assert_eq!(call(0x33), (0x8002_0004, 120));
            (*regs).gpr[A0] = (*regs).gpr[V0];
            assert_eq!(call(0x34), (0x8002_0004, 10));
            (*regs).gpr[A0] = b'z' as u32;
            assert_eq!(call(0x0a), (90, 80));
            (*regs).gpr[A0] = b'Z' as u32;
            assert_eq!(call(0x0a), (35, 80));
            (*regs).gpr[A0] = 0xff;
            assert_eq!(call(0x0a), (u32::MAX, 80));
            (*regs).gpr[A0] = 0x8000_0000;
            assert_eq!(call(0x0e), (0x8000_0000, 0));
            assert_eq!(call(0x0f), (0x8000_0000, 0));

            let text = b" --O17!\0";
            text.as_ptr()
                .copy_to_nonoverlapping(ram.add(0x10000), text.len());
            (*regs).gpr[A0] = 0x8001_0000;
            (*regs).gpr[A1] = 0xa001_0020;
            (*regs).gpr[A2] = 10;
            assert_eq!(call(0x0d), (15u32.wrapping_neg(), 546));
            assert_eq!(ram.add(0x10020).cast::<u32>().read_unaligned(), 0x8001_0006);
            assert_eq!(call(0x0c), (0, 322));
            assert_eq!(ram.add(0x10020).cast::<u32>().read_unaligned(), 0x8001_0001);
            let text = b"0x10\0";
            text.as_ptr()
                .copy_to_nonoverlapping(ram.add(0x10000), text.len());
            assert_eq!(call(0x0c), (0, 304));
            assert_eq!(ram.add(0x10020).cast::<u32>().read_unaligned(), 0x8001_0001);
            (*regs).gpr[A0] = 0;
            assert_eq!(call(0x0d), (0, 24));

            let text = b"\t-2147483648\0";
            text.as_ptr()
                .copy_to_nonoverlapping(ram.add(0x10000), text.len());
            (*regs).gpr[A0] = 0x8001_0000;
            assert_eq!(call(0x10), (0x8000_0000, 0));
            assert_eq!(call(0x11), (0x8000_0000, 0));

            (*regs).gpr[A0] = 0x8001_0040;
            for index in SAVED {
                (*regs).gpr[index] = 0x1000 + index as u32;
            }
            assert_eq!(call(0x13), (0, 30));
            for (i, index) in SAVED.into_iter().enumerate() {
                assert_eq!(
                    ram.add(0x10040 + i * 4).cast::<u32>().read_unaligned(),
                    0x1000 + index as u32
                );
                (*regs).gpr[index] = 0;
            }
            (*regs).gpr[A1] = 7;
            assert_eq!(call(0x14), (7, 30));
            for index in SAVED {
                assert_eq!((*regs).gpr[index], 0x1000 + index as u32);
                (*regs).gpr[index] = 0;
            }
            psxBiosLongjmpLoad(ram.add(0x10040));
            assert_eq!((*regs).gpr[RA], 0x101f);
            let dst = 0x8001_0000;
            let src = 0xa001_0020;
            let put = |offset: usize, text: &[u8]| {
                text.as_ptr()
                    .copy_to_nonoverlapping(ram.add(offset), text.len());
            };
            let args = move |a, b, n| {
                (*regs).gpr[A0] = a;
                (*regs).gpr[A1] = b;
                (*regs).gpr[A2] = n;
            };
            put(0x10000, b"ab\0");
            put(0x10020, b"cdef\0");
            args(dst, src, 2);
            assert_eq!(call(0x16), (dst, 92));
            assert_eq!((*regs).gpr[A1], src + 2);
            assert_eq!(call(0x1b), (4, 0));
            args(dst, src, 0);
            assert_eq!(call(0x15), (dst, 124));
            assert_eq!((*regs).gpr[A1], src + 4);
            assert_eq!(call(0x1b), (8, 0));
            args(dst, src, 0);
            assert_eq!(call(0x19), (dst, 0));
            assert_eq!(call(0x17), (0, 0));
            assert_eq!((*regs).gpr[V1], 4);
            assert_eq!((*regs).gpr[A0], dst + 5);
            assert_eq!((*regs).gpr[A1], src + 5);
            put(0x10020, b"cdZ\0");
            args(dst, src, 3);
            assert_eq!(call(0x18), (11, 0));
            assert_eq!((*regs).gpr[V1], 1);
            assert_eq!((*regs).gpr[A0], dst + 2);
            assert_eq!((*regs).gpr[A1], src + 2);
            assert_eq!((*regs).gpr[A2], 0);
            args(dst, src, 2);
            assert_eq!(call(0x18), (0, 0));
            assert_eq!((*regs).gpr[A2], u32::MAX);
            args(dst, src, 7);
            assert_eq!(call(0x1a), (dst, 0));
            assert_eq!(
                core::slice::from_raw_parts(ram.add(0x10000), 7),
                b"cdZ\0\0\0\0"
            );
            put(0x10000, b"abac\0");
            args(dst, b'a' as u32, 0);
            assert_eq!(call(0x1c), (dst, 0));
            assert_eq!(call(0x1d), (dst + 2, 0));
            assert_eq!(call(0x1e), (dst, 0));
            assert_eq!(call(0x1f), (dst + 2, 0));
            put(0x10020, b"bc\0");
            args(dst, src, 0);
            assert_eq!(call(0x20), (dst + 1, 0));
            assert_eq!(call(0x21), (0, 0));
            assert_eq!(call(0x22), (1, 0));
            put(0x10020, b"z\0");
            assert_eq!(call(0x20), (dst, 0));
            put(0x10020, b"ac\0");
            assert_eq!(call(0x24), (dst + 2, 0));
            put(0x10000, b",,ab,cd\0");
            put(0x10020, b",\0");
            assert_eq!(call(0x23), (dst + 2, 0));
            assert_eq!(*ram.add(0x10004), 0);
            args(b'a' as u32, 0, 0);
            assert_eq!(call(0x25), (65, 0));
            args(b'Z' as u32, 0, 0);
            assert_eq!(call(0x26), (122, 0));
            args(1, 0, 0);
            assert_eq!(call(0x30), (122, 6));
            assert_eq!(call(0x2f), (16838, 98));
            assert_eq!((*regs).gpr[V1], 1103527590);
            put(0x10000, b"abcdef");
            args(dst, src, 4);
            assert_eq!(call(0x27), (dst, 58));
            assert_eq!((*regs).gpr[A0], dst + 4);
            assert_eq!((*regs).gpr[A1], src + 4);
            assert_eq!((*regs).gpr[A2], 0);
            args(dst, 4, 0);
            assert_eq!(call(0x28), (dst, 42));
            assert_eq!((*regs).gpr[A1], 0);
            args(dst, src, 4);
            assert_eq!(call(0x2a), (dst, 58));
            assert_eq!(core::slice::from_raw_parts(ram.add(0x10000), 4), b"abcd");
            args(dst, b'X' as u32, 2);
            assert_eq!(call(0x2b), (dst, 26));
            assert_eq!(core::slice::from_raw_parts(ram.add(0x10000), 4), b"XXcd");
            args(dst, src, 4);
            assert_eq!(call(0x29), ((88u32).wrapping_sub(98), 0));
            assert_eq!((*regs).gpr[A2], 3);
            args(dst, src, 4);
            assert_eq!(call(0x2d), ((88u32).wrapping_sub(98), 0));
            args(dst, b'c' as u32, 4);
            assert_eq!(call(0x2e), (dst + 2, 0));
            assert_eq!((*regs).gpr[A2], 1);
            put(0x10000, b"abcdef");
            args(dst + 1, dst, 3);
            assert_eq!(call(0x2c), (dst + 1, 94));
            assert_eq!(core::slice::from_raw_parts(ram.add(0x10000), 6), b"aabcdf");
            assert_eq!((*regs).gpr[A0], dst);
            assert_eq!((*regs).gpr[A1], dst - 1);
            assert_eq!((*regs).gpr[A2], u32::MAX);
            crate::r3000a::psxCpu = core::ptr::null_mut();
            let state = (*regs).ptrs.psx_r.add(0x40000);
            hle::psxBiosFreeze(1);
            // 32 descriptors, filename, file index, directory, card delay.
            let size = 32 * 48 + 64 + 4 + 72 + 4;
            let saved = hash(state, size);
            state.write_bytes(0x5a, size);
            hle::psxBiosFreeze(0);
            hle::psxBiosFreeze(1);
            assert!(
                core::slice::from_raw_parts(state, size)
                    .iter()
                    .all(|&b| b == 0x5a)
            );
            state.write_bytes(0, size);
            hle::psxBiosFreeze(0);
            hle::psxBiosFreeze(1);
            assert_eq!(hash(state, size), saved);
            psxMemShutdown();
        }
    }
}
