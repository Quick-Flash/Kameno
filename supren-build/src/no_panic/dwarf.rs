/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! In-process DWARF queries for `no-panic`, so analysis needs no external
//! `llvm-addr2line` / `llvm-dwarfdump` (neither ships with Windows LLVM).

use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

use gimli::Reader as _;
use object::{Object, ObjectSection, ObjectSymbol};

use super::{CodeRanges, Frame, Function};
use crate::build::DynError;

type Reader = gimli::EndianArcSlice<gimli::RunTimeEndian>;
type SharedUnit = Rc<gimli::Unit<Reader>>;

pub struct DebugInfo {
    dwarf: Arc<gimli::Dwarf<Reader>>,
    context: addr2line::Context<Reader>,
    overlay_symbols: HashMap<String, u64>,
    overlay_ranges: Vec<(u64, u64)>,
}

impl DebugInfo {
    pub fn load(elf: &Path) -> Result<Self, DynError> {
        let data = fs::read(elf).map_err(|error| format!("{}: {error}", elf.display()))?;
        let file =
            object::File::parse(&*data).map_err(|error| format!("{}: {error}", elf.display()))?;
        let endian = if file.is_little_endian() {
            gimli::RunTimeEndian::Little
        } else {
            gimli::RunTimeEndian::Big
        };
        let dwarf = gimli::Dwarf::load(|id| -> Result<Reader, gimli::Error> {
            let bytes = file
                .section_by_name(id.name())
                .and_then(|section| section.uncompressed_data().ok())
                .unwrap_or(Cow::Borrowed(&[]));
            Ok(Reader::new(Arc::from(&*bytes), endian))
        })?;
        let mut info = Self::from_dwarf(dwarf)?;
        for section in file.sections() {
            let Ok(name) = section.name() else { continue };
            let Some(domain) = super::overlay_domain(name) else {
                continue;
            };
            info.overlay_ranges
                .push((section.address(), section.address() + section.size()));
            for symbol in file
                .symbols()
                .filter(|symbol| symbol.section_index() == Some(section.index()))
            {
                if let Ok(name) = symbol.name() {
                    info.overlay_symbols.insert(name.to_string(), domain);
                }
            }
        }
        Ok(info)
    }

    fn from_dwarf(dwarf: gimli::Dwarf<Reader>) -> Result<Self, DynError> {
        let dwarf = Arc::new(dwarf);
        let context = addr2line::Context::from_arc_dwarf(dwarf.clone())?;
        Ok(Self {
            dwarf,
            context,
            overlay_symbols: HashMap::new(),
            overlay_ranges: Vec::new(),
        })
    }

    /// Inline chain per address, innermost frame first. Addresses with no
    /// debug info map to an empty chain.
    pub fn inline_chains(&self, sites: &[u64]) -> BTreeMap<u64, Vec<Frame>> {
        let mut chains = BTreeMap::new();
        for &site in sites {
            let mut chain = Vec::new();
            // addr2line sees only numeric VMA, so it cannot choose between
            // overlaid images. Function-range matching remains authoritative.
            if site >> 32 != 0 {
                chains.insert(site, chain);
                continue;
            }
            if let Ok(mut frames) = self.context.find_frames(site).skip_all_loads() {
                while let Ok(Some(frame)) = frames.next() {
                    let function = frame
                        .function
                        .as_ref()
                        .and_then(|name| name.demangle().ok())
                        .map_or_else(|| "??".to_string(), Cow::into_owned);
                    let location = frame.location.map_or_else(
                        || "??:0".to_string(),
                        |location| {
                            format!(
                                "{}:{}",
                                location.file.unwrap_or("??").replace('\\', "/"),
                                location.line.unwrap_or(0)
                            )
                        },
                    );
                    chain.push(Frame { function, location });
                }
            }
            chains.insert(site, chain);
        }
        chains
    }

