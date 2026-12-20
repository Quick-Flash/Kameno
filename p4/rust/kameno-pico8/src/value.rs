/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Values, tables, and the garbage-collected heap that holds tables,
//! closures and captured-variable cells.

use alloc::rc::Rc;
use alloc::vec::Vec;
use core::cell::Cell;
use core::hash::Hasher;

use hashbrown::HashTable;

use crate::compile::Function;
use crate::fix::Fix;
use crate::vm::{Coroutine, NativeFn};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TableId(u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FuncId(u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CellId(u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ThreadId(u32);

#[derive(Debug, Default)]
pub enum Value {
    #[default]
    Nil,
    Bool(bool),
    Num(Fix),
    Str(Rc<[u8]>),
    Table(TableId),
    Function(FuncId),
    Native(NativeFn),
    Thread(ThreadId),
    /// A captured local's cell, stored in its frame slot. Programs never
    /// see this: reading the slot reads through the cell.
    Cell(CellId),
}

impl Clone for Value {
    /// Inlined: the interpreter copies values in nearly every instruction,
    /// and only strings need more than a copy.
    #[inline(always)]
    fn clone(&self) -> Self {
        match self {
            Value::Str(s) => Value::Str(s.clone()),
            Value::Nil => Value::Nil,
            Value::Bool(b) => Value::Bool(*b),
            Value::Num(n) => Value::Num(*n),
            Value::Table(t) => Value::Table(*t),
            Value::Function(f) => Value::Function(*f),
            Value::Native(f) => Value::Native(*f),
            Value::Thread(t) => Value::Thread(*t),
            Value::Cell(c) => Value::Cell(*c),
        }
    }
}

impl Value {
    /// Store a number, without dropping the old value when it is one.
    #[inline(always)]
    pub fn set_num(&mut self, n: Fix) {
        match self {
            Value::Num(slot) => *slot = n,
            other => *other = Value::Num(n),
        }
    }

    pub fn truthy(&self) -> bool {
        !matches!(self, Value::Nil | Value::Bool(false))
    }

    pub fn num(value: i32) -> Value {
        Value::Num(Fix::from_int(value))
    }

    pub fn str(bytes: &[u8]) -> Value {
        Value::Str(bytes.into())
    }

    pub fn type_name(&self) -> &'static str {
        match self {
            Value::Nil => "nil",
            Value::Bool(_) => "boolean",
            Value::Num(_) => "number",
            Value::Str(_) => "string",
            Value::Table(_) => "table",
            Value::Function(_) | Value::Native(_) => "function",
            Value::Thread(_) => "thread",
            Value::Cell(_) => "cell",
        }
    }

    fn key_hash(&self) -> u64 {
        let mut hasher = Fnv::default();
        match self {
            Value::Bool(b) => hasher.write_u8(u8::from(*b)),
            Value::Num(n) => hasher.write_u32(n.0 as u32),
            Value::Str(s) => return hash_bytes(s),
            Value::Table(TableId(id)) => hasher.write_u32(id ^ 0x5a5a_0000),
            Value::Function(FuncId(id)) => hasher.write_u32(id ^ 0xa5a5_0000),
            Value::Native(f) => hasher.write_usize(*f as usize),
            Value::Thread(ThreadId(id)) => hasher.write_u32(id ^ 0x3c3c_0000),
            Value::Nil | Value::Cell(_) => {}
        }
        hasher.finish()
    }

    /// Raw equality (no metamethods), also used for table keys.
    pub fn raw_eq(&self, other: &Value) -> bool {
        match (self, other) {
            (Value::Nil, Value::Nil) => true,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Num(a), Value::Num(b)) => a == b,
            (Value::Str(a), Value::Str(b)) => a == b,
            (Value::Table(a), Value::Table(b)) => a == b,
            (Value::Function(a), Value::Function(b)) => a == b,
            (Value::Native(a), Value::Native(b)) => core::ptr::fn_addr_eq(*a, *b),
            (Value::Thread(a), Value::Thread(b)) => a == b,
            _ => false,
        }
    }
}

#[derive(Default)]
struct Fnv(u64);

impl Hasher for Fnv {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        let mut hash = if self.0 == 0 {
            0xcbf2_9ce4_8422_2325
        } else {
            self.0
        };
        for &b in bytes {
            hash = (hash ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
        }
        self.0 = hash;
    }
}

/// FNV-1a of a string key, usable in constants.
pub const fn hash_bytes(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash = (hash ^ bytes[i] as u64).wrapping_mul(0x0000_0100_0000_01b3);
        i += 1;
    }
    (hash ^ 0xff).wrapping_mul(0x0000_0100_0000_01b3)
}

