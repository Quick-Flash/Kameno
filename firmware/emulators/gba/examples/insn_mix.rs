/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Instruction-mix profiler for translator planning (`--features insn-trace`).
//!
//! `insn_mix ROM [FIRST LAST]` runs the P4 benchmark input script (START
//! through the title, A through the introduction, then walking left and
//! right) and traces frames FIRST..LAST (default 1800..3300, the same window
//! as the device PC sampler). It reports the Thumb/ARM split, the code
//! region, basic-block lengths (blocks end at every control-flow
//! instruction), the op-class mix, flag liveness and the code footprint.

use std::{cell::RefCell, collections::HashMap, env, fs};
use kameno_gba::{Boot, GameBoyAdvance, RunResult, arm7tdmi::trace, rom_words};

type Error = Box<dyn std::error::Error>;

const N: u8 = 8;
const Z: u8 = 4;
const C: u8 = 2;
const V: u8 = 1;
const NZCV: u8 = 15;

#[derive(Clone, Copy)]
struct Effect {
    class: &'static str,
    reads: u8,
    writes: u8,
    /// Control flow may leave the straight line after this instruction.
    ends_block: bool,
}

const fn effect(class: &'static str, reads: u8, writes: u8, ends_block: bool) -> Effect {
    Effect { class, reads, writes, ends_block }
}

fn cond_reads(cond: u32) -> u8 {
    match cond {
        0 | 1 => Z,
        2 | 3 => C,
        4 | 5 => N,
        6 | 7 => V,
        8 | 9 => C | Z,
        10 | 11 => N | V,
        12 | 13 => N | Z | V,
        _ => 0,
    }
}

fn thumb_effect(op: u16) -> Effect {
    let op32 = u32::from(op);
    match op {
        _ if op & 0xf800 == 0x1800 => effect("alu: add/sub reg/imm3", 0, NZCV, false),
        _ if op & 0xe000 == 0x0000 => {
            let amount = (op >> 6) & 31;
            let lsl0 = op >> 11 == 0 && amount == 0;
            effect("alu: shift imm", 0, if lsl0 { N | Z } else { N | Z | C }, false)
        }
        _ if op & 0xe000 == 0x2000 => {
            let mov = (op >> 11) & 3 == 0;
            effect("alu: mov/cmp/add/sub imm8", 0, if mov { N | Z } else { NZCV }, false)
        }
        _ if op & 0xfc00 == 0x4000 => match (op >> 6) & 15 {
            0 | 1 | 8 | 12 | 14 | 15 => effect("alu: logic reg", 0, N | Z, false),
            2 | 3 | 4 | 7 => effect("alu: shift reg", C, N | Z | C, false),
            5 | 6 => effect("alu: adc/sbc", C, NZCV, false),
            13 => effect("mul", 0, N | Z | C, false),
            _ => effect("alu: neg/cmp/cmn reg", 0, NZCV, false),
        },
        _ if op & 0xfc00 == 0x4400 => {
            let kind = (op >> 8) & 3;
            let rd = ((op >> 4) & 8) | (op & 7);
            match kind {
                3 => effect("branch: bx", 0, 0, true),
                1 => effect("alu: hi cmp", 0, NZCV, false),
                _ if rd == 15 => effect("branch: add/mov pc", 0, 0, true),
                _ => effect("alu: hi add/mov", 0, 0, false),
            }
        }
        _ if op & 0xf800 == 0x4800 => effect("load: ldr pc-relative", 0, 0, false),
        _ if op & 0xf200 == 0x5000 => {
            effect(if op & 0x0800 != 0 { "load: reg offset" } else { "store: reg offset" }, 0, 0, false)
        }
        _ if op & 0xf200 == 0x5200 => {
            effect(if op & 0x0c00 == 0 { "store: reg offset" } else { "load: reg offset" }, 0, 0, false)
        }
        _ if op & 0xe000 == 0x6000 || op & 0xf000 == 0x8000 => {
            effect(if op & 0x0800 != 0 { "load: imm offset" } else { "store: imm offset" }, 0, 0, false)
        }
        _ if op & 0xf000 == 0x9000 => {
            effect(if op & 0x0800 != 0 { "load: sp-relative" } else { "store: sp-relative" }, 0, 0, false)
        }
        _ if op & 0xf000 == 0xa000 || op & 0xff00 == 0xb000 => effect("alu: add sp/pc", 0, 0, false),
        _ if op & 0xf600 == 0xb400 => {
            let pop = op & 0x0800 != 0;
            if pop && op & 0x0100 != 0 {
                effect("branch: pop {pc}", 0, 0, true)
            } else {
                effect(if pop { "load: pop" } else { "store: push" }, 0, 0, false)
            }
        }
        _ if op & 0xf000 == 0xc000 => {
            effect(if op & 0x0800 != 0 { "load: ldmia" } else { "store: stmia" }, 0, 0, false)
        }
        _ if op & 0xff00 == 0xdf00 => effect("branch: swi", NZCV, 0, true),
        _ if op & 0xf000 == 0xd000 => effect("branch: b<cond>", cond_reads((op32 >> 8) & 15), 0, true),
        _ if op & 0xf800 == 0xe000 => effect("branch: b", 0, 0, true),
        _ if op & 0xf800 == 0xf000 => effect("branch: bl prefix", 0, 0, false),
        _ if op & 0xf800 == 0xf800 => effect("branch: bl", 0, 0, true),
        _ => effect("undefined", NZCV, 0, true),
    }
}

