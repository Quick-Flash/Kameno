// Copyright (C) 2026 Midworld Kim
// SPDX-License-Identifier: GPL-3.0-or-later

//! Code cache management: span allocator, dormant blocks and saved words,
//! link patching, T1 guard tracking, page invalidation, and block compilation.

use core::ffi::c_void;
use core::mem::size_of;
use core::ptr;

use crate::regs::psxRegs;
use crate::rv32_link::{
    rv32rec_branch_to, rv32rec_jrc_open, rv32rec_jrc_way, rv32rec_link, rv32rec_link_rvc,
    rv32rec_step_gate, rv32rec_unlink,
};

use super::runtime::step_set;
use super::{
    BINS, BLOCK_ALIGN, BLOCK_FIRST, BUILD_RESERVE, CURSOR_MIN, DGROUP_WORDS, DGROUPS, GRAN_SHIFT,
    HINTS, HOLE_SLACK, LINK_DETACHED, LINK_LOST, LINK_ROOM, LINKS, NO_LINK, NO_OUT, PAGE_WORDS,
    PAGES, PSXM_SHIFT, RAM_WORDS, REC, REC_DEPTH, REC_DIRTY, REC_EPOCH, REC_T1_COUNT, REC_T1_DROP,
    REC_T1_DROPPING, REC_T1_FAIL, REC_T1_FLUSH_FAILS, REC_T1_NO, REC_T1_OFF, REC_T1_REDO,
    REC_T1_REDOING, REC_T1_WINDOW, REGIONS_MAX, RV32REC_BLOCK_INSNS, RV32REC_BODY, RV32REC_CHECK,
    RV32REC_DATA_REGIONS, RV32REC_INSN_ROOM, RV32REC_JRC_SLOT, RV32REC_LINK_TRIM,
    RV32REC_MAX_EXITS, RV32REC_PAGE_CODE, RV32REC_PAGE_NOWRITE, RV32REC_PRESSURE_COMPILES,
    RV32REC_PRESSURE_RETIRES, RV32REC_REGION_KB, RV32REC_SLOT, RV32REC_T1_ALL, rv32rec_t1_base,
    RV32REC_T1_EMPTY, RV32REC_VICTIM_LIVE, Rv32RecExit, Rv32RecJrc, SAVED_PC,
    SIZE_WORD, SP_BLOCK, SP_CHILD, SP_DEAD, SP_DORMANT, SP_FREE, SP_STEP, SPILL_MAX, SPILL_WORDS,
    STEP_BIT, STEPS, Span, T1_FAIL_MAX, T1_FLUSH_FAILS, T1_SIG_N, T1_WINDOW, TCHAINS,
    block_pc, code_addr, code_regions, find_block, link_chain_mut, link_chains, link_lost,
    ram_word, region_links, rv32rec_exec_publish, rv32rec_ff_hi, rv32rec_ff_lo, rv32rec_ff_page,
    rv32rec_ff_page_pc, rv32rec_gte_forget, rv32rec_room_short, rv32rec_shared, rv32rec_t1_fails,
    rv32rec_t1_on, rv32rec_t1_pair_fails, rv32rec_t1_rewords, rv32rec_t1_slot, rv32rec_translate,
    rv32rec_translate_step_links, t1_count_slot, t1_sig_slot,
};

/// Publishes patched or new generated code; publishes nothing once a
/// publication has failed (`rec.failed`).
pub(super) unsafe fn publish(code: *mut c_void, size: usize) -> bool {
    let rec = unsafe { &*(&raw const REC) };
    rec.failed == 0 && unsafe { rv32rec_exec_publish(code.cast::<u8>(), size) } != 0
}

unsafe fn publish_slot_range(slot: *mut u8, prepare: u32) {
    let rec = unsafe { &mut *(&raw mut REC) };
    let start = unsafe { slot.sub(prepare as usize) };
    if !unsafe { publish(start.cast(), prepare as usize + RV32REC_SLOT) } {
        rec.failed = 1;
    }
}

unsafe fn link_branch(l: &super::Link, to: *mut u8, w: *mut u32) {
    let br = unsafe { l.slot.sub(l.branch as usize) };
    let br_addr = unsafe { code_addr(br) };
    if unsafe { rv32rec_branch_to(br.cast(), br_addr, code_addr(to), w) } == 0
        && unsafe { rv32rec_branch_to(br.cast(), br_addr, code_addr(l.slot), w) } == 0
    {
        panic!("rv32rec: body branch out of range of its own slot");
    }
}

unsafe fn link_branch_set(l: &mut super::Link, to: *mut u8) {
    let br = unsafe { l.slot.sub(l.branch as usize) };
    let mut w: u32 = 0;
    unsafe { link_branch(l, to, &raw mut w) };
    let lo = unsafe { ptr::read_unaligned(br.cast::<u16>()) } as u32;
    let hi = unsafe { ptr::read_unaligned(br.add(2).cast::<u16>()) } as u32;
    if w == (lo | (hi << 16)) {
        return;
    }
    unsafe { link_branch(l, to, ptr::null_mut()) };
    if !unsafe { publish(br.cast(), 4) } {
        unsafe { REC.failed = 1 };
    }
}

unsafe fn link_set(l: &mut super::Link, body: *mut u8) {
    let rec = unsafe { &*(&raw const REC) };
    let dest = if l.check != 0 {
        unsafe { body.sub(RV32REC_BODY - RV32REC_CHECK) }
    } else {
        body
    };
    let slot_addr = unsafe { code_addr(l.slot) };
    let dest_addr = unsafe { code_addr(dest) };
    if rec.env.rvc != 0 {
        unsafe { rv32rec_link_rvc(l.slot.cast(), slot_addr, dest_addr) };
    } else {
        unsafe { rv32rec_link(l.slot.cast(), slot_addr, dest_addr) };
    }
    if l.prepare != 0 {
        unsafe {
            rv32rec_step_gate(
                l.slot.sub(l.prepare as usize).cast(),
                l.prepare as u32,
                1,
            );
        }
    }
    unsafe { publish_slot_range(l.slot, l.prepare as u32) };
    if l.branch != 0 {
        unsafe { link_branch_set(l, dest) };
    }
    l.linked = 1;
}

unsafe fn link_leads(l: &super::Link, body: *mut u8) -> bool {
    let rec = unsafe { &*(&raw const REC) };
    let dest = if l.check != 0 {
        unsafe { body.sub(RV32REC_BODY - RV32REC_CHECK) }
    } else {
        body
    };
    let mut w = [0u32; 2];
    let slot_addr = unsafe { code_addr(l.slot) };
    let dest_addr = unsafe { code_addr(dest) };
    if rec.env.rvc != 0 {
        unsafe { rv32rec_link_rvc(w.as_mut_ptr().cast(), slot_addr, dest_addr) };
    } else {
        unsafe { rv32rec_link(w.as_mut_ptr().cast(), slot_addr, dest_addr) };
    }
    let cur0 = unsafe { ptr::read_unaligned(l.slot.cast::<u32>()) };
    let cur1 = unsafe { ptr::read_unaligned(l.slot.add(4).cast::<u32>()) };
    w[0] == cur0 && w[1] == cur1
}

unsafe fn link_clear(l: &mut super::Link) {
    if l.branch != 0 {
        unsafe { link_branch_set(l, l.slot) };
    }
    if l.prepare != 0 {
        unsafe {
            rv32rec_step_gate(
                l.slot.sub(l.prepare as usize).cast(),
                l.prepare as u32,
                0,
            );
        }
    }
    unsafe { rv32rec_unlink(l.slot.cast()) };
    unsafe { publish_slot_range(l.slot, l.prepare as u32) };
    l.linked = 0;
}

unsafe fn link_live(l: &super::Link) -> bool {
    let o = unsafe { &*REC.spans.add(l.owner as usize) };
    o.generation == l.generation && (o.kind == SP_BLOCK || o.kind == SP_STEP)
}

unsafe fn link_to(pc: u32, body: *mut u8) {
    let rec = unsafe { &*(&raw const REC) };
    let mut i = unsafe { *link_chain_mut(pc) };
    while i != NO_LINK && rec.failed == 0 {
        let l = unsafe { &mut *rec.links.add(i as usize) };
        let next = l.tnext;
        if l.linked == 0 && l.target == pc && unsafe { link_live(l) } {
            unsafe { link_set(l, body) };
        }
        i = next;
    }
}

unsafe fn walk_links(page: u32) {
    let rec = unsafe { &*(&raw const REC) };
    let mut i = rec.link_head[page as usize];
    while i != NO_LINK && rec.failed == 0 {
        let l = unsafe { &mut *rec.links.add(i as usize) };
        let next = l.next;
        if l.linked != 0 && unsafe { link_live(l) } {
            unsafe { link_clear(l) };
        }
        i = next;
    }
}

unsafe fn link_attach(i: u16) {
    let rec = unsafe { &mut *(&raw mut REC) };
    let l = unsafe { &mut *rec.links.add(i as usize) };
    let word = ram_word(l.target).unwrap_or(0);
    let page = (word / PAGE_WORDS) as usize;
    let head = rec.link_head[page];
    l.prev = NO_LINK;
    l.next = head;
    if head != NO_LINK {
        unsafe { (*rec.links.add(head as usize)).prev = i };
    }
    rec.link_head[page] = i;

    let chead_ptr = unsafe { link_chain_mut(l.target) };
    let chead = unsafe { *chead_ptr };
    l.tprev = NO_LINK;
    l.tnext = chead;
    if chead != NO_LINK {
        unsafe { (*rec.links.add(chead as usize)).tprev = i };
    }
    unsafe { *chead_ptr = i };
}

