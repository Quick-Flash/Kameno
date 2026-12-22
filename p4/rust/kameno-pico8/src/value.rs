/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Values, tables, and the garbage-collected heap that holds tables,
//! closures and captured-variable cells.

use alloc::boxed::Box;
use alloc::rc::Rc;
use alloc::vec::Vec;
use core::cell::{Cell, RefCell};
use core::sync::atomic::{AtomicU32, Ordering};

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

/// A string in the heap. Equal strings have the same id, so comparing and
/// hashing strings never reads their bytes ([`Heap::string`] does).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct StrId(u32);

/// Names the interpreter looks up itself; every heap starts with them.
pub const INDEX: StrId = StrId(0);
pub const NEWINDEX: StrId = StrId(1);

/// A whole word for the tag leaves no padding after it, which the compiler
/// would copy byte by byte with every value.
#[derive(Clone, Copy, Debug, Default)]
#[repr(u32)]
pub enum Value {
    #[default]
    Nil,
    Bool(bool),
    Num(Fix),
    Str(StrId),
    Table(TableId),
    Function(FuncId),
    Native(NativeFn),
    Thread(ThreadId),
    /// A captured local's cell, stored in its frame slot. Programs never
    /// see this: reading the slot reads through the cell.
    Cell(CellId),
}

#[cfg(target_pointer_width = "32")]
const _: () = assert!(size_of::<Value>() == 8);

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
        spread(match self {
            Value::Bool(b) => u32::from(*b),
            Value::Num(n) => n.0 as u32,
            Value::Str(StrId(id)) => id ^ 0x6996_0000,
            Value::Table(TableId(id)) => id ^ 0x5a5a_0000,
            Value::Function(FuncId(id)) => id ^ 0xa5a5_0000,
            Value::Native(f) => *f as usize as u32,
            Value::Thread(ThreadId(id)) => id ^ 0x3c3c_0000,
            Value::Nil | Value::Cell(_) => 0,
        })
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

/// Mix a 32-bit key into both halves of a hash: the hash table takes its
/// position from the low bits and its tag from the high ones, of 32 bits on
/// the frame and of 64 elsewhere.
const fn spread(key: u32) -> u64 {
    let product = key as u64 * 0x9e37_79b1;
    let mixed = (product >> 32) as u32 ^ product as u32;
    (mixed as u64) << 32 | mixed as u64
}

