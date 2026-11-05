/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Post-link check for session RAM code (`supren_games::ram_code`).
//!
//! The session images (`.gb_code`, `.nes_code`, `.drone_code`) are linked to
//! the same RAM addresses, and only one is loaded at a time. LLD does not know
//! that: it reuses any long-branch thunk within range, so a call can land on
//! a thunk inside another image, which is some other code once that image is
//! replaced. This check fails the build when
//!
//! - a branch from an image targets an address where that image has neither
//!   a function start nor one of its own thunks, or
//! - resident RAM code (`.data`, `.ram_text`) branches into the image region.
//!
//! Branches within one function are local and allowed. Function starts and
//! thunk ranges come from the linker map (`memory.map`), so stripped release
//! ELFs are checked too.

use std::collections::HashMap;
use std::path::Path;
use std::process::Command;

use object::{Object, ObjectSection};

use crate::build::DynError;
use crate::no_panic::OVERLAY_SECTIONS;

const RESIDENT_SECTIONS: [&str; 2] = [".data", ".ram_text"];

/// One branch with an immediate target, from `llvm-objdump -d`.
#[derive(Debug, PartialEq)]
struct Branch {
    pc: u64,
    call: bool,
    target: u64,
}

/// Parses `  2001e4d6:      \tbl\t0x2001ce04 <name> @ imm = #...`.
fn parse_branch(line: &str) -> Option<Branch> {
    let mut fields = line.split('\t');
    let pc = fields.next()?.trim().strip_suffix(':')?;
    let pc = u64::from_str_radix(pc, 16).ok()?;
    let call = match fields.next()?.trim() {
        "bl" | "blx" => true,
        "b" | "b.w" => false,
        _ => return None,
    };
    let target = fields
        .next()?
        .split_whitespace()
        .next()?
        .strip_prefix("0x")?;
    let target = u64::from_str_radix(target, 16).ok()?;
    Some(Branch { pc, call, target })
}

/// One output section in the linker map: its range, function ranges (sorted
/// by start) and the linker's thunk ranges.
#[derive(Default)]
struct Functions {
    section: (u64, u64),
    functions: Vec<(u64, u64)>,
    thunks: Vec<(u64, u64)>,
}

impl Functions {
    /// A branch may land on a function start or in one of the section's own
    /// thunks.
    fn valid_target(&self, address: u64) -> bool {
        self.functions
            .binary_search_by_key(&address, |&(start, _)| start)
            .is_ok()
            || self
                .thunks
                .iter()
                .any(|&(start, end)| (start..end).contains(&address))
    }

    fn containing(&self, address: u64) -> Option<(u64, u64)> {
        let index = self
            .functions
            .partition_point(|&(start, _)| start <= address);
        let range = *self.functions.get(index.checked_sub(1)?)?;
        (address < range.1).then_some(range)
    }
}

/// Parses an LLD `-Map` file into its output sections. Columns: VMA, LMA,
/// size, align, then the name indented by 0 (output section), 8 (input
/// section) or 16 (symbol) spaces.
fn parse_map(map: &str) -> HashMap<String, Functions> {
    let mut sections: HashMap<String, Functions> = HashMap::new();
    let mut current: Option<String> = None;
    for line in map.lines().skip(1) {
        let (Some(columns), Some(name)) = (line.get(..33), line.get(33..)) else {
            continue;
        };
        let mut fields = columns.split_whitespace();
        let (Some(vma), Some(_), Some(size)) = (fields.next(), fields.next(), fields.next()) else {
            continue;
        };
        let (Ok(vma), Ok(size)) = (u64::from_str_radix(vma, 16), u64::from_str_radix(size, 16))
        else {
            continue;
        };
        let indent = name.len() - name.trim_start().len();
        let name = name.trim();
        if indent == 0 {
            current = name.starts_with('.').then(|| name.to_string());
            if let Some(current) = &current {
                sections.entry(current.clone()).or_default().section = (vma, vma + size);
            }
            continue;
        }
        let Some(section) = current.as_ref().and_then(|name| sections.get_mut(name)) else {
            continue;
        };
        if indent == 8 && name.ends_with("(.text.thunk)") {
            section.thunks.push((vma, vma + size));
        } else if indent == 16 && size > 0 && vma & 1 == 1 {
            // Thumb function symbols have odd addresses; data symbols even.
            section.functions.push((vma & !1, (vma & !1) + size));
        }
    }
    for section in sections.values_mut() {
        section.functions.sort_unstable();
    }
    sections
}

/// The violation for `branch` in a section with `functions`, if any.
/// `resident` sections may not branch into `images` at all.
fn violation(
    branch: &Branch,
    resident: bool,
    images: &std::ops::Range<u64>,
    functions: &Functions,
) -> Option<&'static str> {
    if !images.contains(&branch.target) {
        return None;
    }
    if resident {
        return Some("resident code branches into session RAM code");
    }
    let local = !branch.call
        && functions
            .containing(branch.pc)
            .is_some_and(|(start, end)| (start..end).contains(&branch.target));
    (!local && !functions.valid_target(branch.target))
        .then_some("branch targets another image's code (a reused linker thunk)")
}