fn arm_effect(op: u32) -> Effect {
    let cond = cond_reads(op >> 28);
    let rd = (op >> 12) & 15;
    let mut e = match op {
        _ if op & 0x0fff_fff0 == 0x012f_ff10 => effect("branch: bx", 0, 0, true),
        _ if op & 0x0fc0_00f0 == 0x0000_0090 || op & 0x0f80_00f0 == 0x0080_0090 => {
            effect("mul", 0, if op & (1 << 20) != 0 { N | Z | C } else { 0 }, false)
        }
        _ if op & 0x0fb0_0ff0 == 0x0100_0090 => effect("load: swp", 0, 0, false),
        _ if op & 0x0e00_0090 == 0x0000_0090 && op & 0x60 != 0 => {
            let load = op & (1 << 20) != 0;
            effect(if load { "load: halfword/signed" } else { "store: halfword" }, 0, 0, load && rd == 15)
        }
        _ if op & 0x0fbf_0fff == 0x010f_0000 => effect("psr: mrs", NZCV, 0, false),
        _ if op & 0x0db0_f000 == 0x0120_f000 => {
            let control = op & (1 << 16) != 0;
            effect("psr: msr", 0, if op & (1 << 19) != 0 { NZCV } else { 0 }, control)
        }
        _ if op & 0x0c00_0000 == 0 => {
            let opcode = (op >> 21) & 15;
            let s = op & (1 << 20) != 0;
            let logical = matches!(opcode, 0 | 1 | 8 | 9 | 12 | 13 | 14 | 15);
            let carry_in = matches!(opcode, 5 | 6 | 7);
            let test = matches!(opcode, 8..=11);
            let writes = match (s, logical) {
                (false, _) => 0,
                // Imm shifted by zero or a plain register leaves C alone.
                (true, true) if op & (1 << 25) == 0 && op & 0xff0 == 0 => N | Z,
                (true, true) => N | Z | C,
                (true, false) => NZCV,
            };
            let rrx = op & (1 << 25) == 0 && op & 0xff0 == 0x060;
            let class = if test { "alu: compare/test" } else { "alu: data processing" };
            let pc = rd == 15 && !test;
            effect(
                if pc { "branch: data processing pc" } else { class },
                if carry_in || rrx { C } else { 0 } | if pc && s { NZCV } else { 0 },
                if pc { 0 } else { writes },
                pc,
            )
        }
        _ if op & 0x0c00_0000 == 0x0400_0000 => {
            let load = op & (1 << 20) != 0;
            effect(if load { "load: ldr/ldrb" } else { "store: str/strb" }, 0, 0, load && rd == 15)
        }
        _ if op & 0x0e00_0000 == 0x0800_0000 => {
            let load = op & (1 << 20) != 0;
            let pc = load && op & 0x8000 != 0;
            effect(if load { "load: ldm" } else { "store: stm" }, if pc { NZCV } else { 0 }, 0, pc)
        }
        _ if op & 0x0e00_0000 == 0x0a00_0000 => {
            effect(if op & (1 << 24) != 0 { "branch: bl" } else { "branch: b" }, 0, 0, true)
        }
        _ if op & 0x0f00_0000 == 0x0f00_0000 => effect("branch: swi", NZCV, 0, true),
        _ => effect("undefined", NZCV, 0, true),
    };
    e.reads |= cond;
    if op >> 28 != 14 {
        // A conditional write may not happen, so it cannot kill earlier values.
        e.writes = 0;
    }
    e
}