/// The hash of a string's bytes (FNV-1a).
pub fn hash_bytes(bytes: &[u8]) -> u64 {
    spread(bytes.iter().fold(0x811c_9dc5, |hash: u32, &byte| {
        (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    }))
}

/// Tables with at most this many hash keys find them by looking at each.
const FEW_KEYS: usize = 8;
/// Limits of shared key lists: keys in one, and lists in all.
const SHARED_KEYS_MAX: usize = 64;
const SHARED_LISTS_MAX: u32 = 2048;
/// Where a [`Hint`] says that its list does not have the key.
const ABSENT: u32 = u32::MAX;
/// [`Keys::index_at`] before anyone asked.
const UNKNOWN: u32 = u32::MAX - 1;

/// The hash keys of a table, in the order they were added. Tables given
/// the same names in the same order share one list, which never changes:
/// a new name leads to the next list. Other tables have a list of their
/// own, which only grows.
struct Keys {
    /// Different for every list there ever was.
    id: u32,
    keys: Vec<Value>,
    /// Finds a key's position, for more than [`FEW_KEYS`].
    index: HashTable<u32>,
    /// Where `__index` is.
    index_at: Cell<u32>,
    shared: Option<Shared>,
}

struct Shared {
    /// The lists with one more key.
    next: RefCell<Vec<Rc<Keys>>>,
    /// Shared lists of this heap.
    count: Rc<Cell<u32>>,
}

impl Keys {
    fn new(shared: Option<Shared>) -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(1);
        Keys {
            id: NEXT.fetch_add(1, Ordering::Relaxed),
            keys: Vec::new(),
            index: HashTable::new(),
            index_at: Cell::new(UNKNOWN),
            shared,
        }
    }

    /// The empty list every table starts with.
    fn root() -> Rc<Self> {
        Rc::new(Keys::new(Some(Shared {
            next: RefCell::default(),
            count: Rc::default(),
        })))
    }

    /// A list with the keys of `self`, plus `key` if given.
    fn copy(&self, key: Option<Value>, shared: Option<Shared>) -> Self {
        let mut copy = Keys::new(shared);
        copy.keys.reserve_exact(self.keys.len() + 1);
        for &key in self.keys.iter().chain(&key) {
            copy.push(key);
        }
        copy
    }

    fn find(&self, key: &Value) -> Option<usize> {
        if self.keys.len() <= FEW_KEYS {
            return self.keys.iter().position(|k| k.raw_eq(key));
        }
        self.index
            .find(key.key_hash(), |&i| self.keys[i as usize].raw_eq(key))
            .map(|&i| i as usize)
    }

    fn push(&mut self, key: Value) {
        self.keys.push(key);
        let keys = &self.keys;
        let hash = |&i: &u32| keys[i as usize].key_hash();
        let first = match keys.len() - 1 {
            FEW_KEYS => 0,
            last if last > FEW_KEYS => last,
            _ => return,
        };
        for i in first as u32..keys.len() as u32 {
            self.index.insert_unique(hash(&i), i, hash);
        }
    }

    /// The shared list with `key` after these, if `self` is shared and
    /// that one can be.
    fn next(&self, key: &Value) -> Option<Rc<Keys>> {
        let Shared { next, count } = self.shared.as_ref()?;
        let mut next = next.borrow_mut();
        if let Some(keys) = next.iter().find(|k| k.keys.last().is_some_and(|k| k.raw_eq(key))) {
            return Some(keys.clone());
        }
        if !matches!(key, Value::Str(_)) || self.keys.len() >= SHARED_KEYS_MAX || count.get() >= SHARED_LISTS_MAX {
            return None;
        }
        count.set(count.get() + 1);
        let shared = Shared { next: RefCell::default(), count: count.clone() };
        let keys = Rc::new(self.copy(Some(*key), Some(shared)));
        next.push(keys.clone());
        Some(keys)
    }

    /// Mark the names in the shared lists after this one.
    fn mark_shared(&self, strings: &mut Arena<Text>) {
        for keys in self.shared.iter().flat_map(|shared| shared.next.borrow().clone()) {
            if let Some(&Value::Str(StrId(id))) = keys.keys.last() {
                strings.mark(id);
            }
            keys.mark_shared(strings);
        }
    }
}

/// Where a name in code was last found (an inline cache): the key list and
/// the position in it, or [`ABSENT`].
#[derive(Debug, Default)]
pub struct Hint {
    keys: Cell<u32>,
    at: Cell<u32>,
}

/// A table: an array part for keys `1..=n` and an insertion-ordered hash
/// part. Removing a hash key leaves a nil value so traversal with `next`
/// keeps its place; inserts drop those when most are nil.
pub struct Table {
    /// `keys.id`: field accesses need not read `keys` itself.
    keys_id: u32,
    /// One for each of `keys`.
    values: Vec<Value>,
    pub array: Vec<Value>,
    pub meta: Option<TableId>,
    keys: Rc<Keys>,
    /// Nils in `values`.
    dead: usize,
}

/// The array index a number key maps to, if it is a positive integer.
fn array_index(key: &Value) -> Option<usize> {
    match key {
        Value::Num(n) if n.0 & 0xffff == 0 && n.0 > 0 => Some((n.0 >> 16) as usize - 1),
        _ => None,
    }
}

impl Table {
    fn new(keys: Rc<Keys>) -> Self {
        Table {
            keys_id: keys.id,
            values: Vec::new(),
            array: Vec::new(),
            meta: None,
            keys,
            dead: 0,
        }
    }

    fn set_keys(&mut self, keys: Rc<Keys>) {
        self.keys_id = keys.id;
        self.keys = keys;
    }