unsafe fn link_detach(i: u16) {
    let rec = unsafe { &mut *(&raw mut REC) };
    let l = unsafe { &mut *rec.links.add(i as usize) };
    if l.prev == LINK_DETACHED {
        return;
    }
    let word = ram_word(l.target).unwrap_or(0);
    if l.prev != NO_LINK {
        unsafe { (*rec.links.add(l.prev as usize)).next = l.next };
    } else {
        rec.link_head[(word / PAGE_WORDS) as usize] = l.next;
    }
    if l.next != NO_LINK {
        unsafe { (*rec.links.add(l.next as usize)).prev = l.prev };
    }
    if l.tprev != NO_LINK {
        unsafe { (*rec.links.add(l.tprev as usize)).tnext = l.tnext };
    } else {
        unsafe { *link_chain_mut(l.target) = l.tnext };
    }
    if l.tnext != NO_LINK {
        unsafe { (*rec.links.add(l.tnext as usize)).tprev = l.tprev };
    }
    l.prev = LINK_DETACHED;
}

unsafe fn link_del(i: u16) {
    let rec = unsafe { &mut *(&raw mut REC) };
    unsafe { link_detach(i) };
    let l = unsafe { &mut *rec.links.add(i as usize) };
    let region = unsafe { (*rec.spans.add(l.owner as usize)).region as usize };
    unsafe { *region_links().add(region) -= 1 };
    l.next = rec.link_free as u16;
    rec.link_free = i as u32;
    rec.link_n -= 1;
}

unsafe fn unlink_block(pc: u32) {
    let rec = unsafe { &*(&raw const REC) };
    let mut i = unsafe { *link_chain_mut(pc) };
    while i != NO_LINK && rec.failed == 0 {
        let l = unsafe { &mut *rec.links.add(i as usize) };
        let next = l.tnext;
        if l.linked != 0 && l.target == pc {
            unsafe { link_clear(l) };
        }
        i = next;
    }
}

unsafe fn add_link_prepare(
    slot: *mut u8,
    owner: u32,
    target: u32,
    check: u8,
    prepare: u16,
    branch: u16,
) {
    let rec = unsafe { &mut *(&raw mut REC) };
    if rec.failed != 0 || (target & 3) != 0 || ram_word(target).is_none() {
        return;
    }
    let o = unsafe { &mut *rec.spans.add(owner as usize) };
    let i: u16 = if rec.link_free != NO_LINK as u32 {
        let idx = rec.link_free as u16;
        rec.link_free = unsafe { (*rec.links.add(idx as usize)).next } as u32;
        idx
    } else if rec.link_used < LINKS as u32 {
        let idx = rec.link_used as u16;
        rec.link_used += 1;
        idx
    } else {
        rec.link_full_n += 1;
        rec.link_short = 1;
        let lost = unsafe { link_lost() };
        let n = rec.link_lost_n as usize;
        if n > 0
            && unsafe { (*lost.add(n - 1))[0] } == owner as u16
            && unsafe { (*lost.add(n - 1))[1] } == o.generation
        {
            // already recorded
        } else if n < LINK_LOST {
            unsafe {
                (*lost.add(n))[0] = owner as u16;
                (*lost.add(n))[1] = o.generation;
            }
            rec.link_lost_n += 1;
        } else {
            rec.link_lost_over = 1;
        }
        return;
    };

    rec.link_n += 1;
    unsafe { *region_links().add(o.region as usize) += 1 };
    let l = unsafe { &mut *rec.links.add(i as usize) };
    l.slot = slot;
    l.owner = owner as u16;
    l.generation = o.generation;
    l.target = target;
    l.check = check;
    l.linked = 0;
    l.prepare = prepare;
    l.branch = branch;
    unsafe { link_attach(i) };
    l.out_next = o.out;
    o.out = i;
    let body = unsafe { find_block(target) };
    if !body.is_null() {
        unsafe { link_set(l, body) };
    }
}

pub(super) unsafe fn add_link(slot: *mut u8, owner: u32, target: u32, check: u8) {
    unsafe { add_link_prepare(slot, owner, target, check, 0, 0) };
}

pub(super) unsafe fn region_start(r: u32) -> *mut u8 {
    let rec = unsafe { &*(&raw const REC) };
    unsafe { rec.code_start.add((r as usize) * (rec.region_step as usize)) }
}

pub(super) unsafe fn region_limit(r: u32) -> *mut u8 {
    let rec = unsafe { &*(&raw const REC) };
    if r + 1 < rec.regions {
        unsafe { region_start(r + 1) }
    } else {
        rec.code_end
    }
}

unsafe fn region_code(r: u32) -> *mut u8 {
    let rec = unsafe { &*(&raw const REC) };
    unsafe { region_start(r).add(rec.copy_size as usize) }
}

pub(super) unsafe fn region_copy(r: u32) -> u32 {
    let rec = unsafe { &*(&raw const REC) };
    if rec.copy_size != 0 {
        unsafe { code_addr(region_start(r)) }
    } else {
        0
    }
}

pub(crate) fn bin_class(size: u32) -> usize {
    let c = (31 - (size | 1).leading_zeros() as i32) - 5;
    if c < 0 {
        0
    } else if c >= BINS as i32 {
        BINS - 1
    } else {
        c as usize
    }
}

pub(super) unsafe fn bin_put(id: u32) {
    let rec = unsafe { &mut *(&raw mut REC) };
    let s = unsafe { &mut *rec.spans.add(id as usize) };
    let cls = bin_class(s.size);
    let head_ptr = unsafe { &mut (*rec.bins.add(s.region as usize))[cls] };
    s.bprev = 0;
    s.bnext = *head_ptr;
    if *head_ptr != 0 {
        unsafe { (*rec.spans.add(*head_ptr as usize)).bprev = id as u16 };
    }
    *head_ptr = id as u16;
}

pub(super) unsafe fn bin_del(id: u32) {
    let rec = unsafe { &mut *(&raw mut REC) };
    let s = unsafe { &*rec.spans.add(id as usize) };
    let bprev = s.bprev;
    let bnext = s.bnext;
    let region = s.region as usize;
    let cls = bin_class(s.size);
    if bprev != 0 {
        unsafe { (*rec.spans.add(bprev as usize)).bnext = bnext };
    } else {
        unsafe { (*rec.bins.add(region))[cls] = bnext };
    }
    if bnext != 0 {
        unsafe { (*rec.spans.add(bnext as usize)).bprev = bprev };
    }
}

unsafe fn span_new() -> u32 {
    let rec = unsafe { &mut *(&raw mut REC) };
    let id = rec.span_free as u32;
    if id != 0 {
        rec.span_free = unsafe { (*rec.spans.add(id as usize)).bnext };
        rec.span_free_n -= 1;
    }
    id
}

unsafe fn span_drop(id: u32) {
    let rec = unsafe { &mut *(&raw mut REC) };
    let s = unsafe { &mut *rec.spans.add(id as usize) };
    s.generation = s.generation.wrapping_add(1);
    s.kind = SP_FREE;
    s.size = 0;
    s.bnext = rec.span_free;
    rec.span_free = id as u16;
    rec.span_free_n += 1;
}

unsafe fn gran_set(start: u32, size: u32, id: u32) {
    let rec = unsafe { &*(&raw const REC) };
    let mut g = (start.wrapping_add((1u32 << GRAN_SHIFT) - 1)) >> GRAN_SHIFT;
    let end = start.wrapping_add(size);
    while (g << GRAN_SHIFT) < end {
        unsafe { *rec.gran.add(g as usize) = id as u16 };
        g += 1;
    }
}

pub(super) unsafe fn span_at(off: u32) -> u32 {
    let rec = unsafe { &*(&raw const REC) };
    let mut id = unsafe { *rec.gran.add((off >> GRAN_SHIFT) as usize) } as u32;
    if id == 0 || unsafe { (*rec.spans.add(id as usize)).start } > off {
        let base_off = unsafe { rec.code_start.offset_from(rec.code) } as u32;
        let r = off.wrapping_sub(base_off) / rec.region_step;
        let idx = if r < rec.regions { r } else { rec.regions - 1 };
        id = unsafe { *rec.region_first.add(idx as usize) } as u32;
    }
    while id != 0 {
        let s = unsafe { &*rec.spans.add(id as usize) };
        if off < s.start.wrapping_add(s.size) {
            break;
        }
        id = s.next as u32;
    }
    if id != 0 && off >= unsafe { (*rec.spans.add(id as usize)).start } {
        id
    } else {
        0
    }
}

pub(super) unsafe fn cursor_sync() {
    let rec = unsafe { &mut *(&raw mut REC) };
    if rec.cursor == 0 {
        rec.build_ptr = rec.code_ptr;
        return;
    }
    let s = unsafe { &*rec.spans.add(rec.cursor as usize) };
    rec.code_ptr = unsafe { rec.code.add(s.start as usize) };
    rec.build_ptr = unsafe { rec.code_ptr.add(s.size as usize) };
    rec.region = s.region as u32;
    rec.env.copy = unsafe { region_copy(s.region as u32) };
}