    /// Machine-code address ranges of each marked function, keyed by
    /// (file, line). Every subprogram (out-of-line body) or inlined-subroutine
    /// DIE with code is traced through `abstract_origin` / `specification` to
    /// the declaration carrying its file and line. Absent key means no code:
    /// a bare declaration or abstract DIE can outlive code LLVM deleted.
    #[cfg(test)]
    pub(super) fn code_ranges(&self, marked: &[&Function]) -> Result<CodeRanges, DynError> {
        Ok(self.code_ranges_with_inlined(marked)?.0)
    }

    /// `code_ranges`, plus the subset of ranges that come from inlined
    /// copies (the rest are out-of-line bodies).
    pub(super) fn code_ranges_with_inlined(
        &self,
        marked: &[&Function],
    ) -> Result<(CodeRanges, CodeRanges), DynError> {
        let mut result = CodeRanges::new();
        let mut inlined = CodeRanges::new();
        if marked.is_empty() {
            return Ok((result, inlined));
        }
        let mut by_line: HashMap<usize, Vec<&Function>> = HashMap::new();
        for function in marked {
            by_line.entry(function.line).or_default().push(function);
        }

        let dwarf = &*self.dwarf;
        let mut units = Units::new(dwarf)?;
        let starts: Vec<usize> = units.headers.iter().map(|(start, _)| *start).collect();
        // (declaring unit start, file index) -> resolved path.
        let mut files: HashMap<(usize, u64), Option<String>> = HashMap::new();
        for start in starts {
            let unit = units.unit_at(start)?;
            let mut entries = unit.entries();
            let mut owners: Vec<(isize, u64)> = Vec::new();
            while let Some(entry) = entries.next_dfs()?.cloned() {
                let depth = entries.depth();
                while owners
                    .last()
                    .is_some_and(|(owner_depth, _)| *owner_depth >= depth)
                {
                    owners.pop();
                }
                if !matches!(
                    entry.tag(),
                    gimli::DW_TAG_subprogram | gimli::DW_TAG_inlined_subroutine
                ) {
                    continue;
                }
                let domain = if entry.tag() == gimli::DW_TAG_subprogram {
                    linkage_name(dwarf, &mut units, unit.clone(), &entry)?
                        .and_then(|name| self.overlay_symbols.get(&name).copied())
                        .unwrap_or_else(|| owners.last().map_or(0, |(_, domain)| *domain))
                } else {
                    owners.last().map_or(0, |(_, domain)| *domain)
                };
                if entry.tag() == gimli::DW_TAG_subprogram {
                    owners.push((depth, domain));
                }
                let mut ranges = Vec::new();
                let mut iter = dwarf.die_ranges(&unit, &entry)?;
                while let Some(range) = iter.next()? {
                    // Address 0 is a tombstone for code removed by the linker.
                    if range.begin != 0 && range.begin < range.end {
                        let overlay = self
                            .overlay_ranges
                            .iter()
                            .any(|(low, high)| range.begin >= *low && range.begin < *high);
                        if overlay && domain == 0 {
                            return Err(format!("DWARF range {:#x}..{:#x} overlaps overlay code but has no section owner", range.begin, range.end).into());
                        }
                        ranges.push((tag_addr(range.begin, domain), tag_addr(range.end, domain)));
                    }
                }
                if ranges.is_empty() {
                    continue;
                }
                let Some(Declaration {
                    line,
                    file: file_index,
                    unit: declaring,
                }) = declaration(&mut units, unit.clone(), &entry)?
                else {
                    continue;
                };
                let Some(candidates) = by_line.get(&line) else {
                    continue;
                };
                let declaring_start = unit_start(&declaring.header);
                let file = files
                    .entry((declaring_start, file_index))
                    .or_insert_with(|| file_path(dwarf, &declaring, file_index));
                let Some(file) = file else { continue };
                for function in candidates {
                    if file.ends_with(&function.file) {
                        result
                            .entry((function.file.clone(), function.line))
                            .or_default()
                            .extend(&ranges);
                        if entry.tag() == gimli::DW_TAG_inlined_subroutine {
                            inlined
                                .entry((function.file.clone(), function.line))
                                .or_default()
                                .extend(&ranges);
                        }
                    }
                }
            }
        }
        // Several DIEs can repeat a range (nested inlining); drop duplicates.
        for ranges in result.values_mut() {
            let mut seen = HashSet::new();
            ranges.retain(|range| seen.insert(*range));
        }
        Ok((result, inlined))
    }
}