/// A string key with its hash computed once: the names in code (globals,
/// fields, methods) look tables up without hashing again.
#[derive(Clone, Debug)]
pub struct Key {
    bytes: Rc<[u8]>,
    hash: u64,
}

impl Key {
    pub fn new(bytes: Rc<[u8]>) -> Self {
        let hash = hash_bytes(&bytes);
        Key { bytes, hash }
    }

    pub fn bytes(&self) -> &Rc<[u8]> {
        &self.bytes
    }

    pub fn hash(&self) -> u64 {
        self.hash
    }

    pub fn value(&self) -> Value {
        Value::Str(self.bytes.clone())
    }
}

impl core::ops::Deref for Key {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        &self.bytes
    }
}

/// A table: an array part for keys `1..=n` and an insertion-ordered hash
/// part. Removing a hash key leaves a nil entry so traversal with `next`
/// keeps its place; inserts compact the entries when they are mostly nil.
#[derive(Default)]
pub struct Table {
    pub array: Vec<Value>,
    entries: Vec<(Value, Value)>,
    index: HashTable<u32>,
    dead: usize,
    pub meta: Option<TableId>,
}

/// The array index a number key maps to, if it is a positive integer.
fn array_index(key: &Value) -> Option<usize> {
    match key {
        Value::Num(n) if n.0 & 0xffff == 0 && n.0 > 0 => Some((n.0 >> 16) as usize - 1),
        _ => None,
    }
}

impl Table {
    pub fn with_capacity(array: usize, hash: usize) -> Self {
        Table {
            array: Vec::with_capacity(array),
            entries: Vec::with_capacity(hash),
            index: HashTable::with_capacity(hash),
            ..Table::default()
        }
    }

    fn find(&self, key: &Value) -> Option<usize> {
        let entries = &self.entries;
        self.index
            .find(key.key_hash(), |&i| entries[i as usize].0.raw_eq(key))
            .map(|&i| i as usize)
    }

    fn find_bytes(&self, name: &[u8]) -> Option<usize> {
        self.find_hashed(hash_bytes(name), name)
    }

    fn find_hashed(&self, hash: u64, name: &[u8]) -> Option<usize> {
        let entries = &self.entries;
        self.index
            .find(
                hash,
                |&i| matches!(&entries[i as usize].0, Value::Str(s) if **s == *name),
            )
            .map(|&i| i as usize)
    }

    /// The value under a string key whose hash is known.
    pub fn get_hashed(&self, hash: u64, name: &[u8]) -> Value {
        self.find_hashed(hash, name)
            .map_or(Value::Nil, |i| self.entries[i].1.clone())
    }

    pub fn get_key(&self, key: &Key) -> Value {
        self.get_hashed(key.hash, &key.bytes)
    }

    /// [`Self::get_key`], trying the entry at `hint` first and remembering
    /// where the key was found.
    pub fn get_hinted(&self, key: &Key, hint: &Cell<u32>) -> Value {
        if let Some((Value::Str(name), value)) = self.entries.get(hint.get() as usize)
            && Rc::ptr_eq(name, &key.bytes)
        {
            return value.clone();
        }
        match self.find_hashed(key.hash, &key.bytes) {
            Some(i) => {
                hint.set(i as u32);
                self.entries[i].1.clone()
            }
            None => Value::Nil,
        }
    }