unsafe fn cursor_set(id: u32) {
    let rec = unsafe { &mut *(&raw mut REC) };
    let old = rec.cursor as u32;
    if old != id {
        if old != 0 {
            let os = unsafe { &*rec.spans.add(old as usize) };
            if os.kind == SP_FREE && os.size != 0 {
                unsafe { bin_put(old) };
            }
        }
        unsafe { bin_del(id) };
        rec.cursor = id as u16;
        let region = unsafe { (*rec.spans.add(id as usize)).region as u32 };
        if region != rec.region {
            rec.age = rec.age.wrapping_add(1);
            unsafe { *rec.region_age.add(region as usize) = rec.age };
        }
    }
    unsafe { cursor_sync() };
}

pub(super) unsafe fn carve(f: u32, n: u32, back: bool) -> u32 {
    let rec = unsafe { &mut *(&raw mut REC) };
    let s_size = unsafe { (*rec.spans.add(f as usize)).size };
    if n == s_size {
        return f;
    }
    let id = unsafe { span_new() };
    debug_assert!(id != 0);
    let s = unsafe { &mut *rec.spans.add(f as usize) };
    let s_region = s.region;
    let s_start = s.start;
    let s_prev = s.prev;
    let s_next = s.next;

    let c_start;
    if !back {
        c_start = s_start;
        s.start = s_start + n;
        s.prev = id as u16;
        if s_prev != 0 {
            unsafe { (*rec.spans.add(s_prev as usize)).next = id as u16 };
        } else {
            unsafe { *rec.region_first.add(s_region as usize) = id as u16 };
        }
    } else {
        c_start = s_start + s_size - n;
        s.next = id as u16;
        if s_next != 0 {
            unsafe { (*rec.spans.add(s_next as usize)).prev = id as u16 };
        }
    }
    s.size = s_size - n;

    let c = unsafe { &mut *rec.spans.add(id as usize) };
    c.region = s_region;
    c.start = c_start;
    c.size = n;
    c.pc = 0;
    c.child = 0;
    c.out = NO_OUT;
    c.kind = SP_FREE;
    if !back {
        c.prev = s_prev;
        c.next = f as u16;
    } else {
        c.prev = f as u16;
        c.next = s_next;
    }
    unsafe { gran_set(c_start, n, id) };
    id
}

unsafe fn absorb(a: u32, b: u32) -> u32 {
    let rec = unsafe { &mut *(&raw mut REC) };
    let xa = unsafe { *rec.spans.add(a as usize) };
    let yb = unsafe { *rec.spans.add(b as usize) };

    if xa.size >= yb.size {
        let x = unsafe { &mut *rec.spans.add(a as usize) };
        x.size += yb.size;
        x.next = yb.next;
        if yb.next != 0 {
            unsafe { (*rec.spans.add(yb.next as usize)).prev = a as u16 };
        }
        unsafe {
            gran_set(yb.start, yb.size, a);
            span_drop(b);
        }
        a
    } else {
        let y = unsafe { &mut *rec.spans.add(b as usize) };
        y.start = xa.start;
        y.size += xa.size;
        y.prev = xa.prev;
        if xa.prev != 0 {
            unsafe { (*rec.spans.add(xa.prev as usize)).next = b as u16 };
        } else {
            unsafe { *rec.region_first.add(xa.region as usize) = b as u16 };
        }
        unsafe {
            gran_set(xa.start, xa.size, b);
            span_drop(a);
        }
        b
    }
}

unsafe fn span_free(mut id: u32) {
    let rec = unsafe { &mut *(&raw mut REC) };
    let s = unsafe { &mut *rec.spans.add(id as usize) };
    let p = s.prev as u32;
    if s.kind != SP_FREE {
        rec.used -= s.size;
    }
    if s.kind == SP_CHILD && s.pc == SAVED_PC {
        rec.saved_bytes -= s.size;
    }
    s.kind = SP_FREE;
    s.pc = 0;
    s.child = 0;
    s.out = NO_OUT;

    if p != 0 && unsafe { (*rec.spans.add(p as usize)).kind } == SP_FREE {
        let is_cursor = p == rec.cursor as u32;
        if !is_cursor {
            unsafe { bin_del(p) };
        }
        id = unsafe { absorb(p, id) };
        if is_cursor {
            rec.cursor = id as u16;
        }
    }
    let n = unsafe { (*rec.spans.add(id as usize)).next } as u32;
    if n != 0 && unsafe { (*rec.spans.add(n as usize)).kind } == SP_FREE {
        let is_cursor = n == rec.cursor as u32 || id == rec.cursor as u32;
        if n != rec.cursor as u32 {
            unsafe { bin_del(n) };
        }
        id = unsafe { absorb(id, n) };
        if is_cursor {
            rec.cursor = id as u16;
        }
    }
    if id != rec.cursor as u32 {
        unsafe { bin_put(id) };
    } else {
        unsafe { cursor_sync() };
    }
}

pub(super) unsafe fn bin_fit(r: i32, need: u32) -> u32 {
    let rec = unsafe { &*(&raw const REC) };
    let lo = if r < 0 { 0 } else { r as u32 };
    let hi = if r < 0 {
        unsafe { code_regions() }
    } else {
        (r as u32) + 1
    };
    let mut best = 0u32;
    let mut c = bin_class(need);
    while c < BINS && best == 0 {
        for q in lo..hi {
            let mut id = unsafe { (*rec.bins.add(q as usize))[c] } as u32;
            let mut k = 0;
            while id != 0 && k < 16 {
                let s = unsafe { &*rec.spans.add(id as usize) };
                if s.size >= need
                    && (best == 0 || s.size < unsafe { (*rec.spans.add(best as usize)).size })
                {
                    best = id;
                }
                id = s.bnext as u32;
                k += 1;
            }
        }
        c += 1;
    }
    best
}

unsafe fn cursor_find() -> u32 {
    let rec = unsafe { &*(&raw const REC) };
    let cregs = unsafe { code_regions() };
    let min_c = bin_class(CURSOR_MIN);
    let mut best = 0u32;
    for k in 0..cregs {
        if best != 0 {
            break;
        }
        let q = (rec.region + k) % cregs;
        for c in (min_c..BINS).rev() {
            let mut id = unsafe { (*rec.bins.add(q as usize))[c] } as u32;
            while id != 0 {
                let s = unsafe { &*rec.spans.add(id as usize) };
                if s.size >= CURSOR_MIN
                    && (best == 0 || s.size > unsafe { (*rec.spans.add(best as usize)).size })
                {
                    best = id;
                }
                id = s.bnext as u32;
            }
        }
    }
    best
}

/// Whether a block can be translated ahead without dropping others.
pub(super) unsafe fn room_ahead() -> bool {
    // SAFETY: the cursor is a span.
    unsafe {
        let rec = &*(&raw const REC);
        (*rec.spans.add(rec.cursor as usize)).size >= CURSOR_MIN || cursor_find() != 0
    }
}

unsafe fn take(id: u32, used: u32) -> u32 {
    let rec = unsafe { &mut *(&raw mut REC) };
    if id != rec.cursor as u32 {
        unsafe { bin_del(id) };
        let owner = unsafe { carve(id, used, false) };
        if owner != id {
            unsafe { bin_put(id) };
        }
        rec.hole_fits += 1;
        return owner;
    }
    let owner = unsafe { carve(id, used, false) };
    if owner == id {
        rec.cursor = 0;
    }
    unsafe { cursor_sync() };
    owner
}

unsafe fn span_own(id: u32, kind: u8, pc: u32) {
    let rec = unsafe { &mut *(&raw mut REC) };
    let s = unsafe { &mut *rec.spans.add(id as usize) };
    s.kind = kind;
    s.pc = pc;
    s.child = 0;
    s.out = NO_OUT;
    rec.used += s.size;
}

unsafe fn span_body(s: &Span) -> *mut u8 {
    let rec = unsafe { &*(&raw const REC) };
    let mut p = unsafe { rec.code.add(s.start as usize) };
    if s.kind == SP_STEP {
        return unsafe { p.add(SIZE_WORD + RV32REC_BODY) };
    }
    let first_word = unsafe { *p.cast::<u32>() };
    if (first_word & STEP_BIT) != 0 {
        p = unsafe { p.add((first_word & !STEP_BIT) as usize) };
    }
    unsafe { p.add(SIZE_WORD + BLOCK_FIRST + RV32REC_BODY) }
}

/// Guest words a block was built from, stored in a child span (`pc == SAVED_PC`)
/// in the saved-word region.
#[repr(C)]
struct Saved {
    covered: u16,
    count: u16,
    ff_n: u16,
    t1: u8,
    img: u8,
    ff_lo: u32,
    t1_sig: u32,
    words: [u32; 0],
}

fn spill_n(word: u32, covered: u32, count: u32) -> (u32, u32) {
    let end = (word / PAGE_WORDS + 1) * PAGE_WORDS;
    let lo = if word + covered > end {
        word + covered
    } else {
        end
    };
    let n = if word + count > lo {
        word + count - lo
    } else {
        0
    };
    (lo, n)
}

fn saved_n(word: u32, covered: u32, count: u32, ff_n: u32) -> u32 {
    let (_, n) = spill_n(word, covered, count);
    covered + n + ff_n
}

unsafe fn saved_put(dst: *mut u32, word: u32, covered: u32, count: u32, ff_lo: u32, ff_n: u32) {
    let ram = unsafe { (*(&raw const psxRegs)).ptrs.psx_m.cast::<u32>() };
    let (lo, n) = spill_n(word, covered, count);
    unsafe {
        ptr::copy_nonoverlapping(ram.add(word as usize), dst, covered as usize);
        ptr::copy_nonoverlapping(ram.add(lo as usize), dst.add(covered as usize), n as usize);
        ptr::copy_nonoverlapping(
            ram.add(ff_lo as usize),
            dst.add((covered + n) as usize),
            ff_n as usize,
        );
    }
}