    /// The value of `__index`, for a metatable.
    pub fn index_handler(&self) -> Value {
        let mut at = self.keys.index_at.get();
        if at == UNKNOWN {
            at = match self.keys.find(&Value::Str(INDEX)) {
                Some(at) => at as u32,
                None if self.keys.shared.is_some() => ABSENT,
                None => return Value::Nil,
            };
            self.keys.index_at.set(at);
        }
        self.values.get(at as usize).copied().unwrap_or_default()
    }

    /// The value under a name in code, trying where `hint` says first and
    /// remembering where the name was found.
    #[inline(always)]
    pub fn get_hinted(&self, key: StrId, hint: &Hint) -> Value {
        if hint.keys.get() == self.keys_id {
            return self.values.get(hint.at.get() as usize).copied().unwrap_or_default();
        }
        self.get_unhinted(key, hint)
    }

    #[inline(never)]
    fn get_unhinted(&self, key: StrId, hint: &Hint) -> Value {
        match self.locate(key, hint) {
            Some(i) => self.values[i],
            None => Value::Nil,
        }
    }

    /// Find `key` and remember where. That it is missing is only true for
    /// good of a shared list.
    fn locate(&self, key: StrId, hint: &Hint) -> Option<usize> {
        let found = self.keys.find(&Value::Str(key));
        if found.is_some() || self.keys.shared.is_some() {
            hint.keys.set(self.keys_id);
            hint.at.set(found.map_or(ABSENT, |i| i as u32));
        }
        found
    }

    /// Replace the value under `key` if it has one, trying where `hint`
    /// says first as [`Self::get_hinted`] does. False if there is none, or
    /// if `value` is nil.
    pub fn replace_hinted(&mut self, key: StrId, value: Value, hint: &Hint) -> bool {
        if matches!(value, Value::Nil) {
            return false;
        }
        let at = if hint.keys.get() == self.keys_id {
            hint.at.get() as usize
        } else {
            self.locate(key, hint).unwrap_or(usize::MAX)
        };
        match self.values.get_mut(at) {
            Some(slot) if !matches!(slot, Value::Nil) => {
                *slot = value;
                true
            }
            _ => false,
        }
    }

    /// Store `value` under `key`, as for [`Self::get_hinted`].
    pub fn set_hinted(&mut self, key: StrId, value: Value, hint: &Hint) {
        if !self.replace_hinted(key, value, hint) {
            self.set(Value::Str(key), value);
        }
    }

    /// Replace the array item at the whole number `index` if it has a value;
    /// false if not, or if `value` is nil.
    pub fn replace_item(&mut self, index: Fix, value: Value) -> bool {
        if index.0 & 0xffff == 0
            && !matches!(value, Value::Nil)
            && let Some(slot) = self.array.get_mut(((index.0 >> 16) as usize).wrapping_sub(1))
            && !matches!(slot, Value::Nil)
        {
            *slot = value;
            return true;
        }
        false
    }

    pub fn get(&self, key: &Value) -> Value {
        if let Some(i) = array_index(key) {
            if let Some(value) = self.array.get(i) {
                return *value;
            }
        }
        self.keys.find(key).map_or(Value::Nil, |i| self.values[i])
    }