#[derive(Default)]
struct BlockStat {
    entries: u64,
    insns: u64,
    thumb: bool,
}

#[derive(Default)]
struct Stats {
    total: u64,
    by_state_region: HashMap<(bool, &'static str), u64>,
    classes: HashMap<(bool, &'static str), u64>,
    arm_cond_failed: u64,
    arm_conditional: u64,
    /// Instructions per block, ended at control-flow instructions.
    block_len_hist: HashMap<u32, u64>,
    blocks: u64,
    breaks_by_discontinuity: u64,
    /// Static block statistics keyed by entry PC.
    hot: HashMap<(u32, bool), BlockStat>,
    // Flag liveness.
    flag_writers: u64,
    writer_all_dead_dynamic: u64,
    writer_all_dead_in_block: u64,
    flags_written: u64,
    flags_dead_dynamic: u64,
    flags_dead_in_block: u64,
    // State while tracing.
    last_pc: u32,
    last_thumb: bool,
    last_size: u32,
    current_len: u32,
    current_entry: Option<(u32, bool)>,
    /// Pending flag writes: (writer id, written mask, still unread mask, block id).
    pending: [Option<(u64, u8)>; 4],
    pending_block: [u64; 4],
    writer_dead_dyn: HashMap<u64, (u8, u8)>,
    block_id: u64,
    writer_id: u64,
    pending_end_block: bool,
}

fn region(pc: u32) -> &'static str {
    match pc >> 24 {
        0 => "BIOS",
        2 => "EWRAM",
        3 => "IWRAM",
        8..=13 => "ROM",
        _ => "other",
    }
}

impl Stats {
    fn end_block(&mut self, discontinuity: bool) {
        if self.current_len != 0 {
            *self.block_len_hist.entry(self.current_len).or_default() += 1;
            self.blocks += 1;
            if discontinuity {
                self.breaks_by_discontinuity += 1;
            }
        }
        self.current_len = 0;
        self.current_entry = None;
        self.block_id += 1;
    }