unsafe fn saved_same(v: *const Saved, word: u32) -> bool {
    let ram = unsafe { (*(&raw const psxRegs)).ptrs.psx_m.cast::<u32>() };
    let vr = unsafe { &*v };
    let covered = vr.covered as u32;
    let count = vr.count as u32;
    let ff_n = vr.ff_n as u32;
    let (lo, n) = spill_n(word, covered, count);
    let words = unsafe { (*v).words.as_ptr() };
    unsafe {
        let s0 = core::slice::from_raw_parts(words, covered as usize);
        let r0 = core::slice::from_raw_parts(ram.add(word as usize), covered as usize);
        if s0 != r0 {
            return false;
        }
        let s1 = core::slice::from_raw_parts(words.add(covered as usize), n as usize);
        let r1 = core::slice::from_raw_parts(ram.add(lo as usize), n as usize);
        if s1 != r1 {
            return false;
        }
        let s2 = core::slice::from_raw_parts(words.add((covered + n) as usize), ff_n as usize);
        let r2 = core::slice::from_raw_parts(ram.add(vr.ff_lo as usize), ff_n as usize);
        s2 == r2
    }
}

unsafe fn saved_keep(id: u32, word: u32, covered: u32, count: u32, ff_lo: u32, ff_n: u32) {
    let rec = unsafe { &mut *(&raw mut REC) };
    let size = (size_of::<Saved>() as u32) + 4 * saved_n(word, covered, count, ff_n);
    if rec.data_region == 0 || rec.span_free_n < 2 {
        return;
    }
    let f = unsafe { bin_fit(rec.data_region as i32, size) };
    if f == 0 {
        rec.saved_full += 1;
        return;
    }
    unsafe { bin_del(f) };
    let c = unsafe { carve(f, size, false) };
    if c != f {
        unsafe { bin_put(f) };
    }
    let o_pc = unsafe { (*rec.spans.add(id as usize)).pc };
    let o_child = unsafe { (*rec.spans.add(id as usize)).child };
    let cs = unsafe { &mut *rec.spans.add(c as usize) };
    cs.kind = SP_CHILD;
    cs.pc = SAVED_PC;
    cs.child = o_child;
    let c_start = cs.start;
    unsafe { (*rec.spans.add(id as usize)).child = c as u16 };
    rec.used += size;
    rec.saved_total += size;
    rec.saved_bytes += size;

    let v = unsafe { rec.code.add(c_start as usize).cast::<Saved>() };
    unsafe {
        (*v).covered = covered as u16;
        (*v).count = count as u16;
        (*v).t1 = rec.env.t1;
        (*v).img = rec.env.img;
        (*v).t1_sig = t1_sig(o_pc);
        (*v).ff_lo = ff_lo;
        (*v).ff_n = ff_n as u16;
        saved_put((*v).words.as_mut_ptr(), word, covered, count, ff_lo, ff_n);
    }
}

unsafe fn span_saved(s: &Span) -> *const Saved {
    let rec = unsafe { &*(&raw const REC) };
    let mut c = s.child as u32;
    while c != 0 {
        let cs = unsafe { &*rec.spans.add(c as usize) };
        if cs.pc == SAVED_PC {
            return unsafe { rec.code.add(cs.start as usize).cast::<Saved>() };
        }
        c = cs.child as u32;
    }
    ptr::null()
}

unsafe fn dormant_size(s: &Span) -> u32 {
    let rec = unsafe { &*(&raw const REC) };
    let mut n = s.size;
    let mut c = s.child as u32;
    while c != 0 {
        let cs = unsafe { &*rec.spans.add(c as usize) };
        if cs.pc != SAVED_PC {
            n += cs.size;
        }
        c = cs.child as u32;
    }
    n
}

unsafe fn dormant_del(id: u32) {
    let rec = unsafe { &mut *(&raw mut REC) };
    let s = unsafe { *rec.spans.add(id as usize) };
    let word = ram_word(s.pc).unwrap_or(0);
    if s.bprev != 0 {
        unsafe { (*rec.spans.add(s.bprev as usize)).bnext = s.bnext };
    } else {
        unsafe { *rec.dormant.add((word as usize) / DGROUP_WORDS) = s.bnext };
    }
    if s.bnext != 0 {
        unsafe { (*rec.spans.add(s.bnext as usize)).bprev = s.bprev };
    }
    rec.dormant_bytes -= unsafe { dormant_size(&s) };
}

unsafe fn dormant(id: u32) {
    let rec = unsafe { &mut *(&raw mut REC) };
    if id == 0 {
        return;
    }
    let s = unsafe { &mut *rec.spans.add(id as usize) };
    if s.kind != SP_BLOCK {
        return;
    }
    let Some(word) = ram_word(s.pc) else {
        return;
    };
    if unsafe { span_saved(s) }.is_null()
        || (rec.compiles.wrapping_sub(rec.pressure_until) as i32) < 0
    {
        unsafe { retire(id, true) };
        return;
    }
    let body = unsafe { span_body(s) };
    if unsafe { *rec.blocks.add(word as usize) == code_addr(body) } {
        unsafe { *rec.blocks.add(word as usize) = 0 };
    }
    s.kind = SP_DORMANT;
    unsafe { REC_EPOCH = REC_EPOCH.wrapping_add(1) };
    let mut i = s.out;
    while i != NO_OUT {
        let next = unsafe { (*rec.links.add(i as usize)).out_next };
        unsafe { link_detach(i) };
        i = next;
    }
    let head_ptr = unsafe { rec.dormant.add((word as usize) / DGROUP_WORDS) };
    let head = unsafe { *head_ptr };
    let s = unsafe { &mut *rec.spans.add(id as usize) };
    s.bprev = 0;
    s.bnext = head;
    if head != 0 {
        unsafe { (*rec.spans.add(head as usize)).bprev = id as u16 };
    }
    unsafe { *head_ptr = id as u16 };
    rec.dormant_bytes += unsafe { dormant_size(s) };
}

pub(super) unsafe fn retire(id: u32, unlinked: bool) {
    let rec = unsafe { &mut *(&raw mut REC) };
    if id == 0 {
        return;
    }
    let s = unsafe { *rec.spans.add(id as usize) };
    if s.kind != SP_BLOCK && s.kind != SP_STEP && s.kind != SP_DORMANT {
        return;
    }
    let body = unsafe { span_body(&s) };
    if s.kind == SP_DORMANT {
        unsafe { dormant_del(id) };
    } else if s.kind == SP_BLOCK {
        if let Some(word) = ram_word(s.pc)
            && unsafe { *rec.blocks.add(word as usize) == code_addr(body) }
        {
            unsafe { *rec.blocks.add(word as usize) = 0 };
            if !unlinked {
                unsafe { unlink_block(s.pc) };
            }
        }
    } else {
        let set = unsafe { step_set(s.pc) };
        for k in 0..2 {
            if set[k].valid != 0 && set[k].body == body {
                set[k].valid = 0;
            }
        }
    }
    let s_mut = unsafe { &mut *rec.spans.add(id as usize) };
    s_mut.kind = SP_DEAD;
    unsafe { REC_EPOCH = REC_EPOCH.wrapping_add(1) };
    s_mut.bnext = 0;
    if rec.dead_tail != 0 {
        unsafe { (*rec.spans.add(rec.dead_tail as usize)).bnext = id as u16 };
    } else {
        rec.dead_head = id as u16;
    }
    rec.dead_tail = id as u16;
    rec.retires += 1;
}

pub(super) unsafe fn drain() {
    let rec = unsafe { &mut *(&raw mut REC) };
    if rec.failed != 0 || unsafe { REC_DEPTH } != 0 {
        return;
    }
    while rec.dead_head != 0 {
        let id = rec.dead_head as u32;
        let s = unsafe { *rec.spans.add(id as usize) };
        rec.dead_head = s.bnext;
        if rec.dead_head == 0 {
            rec.dead_tail = 0;
        }
        let mut i = s.out;
        while i != NO_OUT {
            let next = unsafe { (*rec.links.add(i as usize)).out_next };
            unsafe { link_del(i) };
            i = next;
        }
        let mut c = s.child as u32;
        while c != 0 {
            let n = unsafe { (*rec.spans.add(c as usize)).child } as u32;
            unsafe { span_free(c) };
            c = n;
        }
        unsafe { span_free(id) };
    }
}

unsafe fn region_retire(r: u32) {
    let rec = unsafe { &*(&raw const REC) };
    let mut id = unsafe { *rec.region_first.add(r as usize) } as u32;
    while id != 0 {
        let next = unsafe { (*rec.spans.add(id as usize)).next } as u32;
        unsafe { retire(id, false) };
        id = next;
    }
    unsafe { drain() };
}

unsafe fn hint_get(pc: u32) -> u32 {
    let rec = unsafe { &*(&raw const REC) };
    let h = unsafe { &*rec.hints.add(((pc >> 2) as usize) & (HINTS - 1)) };
    if h.pc == pc { h.size } else { 0 }
}

unsafe fn hint_put(pc: u32, size: u32) {
    let rec = unsafe { &*(&raw const REC) };
    let h = unsafe { &mut *rec.hints.add(((pc >> 2) as usize) & (HINTS - 1)) };
    h.pc = pc;
    h.size = size;
}