    pub fn get_int(&self, index: i32) -> Value {
        match usize::try_from(index - 1)
            .ok()
            .and_then(|i| self.array.get(i))
        {
            Some(value) => *value,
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
        match self.keys.find(&key) {
            Some(i) => {
                if matches!(value, Value::Nil) && !matches!(self.values[i], Value::Nil) {
                    self.dead += 1;
                } else if !matches!(value, Value::Nil) && matches!(self.values[i], Value::Nil) {
                    self.dead -= 1;
                }
                self.values[i] = value;
            }
            None if matches!(value, Value::Nil) => {}
            None => {
                if self.dead > 8 && self.dead * 2 > self.values.len() {
                    self.compact();
                }
                if let Some(keys) = self.keys.next(&key) {
                    self.set_keys(keys);
                } else {
                    match Rc::get_mut(&mut self.keys).filter(|keys| keys.shared.is_none()) {
                        Some(keys) => keys.push(key),
                        None => self.set_keys(Rc::new(self.keys.copy(Some(key), None))),
                    }
                }
                self.values.push(value);
            }
        }
    }

    fn remove_hash(&mut self, key: &Value) {
        if let Some(i) = self.keys.find(key)
            && !matches!(self.values[i], Value::Nil)
        {
            self.values[i] = Value::Nil;
            self.dead += 1;
        }
    }

    /// After the array part grew, move following integer keys into it.
    fn migrate_from_hash(&mut self) {
        if self.values.len() == self.dead {
            return;
        }
        loop {
            let key = Value::num(self.array.len() as i32 + 1);
            let Some(i) = self.keys.find(&key) else { return };
            if matches!(self.values[i], Value::Nil) {
                return;
            }
            let value = core::mem::take(&mut self.values[i]);
            self.dead += 1;
            self.array.push(value);
        }
    }

    /// Drop the keys whose values are nil.
    fn compact(&mut self) {
        let mut keys = Keys::new(None);
        for (&key, value) in self.keys.keys.iter().zip(&self.values) {
            if !matches!(value, Value::Nil) {
                keys.push(key);
            }
        }
        self.values.retain(|v| !matches!(v, Value::Nil));
        self.dead = 0;
        self.set_keys(Rc::new(keys));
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
                _ => self.array.len() + 1 + self.keys.find(key)?,
            },
        };
        for i in start..self.array.len() {
            if !matches!(self.array[i], Value::Nil) {
                return Some((Value::num(i as i32 + 1), self.array[i]));
            }
        }
        let hash_start = start.saturating_sub(self.array.len());
        let found = self
            .keys
            .keys
            .iter()
            .zip(&self.values)
            .skip(hash_start)
            .find(|(_, v)| !matches!(v, Value::Nil));
        Some(found.map_or((Value::Nil, Value::Nil), |(&k, &v)| (k, v)))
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
    fn clear(&mut self, root: &Rc<Keys>) {
        self.array.clear();
        self.values.clear();
        self.set_keys(root.clone());
        self.dead = 0;
        self.meta = None;
    }