    /// [`Self::set_key`] with an entry hint, as for [`Self::get_hinted`].
    pub fn set_hinted(&mut self, key: &Key, value: Value, hint: &Cell<u32>) {
        if let Some((Value::Str(name), slot)) = self.entries.get_mut(hint.get() as usize)
            && Rc::ptr_eq(name, &key.bytes)
            && !matches!(slot, Value::Nil)
            && !matches!(value, Value::Nil)
        {
            *slot = value;
            return;
        }
        self.set_key(key, value);
        if let Some(i) = self.find_hashed(key.hash, &key.bytes) {
            hint.set(i as u32);
        }
    }

    pub fn set_key(&mut self, key: &Key, value: Value) {
        match self.find_hashed(key.hash, &key.bytes) {
            Some(i) if !matches!(value, Value::Nil) && !matches!(self.entries[i].1, Value::Nil) => {
                self.entries[i].1 = value
            }
            _ => self.set(key.value(), value),
        }
    }

    pub fn get(&self, key: &Value) -> Value {
        if let Some(i) = array_index(key) {
            if let Some(value) = self.array.get(i) {
                return value.clone();
            }
        } else if let Value::Str(s) = key {
            return self.get_str(s);
        }
        self.find(key)
            .map_or(Value::Nil, |i| self.entries[i].1.clone())
    }

    pub fn get_str(&self, name: &[u8]) -> Value {
        self.find_bytes(name)
            .map_or(Value::Nil, |i| self.entries[i].1.clone())
    }

    pub fn get_int(&self, index: i32) -> Value {
        match usize::try_from(index - 1)
            .ok()
            .and_then(|i| self.array.get(i))
        {
            Some(value) => value.clone(),
            None => self.get(&Value::num(index)),
        }
    }

    /// Store `value` (nil removes); a nil or invalid key is the caller's
    /// error to report.
    pub fn set(&mut self, key: Value, value: Value) {
        if let Some(i) = array_index(&key) {
            let len = self.array.len();
            if i < len {
                self.array[i] = value;
                if i + 1 == len {
                    while matches!(self.array.last(), Some(Value::Nil)) {
                        self.array.pop();
                    }
                }
                return;
            }
            if i == len && value.truthy_or_false() {
                self.array.push(value);
                self.remove_hash(&key);
                self.migrate_from_hash();
                return;
            }
        }
        match self.find(&key) {
            Some(i) => {
                if matches!(value, Value::Nil) && !matches!(self.entries[i].1, Value::Nil) {
                    self.dead += 1;
                } else if !matches!(value, Value::Nil) && matches!(self.entries[i].1, Value::Nil) {
                    self.dead -= 1;
                }
                self.entries[i].1 = value;
            }
            None if matches!(value, Value::Nil) => {}
            None => {
                if self.dead > 8 && self.dead * 2 > self.entries.len() {
                    self.compact();
                }
                let hash = key.key_hash();
                let position = self.entries.len() as u32;
                self.entries.push((key, value));
                let entries = &self.entries;
                self.index
                    .insert_unique(hash, position, |&i| entries[i as usize].0.key_hash());
            }
        }
    }

    pub fn set_str(&mut self, name: &[u8], value: Value) {
        match self.find_bytes(name) {
            Some(i) if !matches!(value, Value::Nil) && !matches!(self.entries[i].1, Value::Nil) => {
                self.entries[i].1 = value
            }
            _ => self.set(Value::str(name), value),
        }
    }

    fn remove_hash(&mut self, key: &Value) {
        if let Some(i) = self.find(key)
            && !matches!(self.entries[i].1, Value::Nil)
        {
            self.entries[i].1 = Value::Nil;
            self.dead += 1;
        }
    }

    /// After the array part grew, move following integer keys into it.
    fn migrate_from_hash(&mut self) {
        if self.entries.len() == self.dead {
            return;
        }
        loop {
            let key = Value::num(self.array.len() as i32 + 1);
            let Some(i) = self.find(&key) else { return };
            if matches!(self.entries[i].1, Value::Nil) {
                return;
            }
            let value = core::mem::take(&mut self.entries[i].1);
            self.dead += 1;
            self.array.push(value);
        }
    }