/// Fails if any session RAM code branch can land in another image. `map`
/// is the linker map written with `elf`.
pub fn check(elf: &Path, map: &Path) -> Result<(), DynError> {
    let data = std::fs::read(elf).map_err(|error| format!("{}: {error}", elf.display()))?;
    let file = object::File::parse(&*data)?;
    let map_text =
        std::fs::read_to_string(map).map_err(|error| format!("{}: {error}", map.display()))?;
    let mut map_sections = parse_map(&map_text);
    let mut checked = Vec::new();
    // Widened by each overlay section; stays `None` if there are no images.
    let mut bounds: Option<(u64, u64)> = None;
    for section in file.sections() {
        let Ok(name) = section.name() else { continue };
        let overlay = OVERLAY_SECTIONS.contains(&name);
        if !overlay && !RESIDENT_SECTIONS.contains(&name) {
            continue;
        }
        let range = (section.address(), section.address() + section.size());
        let functions = map_sections.remove(name).unwrap_or_default();
        if functions.section != range {
            // Cargo did not relink this ELF; it was checked when it was.
            println!(
                "⚠ Session RAM code not checked: {} is from another build",
                map.display()
            );
            return Ok(());
        }
        if overlay {
            bounds = Some(match bounds {
                Some((start, end)) => (start.min(range.0), end.max(range.1)),
                None => range,
            });
        }
        checked.push((name.to_string(), !overlay, functions));
    }
    let Some((start, end)) = bounds.filter(|(start, end)| start < end) else {
        return Ok(());
    };
    let images = start..end;
    let mut problems = Vec::new();
    for (name, resident, functions) in &checked {
        let output = Command::new("llvm-objdump")
            .args(["-d", "--no-show-raw-insn", "-j", name])
            .arg(elf)
            .output()
            .map_err(|error| format!("llvm-objdump: {error}"))?;
        if !output.status.success() {
            return Err(format!("llvm-objdump failed on {name}").into());
        }
        for branch in String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter_map(parse_branch)
        {
            if let Some(problem) = violation(&branch, *resident, &images, functions) {
                problems.push(format!(
                    "  {name} {:#x} -> {:#x}: {problem}",
                    branch.pc, branch.target
                ));
            }
        }
    }
    if problems.is_empty() {
        println!("✓ Session RAM code: no branch crosses into another image");
        return Ok(());
    }
    Err(format!(
        "session RAM code check failed ({} branches). Make the shared callee resident \
         (`.data.ramfunc`, or `.ram_text` in memory.x) so no image needs a thunk to it:\n{}",
        problems.len(),
        problems.join("\n")
    )
    .into())
}

#[cfg(test)]
mod tests {
    use super::{Branch, Functions, parse_branch, parse_map, violation};

    #[test]
    fn parses_calls_and_branches_but_not_conditional_ones() {
        assert_eq!(
            parse_branch("2001e4d6:      \tbl\t0x2001ce04 <memcpy> @ imm = #-0x16d6"),
            Some(Branch {
                pc: 0x2001_e4d6,
                call: true,
                target: 0x2001_ce04
            })
        );
        assert_eq!(
            parse_branch("20017c1a:      \tb.w\t0x2001734a <f+0x1176> @ imm = #-0x8d4")
                .map(|branch| branch.call),
            Some(false)
        );
        assert_eq!(parse_branch("200169fc:      \tblt.w\t0x200166c6 <f>"), None);
        assert_eq!(parse_branch("200169fc:      \tbx\tlr"), None);
    }

    #[test]
    fn map_gives_sections_function_starts_and_thunks() {
        let map = concat!(
            "     VMA      LMA     Size Align Out     In      Symbol\n",
            "20016540 1061ac28     73ca     4 .gb_code\n",
            "20016540 1061ac28      14c     2         a.o:(.gb_ramfunc.x)\n",
            "20016540 1061ac28        0     1                 $t\n",
            "20016541 1061ac29      14c     1                 gb::x\n",
            "2001668c 1061ad74       14     4         <internal>:(.text.thunk)\n",
            "20016700 1061ade8        4     4                 gb::DATA\n",
        );
        let sections = parse_map(map);
        let gb = &sections[".gb_code"];
        assert_eq!(gb.section, (0x2001_6540, 0x2001_6540 + 0x73ca));
        assert_eq!(gb.functions, vec![(0x2001_6540, 0x2001_668c)]);
        assert_eq!(gb.thunks, vec![(0x2001_668c, 0x2001_66a0)]);
    }

    #[test]
    fn flags_foreign_targets_and_resident_branches_only() {
        let images = 0x2000..0x3000;
        let functions = Functions {
            section: (0x2000, 0x3000),
            functions: vec![(0x2000, 0x2100), (0x2100, 0x2110)],
            thunks: vec![(0x2200, 0x2214)],
        };
        let branch = |pc, call, target| Branch { pc, call, target };
        let check = |branch: Branch, resident| violation(&branch, resident, &images, &functions);
        // Own function start, own thunk, local branch, outside the region.
        assert_eq!(check(branch(0x2010, true, 0x2100), false), None);
        assert_eq!(check(branch(0x2010, true, 0x220a), false), None);
        assert_eq!(check(branch(0x2010, false, 0x2080), false), None);
        assert_eq!(check(branch(0x2010, true, 0x1000_0000), false), None);
        // Mid-function call or tail branch: another image's thunk.
        assert!(check(branch(0x2010, true, 0x2104), false).is_some());
        assert!(check(branch(0x2010, false, 0x2104), false).is_some());
        // Resident code may not branch into the region at all.
        assert!(check(branch(0x8000, true, 0x2000), true).is_some());
    }
}