unsafe fn region_live(r: u32) -> u32 {
    let rec = unsafe { &*(&raw const REC) };
    let mut live = 0u32;
    let mut q = unsafe { *rec.region_first.add(r as usize) } as u32;
    while q != 0 {
        let s = unsafe { &*rec.spans.add(q as usize) };
        if s.kind == SP_BLOCK
            || s.kind == SP_STEP
            || (s.kind == SP_CHILD && s.pc != SAVED_PC)
        {
            live += s.size;
        }
        q = s.next as u32;
    }
    live
}

unsafe fn victim_region() -> u32 {
    let rec = unsafe { &*(&raw const REC) };
    let n = unsafe { code_regions() };
    let mut id = (rec.region + 1) % n;
    let mut best = u32::MAX;
    for r in 0..n {
        if r == rec.region {
            continue;
        }
        if RV32REC_VICTIM_LIVE == 2 {
            let mut older = 0u32;
            let age_r = unsafe { *rec.region_age.add(r as usize) };
            for q in 0..n {
                if q != rec.region && q != r && unsafe { *rec.region_age.add(q as usize) } < age_r {
                    older += 1;
                }
            }
            if older >= n / 2 {
                continue;
            }
        }
        let live = if RV32REC_VICTIM_LIVE != 0 {
            unsafe { region_live(r) }
        } else {
            0
        };
        if live < best
            || (live == best
                && unsafe { *rec.region_age.add(r as usize) < *rec.region_age.add(id as usize) })
        {
            best = live;
            id = r;
        }
    }
    id
}

unsafe fn room_take(need: usize, fit: u32) -> u32 {
    let rec = unsafe { &mut *(&raw mut REC) };
    let ahead = unsafe { crate::rv32_gen::sp_given };
    let mut reserve = if ahead {
        CURSOR_MIN as usize - need
    } else if rec.env.lazy != 0 {
        BUILD_RESERVE
    } else {
        0
    };
    for _ in 0..=rec.regions {
        if rec.failed != 0 {
            break;
        }
        if rec.span_free_n >= 4 {
            if (unsafe { (*rec.spans.add(rec.cursor as usize)).size } as usize) >= need + reserve {
                return rec.cursor as u32;
            }
            if fit != 0 && !ahead {
                let id = unsafe { bin_fit(-1, fit) };
                if id != 0 {
                    return id;
                }
            }
            let id = unsafe { cursor_find() };
            if id != 0 {
                unsafe { cursor_set(id) };
                rec.cursor_moves += 1;
                continue;
            }
        } else {
            rec.span_short += 1;
        }
        if unsafe { code_regions() } < 2 {
            break;
        }
        let victim = unsafe { victim_region() };
        unsafe { region_retire(victim) };
        if rec.failed != 0 {
            break;
        }
        reserve = 0;
        if RV32REC_PRESSURE_RETIRES < 2
            || rec.compiles.wrapping_sub(rec.retire_at) < RV32REC_PRESSURE_COMPILES
        {
            rec.pressure_until = rec.compiles.wrapping_add(RV32REC_PRESSURE_COMPILES);
        }
        rec.retire_at = rec.compiles;
        rec.recycles += 1;
        let first = unsafe { *rec.region_first.add(victim as usize) } as u32;
        if unsafe { (*rec.spans.add(first as usize)).kind } == SP_FREE {
            unsafe { cursor_set(first) };
        }
    }
    0
}

pub(super) unsafe fn regions_reset() {
    let rec = unsafe { &mut *(&raw mut REC) };
    let total = unsafe { rec.code_end.offset_from(rec.code_start) } as usize;
    if rec.region_size == 0 {
        rec.region_size = (RV32REC_REGION_KB * 1024) as u32;
    }
    let mut regions = (total + rec.region_size as usize - 1) / (rec.region_size as usize);
    if regions > REGIONS_MAX {
        regions = REGIONS_MAX;
    }
    rec.regions = regions as u32;
    rec.region_step = ((total / regions) & !3usize) as u32;
    rec.copy_size = 0;

    for r in 0..rec.regions {
        let p = unsafe { region_start(r) };
        let mut e = rec.env;
        let room = unsafe { region_limit(r).offset_from(p) } as usize;
        let mut n = if rec.env.shared_size != 0 {
            unsafe { rv32rec_shared(p.cast(), code_addr(p), room, &raw mut e) }
        } else {
            0
        };
        if n != 0 && unsafe { rv32rec_exec_publish(p, n) } == 0 {
            rec.failed = 1;
        }
        n = (n + 3) & !3usize;
        debug_assert!(r == 0 || n == rec.copy_size as usize);
        rec.copy_size = n as u32;
    }

    let gran_len = ((unsafe { rec.code_end.offset_from(rec.code) } as usize) >> GRAN_SHIFT) + 1;
    unsafe {
        ptr::write_bytes(rec.gran, 0, gran_len);
        ptr::write_bytes(rec.bins, 0, REGIONS_MAX);
    }
    rec.span_free = 0;
    rec.span_free_n = 0;
    for id in (1..rec.span_count).rev() {
        unsafe {
            ptr::write_bytes(rec.spans.add(id as usize), 0, 1);
            span_drop(id);
        }
    }
    for r in 0..rec.regions {
        let id = unsafe { span_new() };
        let start = unsafe { region_code(r).offset_from(rec.code) } as u32;
        let size = unsafe { region_limit(r).offset_from(region_code(r)) } as u32;
        let s = unsafe { &mut *rec.spans.add(id as usize) };
        s.start = start;
        s.size = size;
        s.region = r as u8;
        s.prev = 0;
        s.next = 0;
        s.child = 0;
        s.out = NO_OUT;
        unsafe {
            *rec.region_first.add(r as usize) = id as u16;
            gran_set(start, size, id);
        }
        if r != 0 {
            unsafe { bin_put(id) };
        }
    }
    rec.data_region = if rec.regions >= RV32REC_DATA_REGIONS && rec.regions > 1 {
        rec.regions - 1
    } else {
        0
    };
    unsafe {
        ptr::write_bytes(rec.region_age, 0, REGIONS_MAX);
        ptr::write_bytes(rec.dormant, 0, DGROUPS);
        ptr::write_bytes(rec.inv_seen, 0, PAGES);
    }
    rec.dormant_bytes = 0;
    rec.age = 1;
    unsafe { *rec.region_age = 1 };
    rec.cursor = unsafe { *rec.region_first };
    rec.dead_head = 0;
    rec.dead_tail = 0;
    rec.used = 0;
    rec.saved_bytes = 0;
    rec.pressure_until = rec.compiles;
    rec.retire_at = rec.compiles.wrapping_sub(RV32REC_PRESSURE_COMPILES);
    unsafe { cursor_sync() };
}

pub(super) unsafe fn t1_reset() {
    let rec = unsafe { &*(&raw const REC) };
    let no = unsafe { &mut *(&raw mut REC_T1_NO) };
    for e in no.iter_mut() {
        e.block = RV32REC_T1_EMPTY;
    }
    if !rec.t1_sigs.is_null() {
        unsafe { ptr::write_bytes(rec.t1_sigs, 0, T1_SIG_N) };
    }
    let cnt = unsafe { &mut *(&raw mut REC_T1_COUNT) };
    for e in cnt.iter_mut() {
        e.block = RV32REC_T1_EMPTY;
    }
    unsafe {
        REC_T1_FLUSH_FAILS = 0;
        REC_T1_WINDOW = 0;
        REC_T1_OFF = 0;
        REC_T1_DROPPING = 0;
        REC_T1_REDOING = 0;
    }
}

pub(crate) fn t1_mix(block: u32, at: u32) -> u32 {
    (block ^ at.wrapping_mul(0x9e37_79b1))
        .wrapping_mul(0x85eb_ca6b)
        .wrapping_add(1)
}

unsafe fn t1_no_put(block: u32, at: u32) -> bool {
    let rec = unsafe { &*(&raw const REC) };
    let slot = rv32rec_t1_slot(block, at);
    let e = unsafe { &mut REC_T1_NO[slot] };
    let lost = e.block != RV32REC_T1_EMPTY && (e.block != block || e.at != at);
    if !rec.t1_sigs.is_null() {
        if e.block != RV32REC_T1_EMPTY {
            unsafe {
                *rec.t1_sigs.add(t1_sig_slot(e.block)) ^= t1_mix(e.block, e.at);
            }
        }
        unsafe {
            *rec.t1_sigs.add(t1_sig_slot(block)) ^= t1_mix(block, at);
        }
    }
    e.block = block;
    e.at = at;
    lost
}