    /// Drop nil entries and rebuild the index.
    fn compact(&mut self) {
        self.entries.retain(|(_, v)| !matches!(v, Value::Nil));
        self.dead = 0;
        self.index.clear();
        for (i, (key, _)) in self.entries.iter().enumerate() {
            let entries = &self.entries;
            self.index.insert_unique(key.key_hash(), i as u32, |&j| {
                entries[j as usize].0.key_hash()
            });
        }
    }

    /// The border `#t`.
    pub fn len(&self) -> usize {
        self.array.len()
    }

    pub fn is_empty(&self) -> bool {
        self.array.is_empty()
    }

    /// The entry after `key` in traversal order: the array part, then the
    /// hash part. `None` means the key is not in the table.
    pub fn next(&self, key: &Value) -> Option<(Value, Value)> {
        let start = match key {
            Value::Nil => 0,
            _ => match array_index(key) {
                Some(i) if i < self.array.len() => i + 1,
                _ => self.array.len() + 1 + self.find(key)?,
            },
        };
        for i in start..self.array.len() {
            if !matches!(self.array[i], Value::Nil) {
                return Some((Value::num(i as i32 + 1), self.array[i].clone()));
            }
        }
        let hash_start = start.saturating_sub(self.array.len());
        let found = self
            .entries
            .iter()
            .skip(hash_start)
            .find(|(_, v)| !matches!(v, Value::Nil));
        Some(found.cloned().unwrap_or((Value::Nil, Value::Nil)))
    }

    /// Insert at array position `index` (1-based), shifting later items.
    pub fn insert(&mut self, index: usize, value: Value) {
        let at = index.saturating_sub(1).min(self.array.len());
        self.array.insert(at, value);
        self.migrate_from_hash();
    }

    /// Remove array position `index` (1-based), shifting later items.
    pub fn remove(&mut self, index: usize) -> Value {
        match index.checked_sub(1).filter(|&i| i < self.array.len()) {
            Some(i) => self.array.remove(i),
            None => Value::Nil,
        }
    }

    /// Empty the table, keeping its storage for reuse.
    fn clear(&mut self) {
        self.array.clear();
        self.entries.clear();
        self.index.clear();
        self.dead = 0;
        self.meta = None;
    }

    fn values(&self) -> impl Iterator<Item = &Value> {
        self.array
            .iter()
            .chain(self.entries.iter().flat_map(|(k, v)| [k, v]))
    }
}

impl Value {
    /// Whether a value can go into the array part (anything but nil).
    fn truthy_or_false(&self) -> bool {
        !matches!(self, Value::Nil)
    }
}

/// A Lua function value: its prototype and captured cells.
pub struct Closure {
    pub function: Rc<Function>,
    pub upvalues: Vec<CellId>,
}

/// Slots that are reused once collected.
struct Arena<T> {
    items: Vec<Option<T>>,
    free: Vec<u32>,
    marks: Vec<bool>,
}

impl<T> Default for Arena<T> {
    fn default() -> Self {
        Arena {
            items: Vec::new(),
            free: Vec::new(),
            marks: Vec::new(),
        }
    }
}

impl<T> Arena<T> {
    fn alloc(&mut self, item: T) -> u32 {
        match self.free.pop() {
            Some(id) => {
                self.items[id as usize] = Some(item);
                id
            }
            None => {
                self.items.push(Some(item));
                self.marks.push(false);
                (self.items.len() - 1) as u32
            }
        }
    }

    fn get(&self, id: u32) -> &T {
        match &self.items[id as usize] {
            Some(item) => item,
            None => unreachable!("collected object {id} used"),
        }
    }

    fn get_mut(&mut self, id: u32) -> &mut T {
        match &mut self.items[id as usize] {
            Some(item) => item,
            None => unreachable!("collected object {id} used"),
        }
    }

    /// Mark `id`; true if it was not marked before.
    fn mark(&mut self, id: u32) -> bool {
        !core::mem::replace(&mut self.marks[id as usize], true)
    }