    fn record(&mut self, pc: u32, insn: u32, thumb: bool, cpsr: u32) {
        let size = if thumb { 2 } else { 4 };
        let sequential = self.total != 0 && thumb == self.last_thumb && pc == self.last_pc.wrapping_add(self.last_size);
        if self.pending_end_block || !sequential {
            self.end_block(!self.pending_end_block);
        }
        self.pending_end_block = false;
        self.last_pc = pc;
        self.last_thumb = thumb;
        self.last_size = size;
        self.total += 1;
        *self.by_state_region.entry((thumb, region(pc))).or_default() += 1;

        let mut e = if thumb { thumb_effect(insn as u16) } else { arm_effect(insn) };
        if !thumb && insn >> 28 != 14 {
            self.arm_conditional += 1;
            let flags = cpsr >> 28;
            let (n, z, c, v) = (flags & 8 != 0, flags & 4 != 0, flags & 2 != 0, flags & 1 != 0);
            let pass = match insn >> 28 {
                0 => z,
                1 => !z,
                2 => c,
                3 => !c,
                4 => n,
                5 => !n,
                6 => v,
                7 => !v,
                8 => c && !z,
                9 => !c || z,
                10 => n == v,
                11 => n != v,
                12 => !z && n == v,
                13 => z || n != v,
                _ => true,
            };
            if !pass {
                self.arm_cond_failed += 1;
                // A skipped branch does not leave the block's straight line.
                e.ends_block = false;
            }
        }
        *self.classes.entry((thumb, e.class)).or_default() += 1;

        let entry = *self.current_entry.get_or_insert((pc, thumb));
        let stat = self.hot.entry(entry).or_default();
        stat.thumb = thumb;
        if self.current_len == 0 {
            stat.entries += 1;
        }
        stat.insns += 1;
        self.current_len += 1;

        // Liveness: reads consume pending writes; writes kill unread ones.
        for bit in 0..4 {
            let mask = 1u8 << bit;
            if e.reads & mask != 0
                && let Some((id, _)) = self.pending[bit].take()
                && let Some(entry) = self.writer_dead_dyn.get_mut(&id)
            {
                entry.0 &= !mask;
                entry.1 &= !mask;
            }
        }
        if e.writes != 0 {
            self.writer_id += 1;
            let id = self.writer_id;
            self.flag_writers += 1;
            self.flags_written += u64::from(e.writes.count_ones());
            // (dead dynamically, dead within the block)
            self.writer_dead_dyn.insert(id, (e.writes, e.writes));
            for bit in 0..4 {
                let mask = 1u8 << bit;
                if e.writes & mask == 0 {
                    continue;
                }
                if let Some((old, _)) = self.pending[bit].take() {
                    let same_block = self.pending_block[bit] == self.block_id;
                    if !same_block && let Some(entry) = self.writer_dead_dyn.get_mut(&old) {
                        // Overwritten only in a later block: live at block exit.
                        entry.1 &= !mask;
                    }
                }
                self.pending[bit] = Some((id, mask));
                self.pending_block[bit] = self.block_id;
            }
        }
        if e.ends_block {
            self.pending_end_block = true;
        }
        // Retire writers that no pending slot references any more.
        if self.writer_dead_dyn.len() > 64 {
            let live: Vec<u64> = self.pending.iter().flatten().map(|(id, _)| *id).collect();
            let retired: Vec<u64> = self.writer_dead_dyn.keys().copied().filter(|id| !live.contains(id)).collect();
            for id in retired {
                let (dyn_dead, block_dead) = self.writer_dead_dyn.remove(&id).unwrap();
                self.retire(dyn_dead, block_dead);
            }
        }
    }

    fn retire(&mut self, dyn_dead: u8, block_dead: u8) {
        self.flags_dead_dynamic += u64::from(dyn_dead.count_ones());
        self.flags_dead_in_block += u64::from(block_dead.count_ones());
        // A writer whose flags are all dead could skip its flag computation.
        let _ = (dyn_dead, block_dead);
    }

