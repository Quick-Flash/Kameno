// Copyright (C) 2026 Midworld Kim
// SPDX-License-Identifier: GPL-3.0-or-later

//! Patch generated RV32 jump slots, branch targets and cache gates.

const NOP: u32 = 0x13;
const T0: u32 = 14;
const SLOT_BYTES: u32 = 8;

fn jal(offset: u32) -> u32 {
    (offset >> 20 & 1) << 31
        | (offset >> 1 & 0x3ff) << 21
        | (offset >> 11 & 1) << 20
        | (offset >> 12 & 0xff) << 12
        | 0x6f
}

fn compressed_jump(offset: u32) -> u32 {
    0xa001
        | (offset >> 11 & 1) << 12
        | (offset >> 4 & 1) << 11
        | (offset >> 8 & 3) << 9
        | (offset >> 10 & 1) << 8
        | (offset >> 6 & 1) << 7
        | (offset >> 7 & 1) << 6
        | (offset >> 1 & 7) << 3
        | (offset >> 5 & 1) << 2
}

fn load_address(addr: u32, jump: bool) -> [u32; 2] {
    let upper = addr.wrapping_add(0x800) & 0xffff_f000;
    let lower = addr << 20 | T0 << 15;
    [
        upper | T0 << 7 | 0x37,
        lower | if jump { 0x67 } else { T0 << 7 | 0x13 },
    ]
}

fn link(from: u32, to: u32, compressed: bool) -> [u32; 2] {
    let offset = to.wrapping_sub(from);
    if compressed && (-2048..2048).contains(&(offset as i32)) {
        [compressed_jump(offset) | 0x10000, NOP]
    } else if (-(1 << 20)..1 << 20).contains(&(offset as i32)) {
        [jal(offset), NOP]
    } else {
        load_address(to, true)
    }
}

// Slots can begin on a halfword boundary. Publish the low halfword first.
unsafe fn write_word(dst: *mut u16, word: u32) {
    unsafe {
        dst.write(word as u16);
        dst.add(1).write((word >> 16) as u16);
    }
}

unsafe fn write_slot(dst: *mut u16, words: [u32; 2]) {
    unsafe {
        write_word(dst, words[0]);
        write_word(dst.add(2), words[1]);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rv32rec_link(slot: *mut u16, from: u32, to: u32) {
    unsafe { write_slot(slot, link(from, to, false)) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rv32rec_link_rvc(slot: *mut u16, from: u32, to: u32) {
    unsafe { write_slot(slot, link(from, to, true)) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rv32rec_jrc_way(way: *mut u16, pc: u32) {
    unsafe { write_slot(way, load_address(pc, false)) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rv32rec_jrc_open(gate: *mut u16) {
    unsafe { write_word(gate, NOP) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rv32rec_unlink(slot: *mut u16) {
    unsafe { write_slot(slot, [NOP; 2]) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rv32rec_step_gate(gate: *mut u16, prepare: u32, open: i32) {
    let word = if open != 0 {
        NOP
    } else {
        jal(prepare.wrapping_add(SLOT_BYTES))
    };
    unsafe { write_word(gate, word) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rv32rec_branch_to(br: *mut u16, from: u32, to: u32, out: *mut u32) -> i32 {
    let offset = to.wrapping_sub(from);
    if !(-4096..4096).contains(&(offset as i32)) || offset & 1 != 0 {
        return 0;
    }
    let old = unsafe { u32::from(br.read()) | u32::from(br.add(1).read()) << 16 };
    let word = old & 0x01ff_f07f
        | (offset >> 12 & 1) << 31
        | (offset >> 5 & 63) << 25
        | (offset >> 1 & 15) << 8
        | (offset >> 11 & 1) << 7;
    unsafe {
        if out.is_null() {
            write_word(br, word);
        } else {
            out.write(word);
        }
    }
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jump_ranges_and_address_wrap() {
        let from = 0xffff_fffeu32;
        for offset in (-2048i32..2048).step_by(2) {
            let to = from.wrapping_add(offset as u32);
            let [word, pad] = link(from, to, true);
            assert_eq!(
                crate::rvc::rv32rec_rvc_expand(word as u16),
                jal(offset as u32)
            );
            assert_eq!(pad, NOP);
        }
        assert_eq!(link(0, 2048, true), [jal(2048), NOP]);
        assert_eq!(link(0, 1 << 20, true), load_address(1 << 20, true));
        assert_eq!(load_address(0xffff_f800, true), [0x737, 0x8007_0067]);
    }

    #[test]
    fn branch_preview_and_halfword_patch() {
        let mut storage = [0x1234, 0x8863, 0x0020, 0xabcd];
        let mut preview = 0;
        unsafe {
            let br = storage.as_mut_ptr().add(1);
            assert_eq!(rv32rec_branch_to(br, 0, 4096, &mut preview), 0);
            assert_eq!(rv32rec_branch_to(br, 0, 1, &mut preview), 0);
            assert_eq!(rv32rec_branch_to(br, 0, 0xffff_f000, &mut preview), 1);
            assert_eq!(storage[1], 0x8863);
            assert_eq!(
                rv32rec_branch_to(br, 0, 0xffff_f000, core::ptr::null_mut()),
                1
            );
        }
        assert_eq!(preview, 0x8020_8063);
        assert_eq!(storage, [0x1234, 0x8063, 0x8020, 0xabcd]);
    }
}