    /// Take unmarked items out (handing each to `dead`) and clear the
    /// marks; returns the live count.
    fn sweep(&mut self, mut dead: impl FnMut(T)) -> usize {
        let mut live = 0;
        for (id, (item, mark)) in self.items.iter_mut().zip(self.marks.iter_mut()).enumerate() {
            if *mark {
                live += 1;
            } else if let Some(item) = item.take() {
                self.free.push(id as u32);
                dead(item);
            }
            *mark = false;
        }
        live
    }
}

/// Collected tables and upvalue lists kept for reuse, at most this many:
/// on the frame every allocation takes a lock shared by both cores, so
/// reusing storage beats freeing and allocating it again.
const SPARE_MAX: usize = 2048;
/// Collect after this many new objects at least.
const MIN_THRESHOLD: usize = 1024;
/// Deferred collection may go one minimum collection batch past its trigger.
const DEFERRED_GC_LIMIT: usize = MIN_THRESHOLD;

/// Every collectable object.
#[derive(Default)]
pub struct Heap {
    tables: Arena<Table>,
    closures: Arena<Closure>,
    cells: Arena<Value>,
    coroutines: Arena<Coroutine>,
    spare_tables: Vec<Table>,
    spare_upvalues: Vec<Vec<CellId>>,
    /// The collector's work list, kept between collections.
    pending: Vec<Value>,
    allocated: usize,
    threshold: usize,
    /// Collections so far.
    pub collections: u32,
    /// Objects made so far: tables, closures, cells.
    pub made: [u32; 3],
}

impl Heap {
    pub fn new_table(&mut self, table: Table) -> TableId {
        self.allocated += 1;
        self.made[0] += 1;
        TableId(self.tables.alloc(table))
    }

    /// A new empty table, reusing a collected one's storage if there is one.
    pub fn table_with_capacity(&mut self, array: usize, hash: usize) -> TableId {
        match self.spare_tables.pop() {
            Some(mut table) => {
                table.array.reserve(array);
                table.entries.reserve(hash);
                let entries = &table.entries;
                table
                    .index
                    .reserve(hash, |&i| entries[i as usize].0.key_hash());
                self.new_table(table)
            }
            None => self.new_table(Table::with_capacity(array, hash)),
        }
    }

    /// An empty upvalue list for a new closure, reused when possible.
    pub fn upvalue_list(&mut self) -> Vec<CellId> {
        self.spare_upvalues.pop().unwrap_or_default()
    }

    pub fn new_closure(&mut self, closure: Closure) -> FuncId {
        self.allocated += 1;
        self.made[1] += 1;
        FuncId(self.closures.alloc(closure))
    }

    pub fn new_cell(&mut self, value: Value) -> CellId {
        self.allocated += 1;
        self.made[2] += 1;
        CellId(self.cells.alloc(value))
    }

    pub fn new_coroutine(&mut self, coroutine: Coroutine) -> ThreadId {
        self.allocated += 1;
        ThreadId(self.coroutines.alloc(coroutine))
    }

    pub fn coroutine(&self, id: ThreadId) -> &Coroutine {
        self.coroutines.get(id.0)
    }

    pub fn coroutine_mut(&mut self, id: ThreadId) -> &mut Coroutine {
        self.coroutines.get_mut(id.0)
    }

    pub fn table(&self, id: TableId) -> &Table {
        self.tables.get(id.0)
    }

    pub fn table_mut(&mut self, id: TableId) -> &mut Table {
        self.tables.get_mut(id.0)
    }

    pub fn closure(&self, id: FuncId) -> &Closure {
        self.closures.get(id.0)
    }

    pub fn cell(&self, id: CellId) -> &Value {
        self.cells.get(id.0)
    }

    pub fn cell_mut(&mut self, id: CellId) -> &mut Value {
        self.cells.get_mut(id.0)
    }

    /// Whether enough has been allocated since the last collection.
    pub fn wants_collection(&self) -> bool {
        self.allocated > self.threshold.max(MIN_THRESHOLD)
    }