fn tag_addr(address: u64, domain: u64) -> u64 {
    (domain << 32) | (address & 0xffff_ffff)
}

fn linkage_name(
    dwarf: &gimli::Dwarf<Reader>,
    units: &mut Units<'_>,
    unit: SharedUnit,
    entry: &gimli::DebuggingInformationEntry<Reader>,
) -> Result<Option<String>, DynError> {
    let mut unit = unit;
    let mut current = entry.clone();
    let mut seen = HashSet::new();
    loop {
        if !seen.insert((unit_start(&unit.header), current.offset().0)) {
            return Ok(None);
        }
        if let Some(value) = current
            .attr(gimli::DW_AT_linkage_name)
            .or(current.attr(gimli::DW_AT_MIPS_linkage_name))
            .or(current.attr(gimli::DW_AT_name))
        {
            let string = dwarf.attr_string(&unit, value.raw_value())?;
            return Ok(Some(string.to_string_lossy()?.into_owned()));
        }
        let reference = current
            .attr_value(gimli::DW_AT_abstract_origin)
            .or_else(|| current.attr_value(gimli::DW_AT_specification));
        match reference {
            Some(gimli::AttributeValue::UnitRef(offset)) => current = unit.entry(offset)?,
            Some(gimli::AttributeValue::DebugInfoRef(offset)) => {
                let Some((target, offset)) = units.locate(offset)? else {
                    return Ok(None);
                };
                current = target.entry(offset)?;
                unit = target;
            }
            _ => return Ok(None),
        }
    }
}

fn unit_start(header: &gimli::UnitHeader<Reader>) -> usize {
    header.offset().0
}

/// All compilation units, loaded on demand: inlined code refers to its
/// abstract origin in whichever unit defined the function.
struct Units<'a> {
    dwarf: &'a gimli::Dwarf<Reader>,
    /// (start offset in .debug_info, header), sorted by offset.
    headers: Vec<(usize, gimli::UnitHeader<Reader>)>,
    loaded: HashMap<usize, SharedUnit>,
}

impl<'a> Units<'a> {
    fn new(dwarf: &'a gimli::Dwarf<Reader>) -> Result<Self, DynError> {
        let mut headers = Vec::new();
        let mut iter = dwarf.units();
        while let Some(header) = iter.next()? {
            let start = unit_start(&header);
            headers.push((start, header));
        }
        headers.sort_by_key(|(start, _)| *start);
        Ok(Self {
            dwarf,
            headers,
            loaded: HashMap::new(),
        })
    }

    fn unit_at(&mut self, start: usize) -> Result<SharedUnit, DynError> {
        if let Some(unit) = self.loaded.get(&start) {
            return Ok(unit.clone());
        }
        let header = self
            .headers
            .iter()
            .find(|(offset, _)| *offset == start)
            .ok_or("unit not found")?
            .1
            .clone();
        let unit = Rc::new(self.dwarf.unit(header)?);
        self.loaded.insert(start, unit.clone());
        Ok(unit)
    }

    /// Unit containing a `.debug_info` offset, and the offset within it.
    fn locate(
        &mut self,
        offset: gimli::DebugInfoOffset,
    ) -> Result<Option<(SharedUnit, gimli::UnitOffset)>, DynError> {
        let index = self
            .headers
            .partition_point(|(start, _)| *start <= offset.0);
        let Some((start, header)) = index.checked_sub(1).map(|index| &self.headers[index]) else {
            return Ok(None);
        };
        let (start, unit_offset) = (*start, offset.to_unit_offset(header));
        match unit_offset {
            Some(unit_offset) => Ok(Some((self.unit_at(start)?, unit_offset))),
            None => Ok(None),
        }
    }
}

/// Where a function is declared.
struct Declaration {
    line: usize,
    /// Index into the declaring unit's file table.
    file: u64,
    unit: SharedUnit,
}