pub(super) unsafe fn t1_fail(p: u32, mut q: u32) {
    let rec = unsafe { &*(&raw const REC) };
    let c = t1_count_slot(p);
    let mut counted = false;

    unsafe { REC_EPOCH = REC_EPOCH.wrapping_add(1) };
    let entry = unsafe { &mut REC_T1_COUNT[c] };
    if entry.block != p {
        counted = entry.block != RV32REC_T1_EMPTY;
        entry.block = p;
        entry.n = 0;
    }
    entry.n += 1;
    if entry.n >= 2 {
        counted = true;
    }
    if entry.n >= T1_FAIL_MAX {
        q = RV32REC_T1_ALL;
    }
    counted |= unsafe { t1_no_put(p, q) };

    let fail1 = unsafe { REC_T1_FAIL[1] };
    if let Some(word) = ram_word(fail1) {
        let regs = unsafe { &*(&raw const psxRegs) };
        let code = unsafe { *regs.ptrs.psx_m.cast::<u32>().add(word as usize) };
        let r = (code >> 21) & 31;
        let a = regs.gpr[r as usize].wrapping_add((code as i16) as i32 as u32);
        counted |= unsafe { t1_no_put(fail1.wrapping_add(4), rv32rec_t1_base(r)) };
        if let Some(w) = ram_word(a) {
            let pg = (w / PAGE_WORDS) as usize;
            if rec.page_code[pg] == 0 && pg + 1 < PAGES && rec.page_code[pg + 1] != 0 {
                unsafe { rv32rec_t1_pair_fails += 1 };
            }
        }
    }
    unsafe {
        REC_T1_DROP = p;
        REC_T1_DROPPING = 1;
        rv32rec_t1_fails += 1;
        if counted {
            REC_T1_FLUSH_FAILS += 1;
            if REC_T1_FLUSH_FAILS == T1_FLUSH_FAILS + 1 {
                REC_T1_OFF = 1;
            }
        }
    }
}

pub(super) unsafe fn t1_drop() {
    let rec = unsafe { &*(&raw const REC) };
    let pc = unsafe { REC_T1_DROP };
    unsafe {
        REC_EPOCH = REC_EPOCH.wrapping_add(1);
        REC_T1_DROPPING = 0;
    }
    let Some(word) = ram_word(pc) else {
        return;
    };
    if unsafe { find_block(pc) }.is_null() {
        return;
    }
    let blk = unsafe { *rec.blocks.add(word as usize) };
    unsafe {
        retire(span_at(blk.wrapping_sub(rec.code_addr)), false);
        REC_T1_REDO = pc;
        REC_T1_REDOING = 1;
    }
}

unsafe fn page_set(p: usize, bits: u8) {
    let rec = unsafe { &mut *(&raw mut REC) };
    if rec.page_code[p] != bits {
        unsafe { REC_EPOCH = REC_EPOCH.wrapping_add(1) };
    }
    rec.page_code[p] = bits;
    rec.page_pair[p] = bits | if p + 1 < PAGES { rec.page_code[p + 1] } else { 0 };
    if p != 0 {
        rec.page_pair[p - 1] = rec.page_code[p - 1] | bits;
    }
}

pub(super) unsafe fn flush_all() {
    let rec = unsafe { &mut *(&raw mut REC) };
    unsafe {
        REC_EPOCH = REC_EPOCH.wrapping_add(1);
        rv32rec_gte_forget();
    }
    if rec.enabled == 0 {
        return;
    }
    unsafe {
        regions_reset();
        ptr::write_bytes(rec.blocks, 0, RAM_WORDS);
        ptr::write_bytes(rec.code_bits.cast::<u8>(), 0, RAM_WORDS / 8);
    }
    for p in 0..PAGES {
        unsafe { page_set(p, rec.page_code[p] & !RV32REC_PAGE_CODE) };
    }
    rec.spill.fill(0);
    rec.link_head.fill(NO_LINK);
    unsafe {
        ptr::write_bytes(link_chains().cast::<u8>(), 0xff, TCHAINS * size_of::<u16>());
        ptr::write_bytes(region_links(), 0, REGIONS_MAX);
    }
    rec.link_free = NO_LINK as u32;
    rec.link_used = 0;
    rec.link_n = 0;
    rec.link_short = 0;
    rec.link_lost_over = 0;
    rec.link_lost_n = 0;
    unsafe { t1_reset() };
    rec.block_count = 0;
    rec.guest_words = 0;
    rec.covered_words = 0;
    rec.steps = [super::Step::zero(); STEPS];
    unsafe {
        REC_DIRTY = 1;
        let regs = &mut *(&raw mut psxRegs);
        regs.next_interupt = regs.cycle;
    }
}

pub(super) unsafe fn link_recover() {
    let rec = unsafe { &mut *(&raw mut REC) };
    if unsafe { REC_DEPTH } != 0
        || rec.failed != 0
        || (rec.link_short == 0 && (LINKS as u32 - rec.link_n) >= RV32REC_MAX_EXITS as u32)
    {
        return;
    }
    rec.link_recovers += 1;
    unsafe { drain() };
    while rec.failed == 0
        && (LINKS as u32 - rec.link_n) < LINK_ROOM as u32
        && unsafe { dormant_trim() }
    {}
    while rec.failed == 0 && (LINKS as u32 - rec.link_n) < LINK_ROOM as u32 {
        let n = unsafe { code_regions() };
        let mut r = u32::MAX;
        let rlinks = unsafe { region_links() };
        for q in 0..n {
            let cnt = unsafe { *rlinks.add(q as usize) };
            if q != rec.region && cnt != 0 && (r == u32::MAX || cnt > unsafe { *rlinks.add(r as usize) })
            {
                r = q;
            }
        }
        if r == u32::MAX || rec.link_lost_over != 0 {
            unsafe { flush_all() };
            return;
        }
        let before = rec.link_n;
        unsafe { region_retire(r) };
        rec.link_retires += 1;
        if rec.failed == 0 && rec.link_n >= before {
            unsafe { flush_all() };
            return;
        }
    }
    if rec.failed != 0 {
        return;
    }
    if rec.link_lost_over != 0 {
        unsafe { flush_all() };
        return;
    }
    let lost = unsafe { link_lost() };
    let mut k = 0usize;
    while k < rec.link_lost_n as usize && rec.failed == 0 {
        let id = unsafe { (*lost.add(k))[0] } as u32;
        let generation = unsafe { (*lost.add(k))[1] };
        if unsafe { (*rec.spans.add(id as usize)).generation } == generation {
            unsafe { retire(id, false) };
        }
        k += 1;
    }
    if rec.failed != 0 {
        return;
    }
    unsafe { drain() };
    rec.link_short = 0;
    rec.link_lost_n = 0;
}

pub(super) unsafe fn page_write() {
    const SEGS: [u32; 3] = [0, 0x8000_0000, 0xa000_0000];
    let regs = unsafe { &*(&raw const psxRegs) };
    let lut = regs.ptrs.mem_wlut;
    let ram = regs.ptrs.psx_m as usize;
    let step = 1u32 << PSXM_SHIFT;
    let n = step / (PAGE_WORDS * 4);
    let rec = unsafe { &*(&raw const REC) };

    let mut off = 0u32;
    while off < 0x20_0000 {
        let page = (off / (PAGE_WORDS * 4)) as usize;
        let mut bit = 0u8;
        let mut m = 0u32;
        while m < 0x80_0000 {
            for &seg in &SEGS {
                let a = seg.wrapping_add(m).wrapping_add(off);
                let expected = ram.wrapping_add(off as usize).wrapping_sub(a as usize);
                if lut.is_null() || unsafe { *lut.add((a >> PSXM_SHIFT) as usize) } != expected {
                    bit = RV32REC_PAGE_NOWRITE;
                }
            }
            m += 0x20_0000;
        }
        for p in page..(page + n as usize) {
            unsafe { page_set(p, (rec.page_code[p] & RV32REC_PAGE_CODE) | bit) };
        }
        off += step;
    }
}

pub(super) unsafe fn invalidate_page(page: u32) {
    let rec = unsafe { &mut *(&raw mut REC) };
    let p = page as usize;
    let b = unsafe { rec.blocks.add(p * PAGE_WORDS as usize) };
    unsafe { *rec.inv_seen.add(p) = 1 };
    for k in 0..(PAGE_WORDS as usize) {
        let blk = unsafe { *b.add(k) };
        if blk != 0 {
            unsafe {
                dormant(span_at(blk.wrapping_sub(rec.code_addr)));
                *b.add(k) = 0;
            }
        }
    }
    unsafe {
        walk_links(page);
        ptr::write_bytes(
            rec.code_bits.add(p * (PAGE_WORDS as usize) / 32).cast::<u8>(),
            0,
            (PAGE_WORDS as usize) / 8,
        );
    }
    rec.spill[p] = 0;
    if p != 0 && rec.spill[p - 1] != 0 {
        unsafe {
            *rec.code_bits.add(p * (PAGE_WORDS as usize) / 32) |=
                (1u32 << rec.spill[p - 1]).wrapping_sub(1);
        }
    } else {
        unsafe { page_set(p, rec.page_code[p] & !RV32REC_PAGE_CODE) };
    }
    for s in 0..STEPS {
        if rec.steps[s].valid != 0
            && let Some(w) = ram_word(rec.steps[s].pc)
            && w / PAGE_WORDS == page
        {
            let body = rec.steps[s].body;
            if !body.is_null() {
                let off = unsafe { body.offset_from(rec.code) } as u32;
                unsafe { retire(span_at(off), true) };
            }
            rec.steps[s].valid = 0;
        }
    }
    unsafe { REC_DIRTY = 1 };
}