    /// Keep a runaway allocation from growing without bound while collection
    /// is deferred to a frame boundary.
    pub(crate) fn must_collect_urgently(&self) -> bool {
        self.allocated
            > self
                .threshold
                .max(MIN_THRESHOLD)
                .saturating_add(DEFERRED_GC_LIMIT)
    }

    /// Slots in use or free: tables, closures, cells.
    pub fn slots(&self) -> [usize; 3] {
        [
            self.tables.items.len(),
            self.closures.items.len(),
            self.cells.items.len(),
        ]
    }

    /// Number of live objects after the last collection.
    pub fn live(&self) -> usize {
        self.threshold / 2
    }

    /// Mark from `roots` and free everything unreachable.
    pub(crate) fn collect(&mut self, roots: impl IntoIterator<Item = Value>) {
        let mut pending = core::mem::take(&mut self.pending);
        pending.extend(roots);
        while let Some(value) = pending.pop() {
            match value {
                Value::Table(TableId(id)) => {
                    if self.tables.mark(id) {
                        let table = self.tables.get(id);
                        pending.extend(table.values().filter(|v| is_object(v)).cloned());
                        if let Some(meta) = table.meta {
                            pending.push(Value::Table(meta));
                        }
                    }
                }
                Value::Function(FuncId(id)) => {
                    if self.closures.mark(id) {
                        pending.extend(
                            self.closures
                                .get(id)
                                .upvalues
                                .iter()
                                .map(|&c| Value::Cell(c)),
                        );
                    }
                }
                Value::Thread(ThreadId(id)) => {
                    if self.coroutines.mark(id) {
                        pending.extend(self.coroutines.get(id).roots().filter(is_object));
                    }
                }
                Value::Cell(CellId(id)) => {
                    if self.cells.mark(id) {
                        let value = self.cells.get(id);
                        if is_object(value) {
                            pending.push(value.clone());
                        }
                    }
                }
                _ => {}
            }
        }
        self.pending = pending;
        let (spare_tables, spare_upvalues) = (&mut self.spare_tables, &mut self.spare_upvalues);
        let tables = self.tables.sweep(|mut table| {
            if spare_tables.len() < SPARE_MAX {
                table.clear();
                spare_tables.push(table);
            }
        });
        let closures = self.closures.sweep(|closure| {
            if spare_upvalues.len() < SPARE_MAX {
                let mut upvalues = closure.upvalues;
                upvalues.clear();
                spare_upvalues.push(upvalues);
            }
        });
        let live = tables + closures + self.cells.sweep(drop) + self.coroutines.sweep(drop);
        self.allocated = 0;
        self.threshold = live * 2;
        self.collections += 1;
    }
}

pub(crate) fn is_object(value: &Value) -> bool {
    matches!(
        value,
        Value::Table(_) | Value::Function(_) | Value::Cell(_) | Value::Thread(_)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn array_and_hash_parts() {
        let mut t = Table::default();
        t.set(Value::num(2), Value::num(20));
        t.set(Value::num(1), Value::num(10));
        assert_eq!(t.len(), 2, "key 2 migrates into the array");
        t.set_str(b"x", Value::num(5));
        assert!(t.get_str(b"x").raw_eq(&Value::num(5)));
        t.set(Value::num(2), Value::Nil);
        assert_eq!(t.len(), 1);
        let (k, _) = t.next(&Value::Nil).unwrap();
        assert!(k.raw_eq(&Value::num(1)));
        let (k, _) = t.next(&k).unwrap();
        assert!(k.raw_eq(&Value::str(b"x")));
        assert!(matches!(t.next(&k), Some((Value::Nil, _))));
    }

    #[test]
    fn collects_unreachable_cycles() {
        let mut heap = Heap::default();
        let a = heap.new_table(Table::default());
        let b = heap.new_table(Table::default());
        heap.table_mut(a).set_str(b"b", Value::Table(b));
        heap.table_mut(b).set_str(b"a", Value::Table(a));
        let keep = heap.new_table(Table::default());
        heap.collect([Value::Table(keep)]);
        assert_eq!(heap.tables.free.len(), 2);
    }
}