/// Declaration of an entry, or of the nearest entry it refers to through
/// `abstract_origin` / `specification`. The unit is the one holding the
/// declaration, which owns the file index.
///
/// Chains have no fixed depth, so they are followed to the end. `Ok(None)`
/// means the chain ended without a declaration (compiler-generated code).
/// A cycle, a dangling reference or an unknown reference form is an error:
/// treating those as "no declaration" would make the function look absent
/// from the firmware, which reads as a pass.
fn declaration(
    units: &mut Units,
    unit: SharedUnit,
    entry: &gimli::DebuggingInformationEntry<Reader>,
) -> Result<Option<Declaration>, DynError> {
    let mut unit = unit;
    let mut current = entry.clone();
    let mut visited = HashSet::new();
    loop {
        let position = (unit_start(&unit.header), current.offset().0);
        if !visited.insert(position) {
            return Err(format!(
                "cyclic abstract_origin/specification chain at .debug_info offset {:#x}",
                position.0 + position.1
            )
            .into());
        }
        let line = current.attr_value(gimli::DW_AT_decl_line);
        let file = current.attr_value(gimli::DW_AT_decl_file);
        if let (Some(line), Some(file)) = (
            line.and_then(|value| value.udata_value()),
            file.and_then(|value| match value {
                gimli::AttributeValue::FileIndex(index) => Some(index),
                other => other.udata_value(),
            }),
        ) {
            return Ok(Some(Declaration {
                line: line as usize,
                file,
                unit,
            }));
        }
        let next = current
            .attr_value(gimli::DW_AT_abstract_origin)
            .or_else(|| current.attr_value(gimli::DW_AT_specification));
        match next {
            None => return Ok(None),
            Some(gimli::AttributeValue::UnitRef(offset)) => {
                current = unit.entry(offset)?;
            }
            Some(gimli::AttributeValue::DebugInfoRef(offset)) => {
                let Some((target, offset)) = units.locate(offset)? else {
                    return Err(format!(
                        "dangling DIE reference to .debug_info offset {:#x}",
                        offset.0
                    )
                    .into());
                };
                current = target.entry(offset)?;
                unit = target;
            }
            Some(other) => {
                return Err(format!("unsupported DIE reference form {other:?}").into());
            }
        }
    }
}