pub(super) unsafe fn jrc_train(desc: u32, target: u32) {
    let rec = unsafe { &mut *(&raw mut REC) };
    debug_assert!(unsafe { REC_DEPTH } == 0);
    if rec.failed != 0 {
        return;
    }
    let p = unsafe { rec.code.add(desc.wrapping_sub(rec.code_addr) as usize) };
    let mut d: Rv32RecJrc = unsafe { ptr::read_unaligned(p.cast()) };
    let Some(word) = ram_word(d.pc) else {
        return;
    };
    let blk = unsafe { *rec.blocks.add(word as usize) };
    if blk == 0 {
        return;
    }
    let body = unsafe { rec.code.add(blk.wrapping_sub(rec.code_addr) as usize) };
    let start = unsafe { body.sub(RV32REC_BODY + BLOCK_FIRST + SIZE_WORD) };
    let start_size = unsafe { *start.cast::<u32>() } as usize;
    if unsafe { block_pc(body) } != d.pc
        || p < body
        || p >= unsafe { start.add(start_size) }
    {
        return;
    }
    let Some(tw) = ram_word(target) else {
        return;
    };
    if d.filled == ((1u8 << d.ways) - 1)
        || (target & 3) != 0
        || tw <= 0xc0 / 4
        || target == rec.env.bios_check
        || ((target >> 29) != 0 && (target >> 29) != 4 && (target >> 29) != 5)
        || (target & 0x1fff_ffff) >= 0x80_0000
        || unsafe { find_block(target) }.is_null()
    {
        return;
    }
    let mut k = 0usize;
    while ((d.filled >> k) & 1) != 0 {
        k += 1;
    }
    let way = unsafe { p.sub(d.way[k] as usize) };
    unsafe { rv32rec_jrc_way(way.cast(), target) };
    if !unsafe { publish(way.cast(), 8) } {
        rec.failed = 1;
        return;
    }
    let full = rec.link_full_n;
    let owner = unsafe { span_at(blk.wrapping_sub(rec.code_addr)) };
    unsafe { add_link(way.add(RV32REC_JRC_SLOT), owner, target, 1) };
    if rec.failed != 0 || rec.link_full_n != full {
        return;
    }
    d.filled |= 1u8 << k;
    unsafe { ptr::write_unaligned(p.cast(), d) };
    if d.filled == ((1u8 << d.ways) - 1) {
        let gate = unsafe { p.sub(d.gate as usize) };
        unsafe { rv32rec_jrc_open(gate.cast()) };
        if !unsafe { publish(gate.cast(), 4) } {
            rec.failed = 1;
        }
    }
}

unsafe fn save_words() -> bool {
    let rec = unsafe { &*(&raw const REC) };
    rec.data_region != 0 && (rec.compiles.wrapping_sub(rec.pressure_until) as i32) >= 0
}

unsafe fn dormant_trim() -> bool {
    let rec = unsafe { &mut *(&raw mut REC) };
    if rec.dormant_bytes == 0 {
        return false;
    }
    for _ in 0..PAGES {
        let page = (rec.dormant_page as usize) % PAGES;
        rec.dormant_page = rec.dormant_page.wrapping_add(1);
        let groups_per_page = (PAGE_WORDS as usize) / DGROUP_WORDS;
        let g = unsafe { rec.dormant.add(page * groups_per_page) };
        let mut n = 0u32;
        for j in 0..groups_per_page {
            loop {
                let id = unsafe { *g.add(j) } as u32;
                if id == 0 {
                    break;
                }
                unsafe { retire(id, true) };
                rec.trim_retires += 1;
                n += 1;
            }
        }
        if n == 0 {
            continue;
        }
        unsafe { drain() };
        return true;
    }
    false
}

unsafe fn t1_sig(pc: u32) -> u32 {
    let rec = unsafe { &*(&raw const REC) };
    unsafe { *rec.t1_sigs.add(t1_sig_slot(pc)) }
}

unsafe fn mark_words(lo: u32, n: u32) {
    let rec = unsafe { &*(&raw const REC) };
    for w in lo..(lo + n) {
        unsafe { *rec.code_bits.add((w / 32) as usize) |= 1u32 << (w % 32) };
    }
}

unsafe fn spill_set(page: usize, n: u8) {
    let rec = unsafe { &mut *(&raw mut REC) };
    if rec.spill[page] < n {
        rec.spill[page] = n;
    }
}

unsafe fn mark_covered(word: u32, covered: u32) {
    let rec = unsafe { &*(&raw const REC) };
    let page = (word / PAGE_WORDS) as usize;
    for w in word..(word + covered) {
        unsafe { *rec.code_bits.add((w / 32) as usize) |= 1u32 << (w % 32) };
    }
    unsafe { page_set(page, rec.page_code[page] | RV32REC_PAGE_CODE) };
    let next_start = (page as u32 + 1) * PAGE_WORDS;
    if word + covered > next_start {
        unsafe {
            spill_set(page, (word + covered - next_start) as u8);
            page_set(page + 1, rec.page_code[page + 1] | RV32REC_PAGE_CODE);
        }
    }
}

unsafe fn mark_spill_reads(word: u32, count: u32) {
    let rec = unsafe { &*(&raw const REC) };
    let page = (word / PAGE_WORDS) as usize;
    let end = (page as u32 + 1) * PAGE_WORDS;
    if word + count <= end {
        return;
    }
    for w in end..(word + count) {
        unsafe { *rec.code_bits.add((w / 32) as usize) |= 1u32 << (w % 32) };
    }
    unsafe {
        spill_set(page, (word + count - end) as u8);
        page_set(page + 1, rec.page_code[page + 1] | RV32REC_PAGE_CODE);
    }
}

pub(crate) fn needs_next(code: u32) -> bool {
    let op = code >> 26;
    let rs = (code >> 21) & 31;
    if op == 0 {
        return (code & 0x3e) == 0x08;
    }
    if op == 0x12 && (rs == 0 || rs == 2) {
        return true;
    }
    (0x01..=0x07).contains(&op) || (0x20..=0x26).contains(&op) || op == 0x32
}

unsafe fn block_words(word: u32) -> u32 {
    let count = PAGE_WORDS - (word & (PAGE_WORDS - 1));
    let end = word + count;
    if (word / PAGE_WORDS) as usize + 1 >= PAGES {
        return count;
    }
    let ram = unsafe { (*(&raw const psxRegs)).ptrs.psx_m.cast::<u32>() };
    let mut n = SPILL_WORDS;
    while n < SPILL_MAX && needs_next(unsafe { *ram.add((end + n - 1) as usize) }) {
        n += 1;
    }
    count + n
}

unsafe fn revive(pc: u32, word: u32) -> *mut u8 {
    let rec = unsafe { &mut *(&raw mut REC) };
    let mut id = unsafe { *rec.dormant.add((word as usize) / DGROUP_WORDS) } as u32;
    while id != 0 {
        if unsafe { (*rec.spans.add(id as usize)).pc } == pc {
            break;
        }
        id = unsafe { (*rec.spans.add(id as usize)).bnext } as u32;
    }
    if id == 0 {
        return ptr::null_mut();
    }
    let s = unsafe { *rec.spans.add(id as usize) };
    let v = unsafe { span_saved(&s) };
    let vr = unsafe { &*v };
    let want_t1 = u8::from(unsafe { rv32rec_t1_on } != 0 && unsafe { REC_T1_OFF } == 0);
    let want_img = u8::from(rec.env.img_find != 0);
    if vr.t1 != want_t1
        || vr.img != want_img
        || vr.t1_sig != unsafe { t1_sig(pc) }
        || !unsafe { saved_same(v, word) }
    {
        unsafe { retire(id, true) };
        rec.revive_misses += 1;
        return ptr::null_mut();
    }

    unsafe { dormant_del(id) };
    unsafe { (*rec.spans.add(id as usize)).kind = SP_BLOCK };
    let mut i = s.out;
    while i != NO_OUT {
        let next = unsafe { (*rec.links.add(i as usize)).out_next };
        unsafe { link_attach(i) };
        i = next;
    }
    let body = unsafe { span_body(&s) };
    let old_blk = unsafe { *rec.blocks.add(word as usize) };
    if old_blk != 0 {
        unsafe { retire(span_at(old_blk.wrapping_sub(rec.code_addr)), false) };
    }
    unsafe {
        *rec.blocks.add(word as usize) = code_addr(body);
        mark_covered(word, vr.covered as u32);
        mark_spill_reads(word, vr.count as u32);
        mark_words(vr.ff_lo, vr.ff_n as u32);
    }
    let mut i = s.out;
    while i != NO_OUT && rec.failed == 0 {
        let l = unsafe { &mut *rec.links.add(i as usize) };
        let next = l.out_next;
        let to = unsafe { find_block(l.target) };
        if to.is_null() {
            if l.linked != 0 {
                unsafe { link_clear(l) };
            }
        } else if l.linked == 0 || !unsafe { link_leads(l, to) } {
            unsafe { link_set(l, to) };
            rec.revive_links += 1;
        }
        i = next;
    }
    unsafe { link_to(pc, body) };
    rec.revivals += 1;
    body
}

#[unsafe(link_section = ".bss.psram")]
static mut COMPILE_EXITS: [Rv32RecExit; RV32REC_MAX_EXITS] = [Rv32RecExit::zero(); RV32REC_MAX_EXITS];

pub(super) unsafe fn compile(pc: u32, word: u32) -> *mut u8 {
    #[cfg(all(feature = "profile", target_os = "none"))]
    let t0 = unsafe { super::kameno_cycles() };
    let r = unsafe { compile_inner(pc, word) };
    #[cfg(all(feature = "profile", target_os = "none"))]
    crate::threads::prof_add(10, t0);
    r
}