    fn values(&self) -> impl Iterator<Item = &Value> {
        // Shared lists hold only names, which `Keys::mark_shared` marks.
        let own = self.keys.shared.is_none().then_some(&self.keys.keys);
        self.array.iter().chain(&self.values).chain(own.into_iter().flatten())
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
    fn sweep(&mut self, mut dead: impl FnMut(u32, T)) -> usize {
        let mut live = 0;
        for (id, (item, mark)) in self.items.iter_mut().zip(self.marks.iter_mut()).enumerate() {
            if *mark {
                live += 1;
            } else if let Some(item) = item.take() {
                self.free.push(id as u32);
                dead(id as u32, item);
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

/// An interned string.
struct Text {
    bytes: Box<[u8]>,
    hash: u64,
    /// Named in code: never collected.
    pinned: bool,
}

/// Every collectable object.
pub struct Heap {
    strings: Arena<Text>,
    /// Finds a string's id by its bytes.
    names: HashTable<u32>,
    /// The empty list of shared keys.
    root: Rc<Keys>,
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

impl Default for Heap {
    fn default() -> Self {
        let mut heap = Heap {
            strings: Arena::default(),
            names: HashTable::new(),
            root: Keys::root(),
            tables: Arena::default(),
            closures: Arena::default(),
            cells: Arena::default(),
            coroutines: Arena::default(),
            spare_tables: Vec::new(),
            spare_upvalues: Vec::new(),
            pending: Vec::new(),
            allocated: 0,
            threshold: 0,
            collections: 0,
            made: [0; 3],
        };
        let names = (heap.pin(b"__index"), heap.pin(b"__newindex"));
        debug_assert_eq!(names, (INDEX, NEWINDEX));
        heap
    }
}

impl Heap {
    /// The string with these bytes, if there is one.
    pub fn find_string(&self, bytes: &[u8]) -> Option<StrId> {
        self.find_hashed(hash_bytes(bytes), bytes)
    }

    fn find_hashed(&self, hash: u64, bytes: &[u8]) -> Option<StrId> {
        self.names
            .find(hash, |&id| *self.strings.get(id).bytes == *bytes)
            .map(|&id| StrId(id))
    }

    fn intern(&mut self, bytes: &[u8]) -> StrId {
        let hash = hash_bytes(bytes);
        if let Some(id) = self.find_hashed(hash, bytes) {
            return id;
        }
        self.allocated += 1;
        let id = self.strings.alloc(Text { bytes: bytes.into(), hash, pinned: false });
        let strings = &self.strings;
        self.names.insert_unique(hash, id, |&id| strings.get(id).hash);
        StrId(id)
    }

    /// A string value with these bytes.
    pub fn text(&mut self, bytes: &[u8]) -> Value {
        Value::Str(self.intern(bytes))
    }

    /// A string that is never collected: a name or constant in code.
    pub fn pin(&mut self, bytes: &[u8]) -> StrId {
        let id = self.intern(bytes);
        self.strings.get_mut(id.0).pinned = true;
        id
    }

    pub fn string(&self, id: StrId) -> &[u8] {
        &self.strings.get(id.0).bytes
    }

    fn new_table(&mut self, table: Table) -> TableId {
        self.allocated += 1;
        self.made[0] += 1;
        TableId(self.tables.alloc(table))
    }

    /// A new empty table, reusing a collected one's storage if there is one.
    pub fn table_with_capacity(&mut self, array: usize, hash: usize) -> TableId {
        match self.spare_tables.pop() {
            Some(mut table) => {
                table.array.reserve(array);
                table.values.reserve(hash);
                self.new_table(table)
            }
            None => {
                let mut table = Table::new(self.root.clone());
                table.array.reserve_exact(array);
                table.values.reserve_exact(hash);
                self.new_table(table)
            }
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
                Value::Str(StrId(id)) => {
                    self.strings.mark(id);
                }
                Value::Table(TableId(id)) => {
                    if self.tables.mark(id) {
                        let table = self.tables.get(id);
                        pending.extend(table.values().filter(|v| is_object(v)).copied());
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
                            pending.push(*value);
                        }
                    }
                }
                _ => {}
            }
        }
        self.pending = pending;
        self.root.mark_shared(&mut self.strings);
        let root = &self.root;
        let (spare_tables, spare_upvalues) = (&mut self.spare_tables, &mut self.spare_upvalues);
        let tables = self.tables.sweep(|_, mut table| {
            if spare_tables.len() < SPARE_MAX {
                table.clear(root);
                spare_tables.push(table);
            }
        });
        let closures = self.closures.sweep(|_, closure| {
            if spare_upvalues.len() < SPARE_MAX {
                let mut upvalues = closure.upvalues;
                upvalues.clear();
                spare_upvalues.push(upvalues);
            }
        });
        for (text, mark) in self.strings.items.iter().zip(&mut self.strings.marks) {
            *mark |= text.as_ref().is_some_and(|text| text.pinned);
        }
        let names = &mut self.names;
        let strings = self.strings.sweep(|id, text| {
            if let Ok(entry) = names.find_entry(text.hash, |&other| other == id) {
                entry.remove();
            }
        });
        let live = strings + tables + closures + self.cells.sweep(|_, _| ()) + self.coroutines.sweep(|_, _| ());
        self.allocated = 0;
        self.threshold = live * 2;
        self.collections += 1;
    }
}

pub(crate) fn is_object(value: &Value) -> bool {
    matches!(
        value,
        Value::Str(_) | Value::Table(_) | Value::Function(_) | Value::Cell(_) | Value::Thread(_)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn array_and_hash_parts() {
        let mut heap = Heap::default();
        let x = heap.text(b"x");
        let id = heap.table_with_capacity(0, 0);
        let t = heap.table_mut(id);
        t.set(Value::num(2), Value::num(20));
        t.set(Value::num(1), Value::num(10));
        assert_eq!(t.len(), 2, "key 2 migrates into the array");
        t.set(x, Value::num(5));
        assert!(t.get(&x).raw_eq(&Value::num(5)));
        t.set(Value::num(2), Value::Nil);
        assert_eq!(t.len(), 1);
        let (k, _) = t.next(&Value::Nil).unwrap();
        assert!(k.raw_eq(&Value::num(1)));
        let (k, _) = t.next(&k).unwrap();
        assert!(k.raw_eq(&x));
        assert!(matches!(t.next(&k), Some((Value::Nil, _))));
    }

    #[test]
    fn collects_unreachable_cycles() {
        let mut heap = Heap::default();
        let (a, b) = (heap.table_with_capacity(0, 0), heap.table_with_capacity(0, 0));
        let (name_a, name_b) = (heap.text(b"a"), heap.text(b"b"));
        heap.table_mut(a).set(name_b, Value::Table(b));
        heap.table_mut(b).set(name_a, Value::Table(a));
        let keep = heap.table_with_capacity(0, 0);
        heap.collect([Value::Table(keep)]);
        assert_eq!(heap.tables.free.len(), 2);
    }

    #[test]
    fn collects_strings_nothing_names() {
        let mut heap = Heap::default();
        let kept = heap.table_with_capacity(0, 0);
        let (key, value) = (heap.text(b"key"), heap.text(b"value"));
        heap.table_mut(kept).set(key, value);
        heap.pin(b"pinned");
        heap.text(b"gone");
        heap.collect([Value::Table(kept)]);
        let there = [&b"key"[..], b"value", b"pinned", b"gone"].map(|s| heap.find_string(s).is_some());
        assert_eq!(there, [true, true, true, false]);
        // The freed id is used again, for a string of its own.
        let new = heap.text(b"new");
        assert!(heap.text(b"new").raw_eq(&new) && !heap.text(b"gone").raw_eq(&new));
    }

    #[test]
    fn tables_built_alike_share_their_keys() {
        let mut heap = Heap::default();
        let names: Vec<StrId> = (0..12).map(|i| heap.pin(&[b'a' + i])).collect();
        let hint = Hint::default();
        let make = |heap: &mut Heap, order: &[usize]| {
            let id = heap.table_with_capacity(0, 0);
            for &i in order {
                heap.table_mut(id).set(Value::Str(names[i]), Value::num(i as i32));
            }
            id
        };
        let forward: Vec<usize> = (0..12).collect();
        let backward: Vec<usize> = (0..12).rev().collect();
        let (a, b, c) = (make(&mut heap, &forward), make(&mut heap, &forward), make(&mut heap, &backward));
        assert_eq!(heap.table(a).keys_id, heap.table(b).keys_id);
        for id in [a, b, c, a] {
            assert!(heap.table(id).get_hinted(names[3], &hint).raw_eq(&Value::num(3)));
        }
        // A name that was missing, then is not.
        let missing = heap.pin(b"missing");
        let hint = Hint::default();
        assert!(matches!(heap.table(a).get_hinted(missing, &hint), Value::Nil));
        heap.table_mut(a).set_hinted(missing, Value::num(1), &hint);
        assert!(heap.table(a).get_hinted(missing, &hint).raw_eq(&Value::num(1)));
        assert!(matches!(heap.table(b).get_hinted(missing, &hint), Value::Nil));
        // Removed keys, then so many new ones that they are dropped.
        for &name in &names {
            heap.table_mut(b).set(Value::Str(name), Value::Nil);
        }
        heap.table_mut(b).set(Value::Bool(true), Value::num(9));
        assert!(matches!(heap.table(b).get_hinted(names[3], &hint), Value::Nil));
        let (key, value) = heap.table(b).next(&Value::Nil).unwrap();
        assert!(key.raw_eq(&Value::Bool(true)) && value.raw_eq(&Value::num(9)));
    }
}