/// `/`-separated path of file `index` in the unit's line program.
fn file_path(
    dwarf: &gimli::Dwarf<Reader>,
    unit: &gimli::Unit<Reader>,
    index: u64,
) -> Option<String> {
    let header = unit.line_program.as_ref()?.header();
    let file = header.file(index)?;
    let name = dwarf.attr_string(unit, file.path_name()).ok()?;
    let name = name.to_string_lossy().ok()?.replace('\\', "/");
    let directory = match file.directory(header) {
        Some(directory) => {
            let directory = dwarf.attr_string(unit, directory).ok()?;
            directory.to_string_lossy().ok()?.replace('\\', "/")
        }
        None => String::new(),
    };
    Some(
        if directory.is_empty() || name.starts_with('/') || name.contains(':') {
            name
        } else {
            format!("{directory}/{name}")
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::no_panic::Policy;
    use gimli::write;
    use object::ObjectSymbol;
    use std::path::PathBuf;

    // ---- Real compiler output: tests/fixtures/dwarf_fixture.elf ----------

    const FIXTURE_SOURCE: &str = include_str!("../../tests/fixtures/dwarf_fixture.rs");

    fn fixture_elf() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/dwarf_fixture.elf")
    }

    fn function(file: &str, name: &str, line: usize) -> Function {
        Function {
            file: file.to_string(),
            line,
            name: name.to_string(),
            owner: None,
            policy: Policy::NoPanic,
            reason: None,
            checked: true,
        }
    }

    /// 1-based line of `fn <name>` following its `// FIXTURE:<name>` marker.
    fn fixture_line(name: &str) -> usize {
        let lines: Vec<&str> = FIXTURE_SOURCE.lines().collect();
        let marker = format!("// FIXTURE:{name}");
        let at = lines
            .iter()
            .position(|line| line.contains(&marker))
            .expect("marker in fixture source");
        let signature = format!("fn {name}");
        let offset = lines[at + 1..]
            .iter()
            .position(|line| line.contains(&signature))
            .expect("function after marker");
        at + offset + 2
    }

    fn fixture_ranges(info: &DebugInfo, name: &str) -> Vec<(u64, u64)> {
        let marked = function("dwarf_fixture.rs", name, fixture_line(name));
        info.code_ranges(&[&marked])
            .unwrap()
            .get(&(marked.file.clone(), marked.line))
            .cloned()
            .unwrap_or_default()
    }

    /// (address, end) of every sized ELF symbol whose name contains `part`.
    fn symbols(part: &str) -> Vec<(u64, u64)> {
        let data = fs::read(fixture_elf()).unwrap();
        let file = object::File::parse(&*data).unwrap();
        file.symbols()
            .filter(|symbol| symbol.size() > 0 && symbol.name().is_ok_and(|n| n.contains(part)))
            // Thumb function symbols carry the instruction-set bit in bit 0.
            .map(|symbol| {
                let start = symbol.address() & !1;
                (start, start + symbol.size())
            })
            .collect()
    }

    fn symbol(part: &str) -> (u64, u64) {
        let found = symbols(part);
        assert_eq!(found.len(), 1, "symbols containing {part:?}: {found:?}");
        found[0]
    }

    fn inside(range: &(u64, u64), symbol: &(u64, u64)) -> bool {
        range.0 >= symbol.0 && range.1 <= symbol.1
    }

    fn fixture() -> DebugInfo {
        DebugInfo::load(&fixture_elf()).unwrap()
    }

    #[test]
    fn out_of_line_function_maps_to_its_own_code() {
        let ranges = fixture_ranges(&fixture(), "plain");
        assert_eq!(ranges.len(), 1);
        assert!(inside(&ranges[0], &symbol("plain")));
    }

    #[test]
    fn overlay_owner_tags_dwarf_ranges_by_linkage_name() {
        let mut info = fixture();
        let data = fs::read(fixture_elf()).unwrap();
        let file = object::File::parse(&*data).unwrap();
        let plain = file
            .symbols()
            .find(|symbol| {
                symbol.size() > 0 && symbol.name().is_ok_and(|name| name.contains("plain"))
            })
            .unwrap();
        let name = plain.name().unwrap().to_string();
        let start = plain.address() & !1;
        let end = start + plain.size();
        info.overlay_symbols.insert(name, 1);
        info.overlay_ranges.push((start, end));
        let ranges = fixture_ranges(&info, "plain");
        assert_eq!(ranges.len(), 1);
        assert_eq!(ranges[0].0 >> 32, 1);
        assert_eq!(ranges[0].0 & 0xffff_ffff, start);
    }

    #[test]
    fn inline_copy_inherits_physical_parent_section() {
        let mut info = fixture();
        let data = fs::read(fixture_elf()).unwrap();
        let file = object::File::parse(&*data).unwrap();
        let mut caller_ranges = Vec::new();
        for symbol in file.symbols().filter(|symbol| symbol.size() > 0) {
            let name = symbol.name().unwrap_or_default();
            if name.contains("caller_a") || name.contains("caller_b") {
                let start = symbol.address() & !1;
                caller_ranges.push((start, start + symbol.size()));
                info.overlay_symbols.insert(name.to_string(), 1);
                info.overlay_ranges.push((start, start + symbol.size()));
            } else if name.contains("inlined") {
                // Abstract callee symbol lives in NES image, but copies compile
                // into callers' GB image and must inherit caller placement.
                info.overlay_symbols.insert(name.to_string(), 2);
            }
        }
        let ranges = fixture_ranges(&info, "inlined");
        assert!(ranges.iter().any(|(low, high)| {
            low >> 32 == 1
                && caller_ranges.iter().any(|(start, end)| {
                    (*start..*end).contains(&(low & 0xffff_ffff)) && (high & 0xffff_ffff) <= *end
                })
        }));
    }

    #[test]
    fn inlined_function_maps_to_every_inlined_copy() {
        let ranges = fixture_ranges(&fixture(), "inlined");
        let (a, b) = (symbol("caller_a"), symbol("caller_b"));
        assert!(ranges.iter().any(|range| inside(range, &a)));
        assert!(ranges.iter().any(|range| inside(range, &b)));
        assert!(
            ranges
                .iter()
                .all(|range| inside(range, &a) || inside(range, &b))
        );
    }

    #[test]
    fn generic_function_maps_to_every_instantiation() {
        let ranges = fixture_ranges(&fixture(), "generic");
        let instantiations = symbols("generic");
        assert_eq!(instantiations.len(), 2);
        for instantiation in &instantiations {
            assert!(ranges.iter().any(|range| inside(range, instantiation)));
        }
    }

    /// The old `llvm-dwarfdump --name=` approach never saw this code: its DIE
    /// is named `{async_fn#0}`, not `async_body`.
    #[test]
    fn async_function_maps_to_its_poll_body() {
        let ranges = fixture_ranges(&fixture(), "async_body");
        assert!(!ranges.is_empty());
        let start = symbol("_start");
        assert!(ranges.iter().all(|range| inside(range, &start)));
    }

    #[test]
    fn code_removed_by_the_linker_has_no_ranges() {
        assert!(fixture_ranges(&fixture(), "dead").is_empty());
    }

    #[test]
    fn marking_nothing_yields_nothing() {
        assert!(fixture().code_ranges(&[]).unwrap().is_empty());
    }

    #[test]
    fn inline_chain_runs_from_inlined_function_out_to_its_caller() {
        let info = fixture();
        let address = fixture_ranges(&info, "inlined")[0].0;
        let chains = info.inline_chains(&[address]);
        let chain = &chains[&address];
        assert!(chain.len() >= 2, "{:?}", chain.len());
        assert!(
            chain[0].function.contains("inlined"),
            "{}",
            chain[0].function
        );
        assert!(chain.last().unwrap().function.contains("caller_"));
        let body = FIXTURE_SOURCE
            .lines()
            .position(|line| line.contains("x ^ 0x5a5a"))
            .unwrap()
            + 1;
        assert!(
            chain[0]
                .location
                .ends_with(&format!("dwarf_fixture.rs:{body}")),
            "{}",
            chain[0].location
        );
    }

    #[test]
    fn address_without_debug_info_has_an_empty_chain() {
        let chains = fixture().inline_chains(&[0x1]);
        assert!(chains[&0x1].is_empty());
    }

    #[test]
    fn unreadable_inputs_are_errors_naming_the_file() {
        let missing = Path::new("no_such.elf");
        let error = DebugInfo::load(missing).err().unwrap().to_string();
        assert!(error.contains("no_such.elf"), "{error}");

        let not_elf = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
        let error = DebugInfo::load(&not_elf).err().unwrap().to_string();
        assert!(error.contains("Cargo.toml"), "{error}");
    }

    // ---- Synthetic DWARF: shapes rustc will not produce on demand --------

    fn encoding() -> gimli::Encoding {
        gimli::Encoding {
            format: gimli::Format::Dwarf32,
            version: 4,
            address_size: 4,
        }
    }

    fn string(text: &str) -> write::LineString {
        write::LineString::String(text.as_bytes().to_vec())
    }

    /// New unit whose line program lists `files` (file index 1 is the first).
    fn add_unit(dwarf: &mut write::Dwarf, files: &[&str]) -> (write::UnitId, Vec<write::FileId>) {
        let mut program = write::LineProgram::new(
            encoding(),
            gimli::LineEncoding::default(),
            string("/work"),
            None,
            string(files[0]),
            None,
        );
        let directory = program.default_directory();
        let ids = files
            .iter()
            .map(|file| program.add_file(string(file), directory, None))
            .collect();
        (dwarf.units.add(write::Unit::new(encoding(), program)), ids)
    }

    fn declaration_die(
        unit: &mut write::Unit,
        file: write::FileId,
        line: u64,
    ) -> write::UnitEntryId {
        let root = unit.root();
        let id = unit.add(root, gimli::DW_TAG_subprogram);
        let entry = unit.get_mut(id);
        entry.set(
            gimli::DW_AT_decl_file,
            write::AttributeValue::FileIndex(Some(file)),
        );
        entry.set(gimli::DW_AT_decl_line, write::AttributeValue::Udata(line));
        id
    }

    /// DIE of `tag` pointing at `origin`, with code at `[low, low + len)`.
    fn referencing_die(
        unit: &mut write::Unit,
        tag: gimli::DwTag,
        origin: write::AttributeValue,
        code: Option<(u64, u64)>,
    ) -> write::UnitEntryId {
        let root = unit.root();
        let id = unit.add(root, tag);
        let entry = unit.get_mut(id);
        entry.set(gimli::DW_AT_abstract_origin, origin);
        if let Some((low, len)) = code {
            entry.set(
                gimli::DW_AT_low_pc,
                write::AttributeValue::Address(write::Address::Constant(low)),
            );
            entry.set(gimli::DW_AT_high_pc, write::AttributeValue::Udata(len));
        }
        id
    }

    fn read_back(dwarf: write::Dwarf) -> DebugInfo {
        read_back_with(dwarf, |_, _| {})
    }

    /// `edit` may corrupt each written section before it is read back.
    fn read_back_with(
        mut dwarf: write::Dwarf,
        edit: impl Fn(gimli::SectionId, &mut Vec<u8>),
    ) -> DebugInfo {
        let mut sections = write::Sections::new(write::EndianVec::new(gimli::LittleEndian));
        dwarf.write(&mut sections).unwrap();
        let mut data: HashMap<&'static str, Vec<u8>> = HashMap::new();
        sections
            .for_each(|id, writer| {
                let mut bytes = writer.slice().to_vec();
                edit(id, &mut bytes);
                data.insert(id.name(), bytes);
                Ok::<(), gimli::Error>(())
            })
            .unwrap();
        let read = gimli::Dwarf::load(|id| -> Result<Reader, gimli::Error> {
            let bytes = data.get(id.name()).cloned().unwrap_or_default();
            Ok(Reader::new(Arc::from(bytes), gimli::RunTimeEndian::Little))
        })
        .unwrap();
        DebugInfo::from_dwarf(read).unwrap()
    }

    fn ranges_of(
        info: &DebugInfo,
        file: &str,
        line: usize,
    ) -> Result<Option<Vec<(u64, u64)>>, String> {
        let marked = function(file, "f", line);
        info.code_ranges(&[&marked])
            .map(|ranges| ranges.get(&(file.to_string(), line)).cloned())
            .map_err(|error| error.to_string())
    }

    #[test]
    fn long_reference_chains_are_followed_to_the_declaration() {
        let mut dwarf = write::Dwarf::new();
        let (id, files) = add_unit(&mut dwarf, &["f.rs"]);
        let unit = dwarf.units.get_mut(id);
        let mut previous = declaration_die(unit, files[0], 42);
        for _ in 0..40 {
            previous = referencing_die(
                unit,
                gimli::DW_TAG_subprogram,
                write::AttributeValue::UnitRef(previous),
                None,
            );
        }
        referencing_die(
            unit,
            gimli::DW_TAG_inlined_subroutine,
            write::AttributeValue::UnitRef(previous),
            Some((0x1000, 0x10)),
        );
        let info = read_back(dwarf);
        assert_eq!(
            ranges_of(&info, "f.rs", 42),
            Ok(Some(vec![(0x1000, 0x1010)]))
        );
    }

    #[test]
    fn reference_cycles_are_errors_not_absent_functions() {
        let mut dwarf = write::Dwarf::new();
        let (id, _) = add_unit(&mut dwarf, &["f.rs"]);
        let unit = dwarf.units.get_mut(id);
        let root = unit.root();
        let a = unit.add(root, gimli::DW_TAG_subprogram);
        let b = unit.add(root, gimli::DW_TAG_subprogram);
        unit.get_mut(b).set(
            gimli::DW_AT_abstract_origin,
            write::AttributeValue::UnitRef(a),
        );
        let entry = unit.get_mut(a);
        entry.set(
            gimli::DW_AT_abstract_origin,
            write::AttributeValue::UnitRef(b),
        );
        entry.set(
            gimli::DW_AT_low_pc,
            write::AttributeValue::Address(write::Address::Constant(0x1000)),
        );
        entry.set(gimli::DW_AT_high_pc, write::AttributeValue::Udata(4));
        let info = read_back(dwarf);
        let error = ranges_of(&info, "f.rs", 1).unwrap_err();
        assert!(error.contains("cyclic"), "{error}");
    }

    /// A reference past the end of `.debug_info` means corrupt or truncated
    /// DWARF. Reading it as "no declaration" would hide real functions.
    #[test]
    fn dangling_references_are_errors_not_absent_functions() {
        let mut dwarf = write::Dwarf::new();
        let (caller, _) = add_unit(&mut dwarf, &["f.rs"]);
        let (callee, files) = add_unit(&mut dwarf, &["f.rs"]);
        let declared = declaration_die(dwarf.units.get_mut(callee), files[0], 7);
        referencing_die(
            dwarf.units.get_mut(caller),
            gimli::DW_TAG_inlined_subroutine,
            write::AttributeValue::DebugInfoRef(write::DebugInfoRef::Entry(callee, declared)),
            Some((0x1000, 4)),
        );
        // Cut `.debug_info` after the first unit: the target no longer exists.
        let info = read_back_with(dwarf, |id, bytes| {
            if id == gimli::SectionId::DebugInfo {
                let first_unit = u32::from_le_bytes(bytes[..4].try_into().unwrap()) as usize + 4;
                bytes.truncate(first_unit);
            }
        });
        let error = ranges_of(&info, "f.rs", 7).unwrap_err();
        assert!(error.contains("dangling"), "{error}");
    }

    #[test]
    fn chains_without_a_declaration_are_skipped_not_errors() {
        let mut dwarf = write::Dwarf::new();
        let (id, _) = add_unit(&mut dwarf, &["f.rs"]);
        let unit = dwarf.units.get_mut(id);
        let root = unit.root();
        let shim = unit.add(root, gimli::DW_TAG_subprogram);
        referencing_die(
            unit,
            gimli::DW_TAG_inlined_subroutine,
            write::AttributeValue::UnitRef(shim),
            Some((0x1000, 4)),
        );
        let info = read_back(dwarf);
        assert_eq!(ranges_of(&info, "f.rs", 1), Ok(None));
    }

    /// File indexes belong to the unit that declares the function, not the
    /// unit holding the inlined copy.
    #[test]
    fn declaration_in_another_unit_uses_that_units_file_table() {
        let mut dwarf = write::Dwarf::new();
        let (caller, _) = add_unit(&mut dwarf, &["f.rs"]);
        let (callee, files) = add_unit(&mut dwarf, &["f.rs", "g.rs"]);
        let declared = declaration_die(dwarf.units.get_mut(callee), files[1], 7);
        referencing_die(
            dwarf.units.get_mut(caller),
            gimli::DW_TAG_inlined_subroutine,
            write::AttributeValue::DebugInfoRef(write::DebugInfoRef::Entry(callee, declared)),
            Some((0x2000, 8)),
        );
        let info = read_back(dwarf);
        assert_eq!(
            ranges_of(&info, "g.rs", 7),
            Ok(Some(vec![(0x2000, 0x2008)]))
        );
        assert_eq!(ranges_of(&info, "f.rs", 7), Ok(None));
    }

    #[test]
    fn code_at_the_tombstone_address_is_ignored() {
        let mut dwarf = write::Dwarf::new();
        let (id, files) = add_unit(&mut dwarf, &["f.rs"]);
        let unit = dwarf.units.get_mut(id);
        let declared = declaration_die(unit, files[0], 9);
        referencing_die(
            unit,
            gimli::DW_TAG_inlined_subroutine,
            write::AttributeValue::UnitRef(declared),
            Some((0, 0x40)),
        );
        let info = read_back(dwarf);
        assert_eq!(ranges_of(&info, "f.rs", 9), Ok(None));
    }
}