    fn report(&mut self) {
        // Writers still pending at the end count as live.
        let remaining: Vec<u64> = self.writer_dead_dyn.keys().copied().collect();
        let mut all_dead_dyn = 0;
        let mut all_dead_block = 0;
        for id in remaining {
            let (d, b) = self.writer_dead_dyn.remove(&id).unwrap();
            let pending: u8 = self
                .pending
                .iter()
                .flatten()
                .filter(|(pid, _)| *pid == id)
                .fold(0, |m, (_, mask)| m | mask);
            self.retire(d & !pending, b & !pending);
        }
        let _ = (&mut all_dead_dyn, &mut all_dead_block);
        let pct = |a: u64, b: u64| 100.0 * a as f64 / b.max(1) as f64;
        let total = self.total;
        println!("instructions traced: {total}");
        println!("\n== state and region ==");
        let mut rows: Vec<_> = self.by_state_region.iter().collect();
        rows.sort_by(|a, b| b.1.cmp(a.1));
        for ((thumb, region), count) in rows {
            println!("  {:5} {:6} {:6.2}%", if *thumb { "Thumb" } else { "ARM" }, region, pct(*count, total));
        }
        println!("\n== op classes ==");
        let mut rows: Vec<_> = self.classes.iter().collect();
        rows.sort_by(|a, b| b.1.cmp(a.1));
        for ((thumb, class), count) in rows {
            println!("  {:5} {:28} {:6.2}%", if *thumb { "Thumb" } else { "ARM" }, class, pct(*count, total));
        }
        println!(
            "  ARM conditional (non-AL): {:.2}% of ARM, failed {:.2}% of those",
            pct(self.arm_conditional, self.by_state_region.iter().filter(|((t, _), _)| !t).map(|(_, c)| c).sum()),
            pct(self.arm_cond_failed, self.arm_conditional)
        );
        self.end_block(false);
        println!("\n== dynamic basic blocks (end at control flow) ==");
        println!("  blocks {}, mean {:.2} insns", self.blocks, total as f64 / self.blocks.max(1) as f64);
        println!("  ended by an unexpected PC change (IRQ, data-proc/ldr to pc): {:.2}%", pct(self.breaks_by_discontinuity, self.blocks));
        let mut lens: Vec<_> = self.block_len_hist.iter().map(|(l, c)| (*l, *c)).collect();
        lens.sort();
        let mut acc = 0;
        for (len, count) in &lens {
            let before = acc;
            acc += count * u64::from(*len);
            for q in [25.0, 50.0, 75.0, 90.0] {
                if pct(before, total) < q && pct(acc, total) >= q {
                    println!("  {q:.0}% of instructions run in blocks of <= {len}");
                }
            }
        }
        println!("\n== flag liveness ==");
        println!("  flag-writing instructions: {:.2}% of all", pct(self.flag_writers, total));
        println!("  written flags dead (perfect, across blocks): {:.2}%", pct(self.flags_dead_dynamic, self.flags_written));
        println!("  written flags dead within their own block:   {:.2}%", pct(self.flags_dead_in_block, self.flags_written));
        let _ = (self.writer_all_dead_dynamic, self.writer_all_dead_in_block);
        println!("\n== footprint ==");
        let mut hot: Vec<_> = self.hot.iter().collect();
        hot.sort_by(|a, b| b.1.insns.cmp(&a.1.insns));
        println!("  distinct block entries: {}", hot.len());
        let mut acc = 0;
        let mut bytes = 0u64;
        let mut marks = vec![50.0, 90.0, 99.0];
        for (i, ((_, thumb), stat)) in hot.iter().enumerate() {
            acc += stat.insns;
            let mean = stat.insns / stat.entries.max(1);
            bytes += mean * if *thumb { 2 } else { 4 };
            while let Some(&q) = marks.first() {
                if pct(acc, total) >= q {
                    println!("  {q:.0}% of instructions in the hottest {} blocks (~{} guest bytes)", i + 1, bytes);
                    marks.remove(0);
                } else {
                    break;
                }
            }
        }
        println!("\n  hottest blocks:");
        for ((pc, thumb), stat) in hot.iter().take(25) {
            println!(
                "  {:08x} {:5} {:6} {:5.2}%  mean len {:.1}",
                pc,
                if *thumb { "Thumb" } else { "ARM" },
                region(*pc),
                pct(stat.insns, total),
                stat.insns as f64 / stat.entries.max(1) as f64
            );
        }
    }
}

thread_local! {
    static STATS: RefCell<Stats> = RefCell::new(Stats::default());
}

fn hook(pc: u32, insn: u32, thumb: bool, cpsr: u32) {
    STATS.with(|stats| stats.borrow_mut().record(pc, insn, thumb, cpsr));
}

/// The P4 benchmark input (`runtime/src/games/gba.rs`, with `KAMENO_BENCH_PLAY`).
fn buttons(frame: u32) -> u16 {
    if (240..650).contains(&frame) && frame % 90 < 4 {
        1 << 3
    } else if (650..1250).contains(&frame) && frame % 90 < 4 {
        1
    } else if frame >= 1500 && frame % 120 < 24 {
        if frame % 240 < 120 { 1 << 4 } else { 1 << 5 }
    } else {
        0
    }
}

fn main() -> Result<(), Error> {
    let args: Vec<String> = env::args().skip(1).collect();
    let (rom, first, last) = match args.as_slice() {
        [rom] => (rom.clone(), 1800, 3300),
        [rom, first, last] => (rom.clone(), first.parse()?, last.parse()?),
        _ => return Err("usage: insn_mix ROM [FIRST LAST]".into()),
    };
    let mut machine = GameBoyAdvance::new(rom_words(&fs::read(rom)?), Boot::Cartridge)
        .map_err(|error| format!("invalid cartridge: {error:?}"))?;
    machine.set_rendering(false);
    for frame in 0..last {
        machine.set_keys(buttons(frame));
        if frame == first {
            trace::set_hook(Some(hook));
        }
        while machine.run(2048) != RunResult::FrameReady {}
    }
    trace::set_hook(None);
    STATS.with(|stats| stats.borrow_mut().report());
    Ok(())
}