unsafe fn compile_inner(pc: u32, word: u32) -> *mut u8 {
    let rec = unsafe { &mut *(&raw mut REC) };
    debug_assert!(unsafe { REC_DEPTH } == 0);
    unsafe {
        REC_EPOCH = REC_EPOCH.wrapping_add(1);
        drain();
    }
    if rec.failed != 0 {
        return ptr::null_mut();
    }
    let mut count = unsafe { block_words(word) };
    if count > RV32REC_BLOCK_INSNS {
        count = RV32REC_BLOCK_INSNS;
    }
    let revived = unsafe { revive(pc, word) };
    if !revived.is_null() || rec.failed != 0 {
        return revived;
    }
    while ((rec.link_n + RV32REC_MAX_EXITS as u32) > (LINKS * RV32REC_LINK_TRIM / 100) as u32
        || rec.span_free_n < 64)
        && rec.failed == 0
        && unsafe { dormant_trim() }
    {}

    let hint = unsafe { hint_get(pc) };
    let mut fit = true;
    let mut id;
    let mut allocation;
    let mut pad;
    let mut out;
    let mut n;
    let mut words = 0u32;
    let mut covered = 0u32;
    let mut nexits = 0u32;
    let mut first = 0i32;

    loop {
        id = unsafe {
            room_take(
                SIZE_WORD + BLOCK_FIRST + 4 * RV32REC_INSN_ROOM + BLOCK_ALIGN - 4,
                if fit && hint != 0 {
                    hint + HOLE_SLACK as u32
                } else {
                    0
                },
            )
        };
        if rec.failed != 0 {
            return ptr::null_mut();
        }
        if id == 0 {
            unsafe { flush_all() };
            rec.full_flushes += 1;
            id = rec.cursor as u32;
        }
        let sp = unsafe { &*rec.spans.add(id as usize) };
        allocation = unsafe { rec.code.add(sp.start as usize) };
        let alloc_addr = unsafe { code_addr(allocation) } as usize;
        pad = alloc_addr
            .wrapping_add(SIZE_WORD + BLOCK_FIRST + RV32REC_CHECK)
            .wrapping_neg()
            & (BLOCK_ALIGN - 1);
        out = unsafe { allocation.add(pad + SIZE_WORD + BLOCK_FIRST) };
        rec.env.t1 = u8::from(unsafe { rv32rec_t1_on } != 0 && unsafe { REC_T1_OFF } == 0);
        rec.env.img = u8::from(rec.env.img_find != 0);

        let ram = unsafe { (*(&raw const psxRegs)).ptrs.psx_m.cast::<u32>() };
        unsafe {
            rv32rec_ff_page = ram.add((word & !(PAGE_WORDS - 1)) as usize);
            rv32rec_ff_page_pc = pc & !0xfffu32;
        }
        let room = unsafe { allocation.add(sp.size as usize).offset_from(out) } as usize;
        rec.env.copy = unsafe { region_copy(sp.region as u32) };
        n = unsafe {
            rv32rec_translate(
                out.cast(),
                room,
                &raw const rec.env,
                pc,
                ram.add(word as usize),
                count,
                &raw mut words,
                &raw mut covered,
                (&raw mut COMPILE_EXITS).cast(),
                &raw mut nexits,
                &raw mut first,
            )
        };
        rec.env.copy = unsafe { region_copy(rec.region) };
        unsafe { rv32rec_ff_page = ptr::null() };
        if id == rec.cursor as u32 || (n != 0 && unsafe { rv32rec_room_short } == 0) {
            break;
        }
        rec.hole_shorts += 1;
        fit = false;
    }

    if n == 0 {
        return ptr::null_mut();
    }
    if pad != 0 {
        unsafe { *allocation.cast::<u32>() = (pad as u32) | STEP_BIT };
    }
    let aligned_n = (n + 3) & !3usize;
    let total_after_pad = unsafe { out.add(aligned_n).offset_from(allocation.add(pad)) } as u32;
    unsafe {
        *allocation.add(pad).cast::<u32>() = total_after_pad;
        ptr::write_unaligned(allocation.add(pad + SIZE_WORD).cast::<i32>(), first);
    }
    if !unsafe { publish(allocation.cast(), pad + SIZE_WORD + BLOCK_FIRST + n) } {
        return ptr::null_mut();
    }
    let used = unsafe { out.add(aligned_n).offset_from(allocation) } as u32;
    unsafe { hint_put(pc, used - pad as u32) };
    let ff_hi = unsafe { rv32rec_ff_hi };
    let ff_lo_pc = unsafe { rv32rec_ff_lo };
    let ff_lo = if ff_hi != 0 {
        word.wrapping_add(((ff_lo_pc.wrapping_sub(pc) as i32) / 4) as u32)
    } else {
        0
    };
    let ff_n = if ff_hi != 0 {
        ff_hi.wrapping_sub(ff_lo_pc) / 4
    } else {
        0
    };

    let owner = unsafe { take(id, used) };
    unsafe { span_own(owner, SP_BLOCK, pc) };
    let body = unsafe { out.add(RV32REC_BODY) };
    if unsafe { save_words() } {
        unsafe { saved_keep(owner, word, covered, count, ff_lo, ff_n) };
    }
    unsafe {
        mark_covered(word, covered);
        mark_spill_reads(word, count);
        mark_words(ff_lo, ff_n);
    }
    let old_blk = unsafe { *rec.blocks.add(word as usize) };
    if old_blk != 0 {
        unsafe { retire(span_at(old_blk.wrapping_sub(rec.code_addr)), false) };
    }
    unsafe { *rec.blocks.add(word as usize) = code_addr(body) };
    let mut e = 0usize;
    while e < nexits as usize && rec.failed == 0 {
        let ex = unsafe { COMPILE_EXITS[e] };
        unsafe {
            add_link_prepare(
                out.add(ex.slot as usize),
                owner,
                ex.target,
                ex.check,
                0,
                ex.branch,
            );
        }
        e += 1;
    }
    unsafe { link_to(pc, body) };
    unsafe { super::ahead::remember(pc, word, words) };
    rec.block_count += 1;
    rec.guest_words += words;
    rec.covered_words += covered;
    rec.compiles += 1;
    unsafe {
        REC_T1_WINDOW += 1;
        if REC_T1_WINDOW >= T1_WINDOW {
            REC_T1_WINDOW = 0;
            if REC_T1_OFF == 0 {
                REC_T1_FLUSH_FAILS = 0;
            }
        }
        if REC_T1_REDOING != 0 && pc == REC_T1_REDO {
            rv32rec_t1_rewords += words;
            REC_T1_REDOING = 0;
        }
    }
    body
}

pub(super) unsafe fn compile_step(pc: u32, word: u32, keep: &mut bool) -> *mut u8 {
    let rec = unsafe { &mut *(&raw mut REC) };
    let mut exits = [Rv32RecExit::zero(); 3];
    let mut count = unsafe { block_words(word) };
    if count > 2 {
        count = 2;
    }
    let need = SIZE_WORD + 4 * RV32REC_INSN_ROOM;
    let mut fit = true;
    let mut id = 0u32;
    let mut start = ptr::null_mut();
    let mut out = ptr::null_mut();
    let mut n = 0usize;
    let mut words = 0u32;
    let mut covered = 0u32;
    let mut nexits = 0u32;

    debug_assert!(unsafe { REC_DEPTH } == 0);
    unsafe { drain() };

    let ram = unsafe { (*(&raw const psxRegs)).ptrs.psx_m.cast::<u32>() };
    while rec.failed == 0 {
        id = unsafe { room_take(need, if fit { need as u32 } else { 0 }) };
        if rec.failed != 0 {
            break;
        }
        if id == 0 {
            unsafe { flush_all() };
            rec.full_flushes += 1;
            id = rec.cursor as u32;
        }
        let sp = unsafe { &*rec.spans.add(id as usize) };
        start = unsafe { rec.code.add(sp.start as usize) };
        out = unsafe { start.add(SIZE_WORD) };
        let room = unsafe { start.add(sp.size as usize).offset_from(out) } as usize;
        rec.env.copy = unsafe { region_copy(sp.region as u32) };
        n = unsafe {
            rv32rec_translate_step_links(
                out.cast(),
                room,
                &raw const rec.env,
                pc,
                ram.add(word as usize),
                count,
                &raw mut words,
                &raw mut covered,
                exits.as_mut_ptr(),
                &raw mut nexits,
            )
        };
        rec.env.copy = unsafe { region_copy(rec.region) };
        if id == rec.cursor as u32 || unsafe { rv32rec_room_short } == 0 {
            break;
        }
        rec.hole_shorts += 1;
        fit = false;
    }

    if rec.failed != 0 {
        *keep = false;
        return ptr::null_mut();
    }
    *keep = true;
    let aligned_n = (n + 3) & !3usize;
    if n != 0 {
        let total = unsafe { out.add(aligned_n).offset_from(start) } as u32;
        unsafe { *start.cast::<u32>() = total | STEP_BIT };
        if !unsafe { publish(start.cast(), SIZE_WORD + n) } {
            *keep = false;
            return ptr::null_mut();
        }
    }
    if n == 0 {
        covered = count;
    }
    unsafe {
        mark_covered(word, covered);
        mark_spill_reads(word, count);
    }
    if n == 0 {
        return ptr::null_mut();
    }
    let used = unsafe { out.add(aligned_n).offset_from(start) } as u32;
    let owner = unsafe { take(id, used) };
    unsafe { span_own(owner, SP_STEP, pc) };
    rec.compiles += 1;
    let mut e = 0usize;
    while e < nexits as usize && rec.failed == 0 {
        let ex = exits[e];
        unsafe {
            add_link_prepare(
                out.add(ex.slot as usize),
                owner,
                ex.target,
                ex.check,
                ex.prepare,
                0,
            );
        }
        e += 1;
    }
    unsafe { out.add(RV32REC_BODY) }
}
